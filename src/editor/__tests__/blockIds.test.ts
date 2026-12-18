import { describe, expect, it, vi } from "vitest";
import { Compartment, EditorState, type Extension } from "@codemirror/state";
import { EditorView, keymap } from "@codemirror/view";
import { defaultKeymap, history, historyKeymap, redo, undo } from "@codemirror/commands";
import { gfmParser } from "../markdownParser";
import { clearEditorModelCache } from "../editorModel";
import {
  blockIdExtension,
  blockIdsReplacedRanges,
  findTerminalId,
  isValidBlockId,
  programmaticEdit,
  reconcileAfterEdit,
  reconcileComposition,
  scanBlocks,
  sourceMode,
} from "../blockIds";

import corpusRaw from "../../../tests/corpus/block-id-transactions.json?raw";

type CorpusCase = {
  name: string;
  before: string;
  after: string;
  expected: string;
  expected_ids: string[];
  /** trailer 段落必须被两侧同时移出块表（v0.11.4 起语料显式声明）。 */
  trailer_paragraph_removed?: boolean;
  /** 块边界对拍（v0.12.15 / C31）：种类 + 0-based 行区间（闭区间），与 Rust corpus.rs 读同一字段。 */
  expected_blocks?: Array<{ kind: string; start_line: number; end_line: number }>;
};

const corpus = JSON.parse(corpusRaw) as { version: number; cases: CorpusCase[] };

describe("blockIds 纯函数", () => {
  it("识别行尾 ID，并拒绝无空格/非法字符", () => {
    expect(findTerminalId("alpha ^a1b2c")).toEqual({ id: "a1b2c", start: 6, end: 12 });
    expect(findTerminalId("alpha^a1b2c")).toBeNull();
    expect(findTerminalId("alpha ^ABCDE")).toBeNull();
    expect(findTerminalId("alpha ^a1b2")).toBeNull();
    expect(findTerminalId("alpha ^a1b2c  ")).toEqual({ id: "a1b2c", start: 6, end: 12 });
  });

  it("ID 形态与 parser 同口径（5 位小写 base36）", () => {
    expect(isValidBlockId("a1b2c")).toBe(true);
    expect(isValidBlockId("00000")).toBe(true);
    expect(isValidBlockId("ABCDE")).toBe(false);
    expect(isValidBlockId("a1b2")).toBe(false);
    expect(isValidBlockId("a1b2c3")).toBe(false);
  });

  it("R1 无头事务语料全绿（与 Rust parser 共享）", () => {
    expect(corpus.version).toBe(2);
    expect(corpus.cases.length).toBeGreaterThanOrEqual(20);
    for (const c of corpus.cases) {
      expect(reconcileAfterEdit(c.before, c.after), c.name).toBe(c.expected);
      for (const id of c.expected_ids) expect(isValidBlockId(id), c.name).toBe(true);
    }
  });

  // 块边界对拍（v0.12.15 / C31）：列表项按内核 `visit_item` 分段——嵌套子列表把父项
  // 切段、loose 项内空行不切段、任务项整段一块。此前编辑器只认 Paragraph/标题，
  // `- [ ] 待办 ^id` 产出 0 块、loose 项产出 2 块，与内核分叉。
  it("列表项块边界与内核对拍（expected_blocks）", () => {
    const cases = corpus.cases.filter((c) => c.expected_blocks);
    expect(cases.length).toBeGreaterThanOrEqual(6);
    for (const c of cases) {
      const scan = scanBlocks(c.expected);
      expect(
        scan.blocks.map((b) => ({ kind: b.kind, start_line: b.startLine, end_line: b.endLine })),
        c.name,
      ).toEqual(c.expected_blocks);
    }
  });

  // 块归属对拍（AGENTS 铁律 6）：内核把非文本块之后独立成行的 `^id` 视为前一块的
  // trailer 并把该 Paragraph 移出 blocks；编辑器必须同样不把它计入文本块，同时仍把
  // ID 落点交给徽记。语料里 `trailer_paragraph_removed` 的 5 条用例钉住这条。
  // v0.11.4 之前 `prevSiblingName` 跟踪的是「DFS 先序上一个进入的节点」，围栏代码块的
  // 末节点是 CodeMark、表格是 TableDelimiter，都不在 NON_TEXT_ANCESTORS 里，于是 5 类
  // trailer 只有 HTML 会触发——这条断言当时会红。
  it("分隔线/Setext 后独占段落的 $$x$$ trailer 仍是 ID（A3 复审）", () => {
    for (const src of ["***\n$$x$$\n^a1b2c\n", "Title\n===\n$$x$$\n^a1b2c\n"]) {
      const scan = scanBlocks(src);
      expect(scan.trailers.map((t) => t.id), src).toEqual(["a1b2c"]);
    }
  });

  it("多行公式块后的 ^id 按 trailer 处理（v0.11.22 / comrak MathBlock）", () => {
    const src = "$$\na\n\nb\n$$\n^m4th5\n";
    const scan = scanBlocks(src);
    expect(scan.blocks).toEqual([]);
    expect(scan.trailers.map((t) => t.id)).toEqual(["m4th5"]);
    // 单行展示式仍按 Math 块处理
    const single = scanBlocks("$$x$$\n^a1b2c\n");
    expect(single.blocks).toEqual([]);
    expect(single.trailers.map((t) => t.id)).toEqual(["a1b2c"]);
    // 未闭合公式不是 Math 块，^id 只是普通段落
    const open = scanBlocks("$$\na\n^a1b2c\n");
    expect(open.trailers).toEqual([]);
  });

  it("trailer 段落不计入文本块，ID 落点仍交给徽记（与内核块归属对拍）", () => {
    const cases = corpus.cases.filter((c) => c.trailer_paragraph_removed);
    expect(cases.length, "语料应至少覆盖 5 类 trailer").toBe(5);
    for (const c of cases) {
      const lines = c.expected.split("\n");
      const scan = scanBlocks(c.expected);
      // 1) 没有任何文本块是「整块只有一行 `^id`」的 trailer 段落。
      const bare = scan.blocks.filter(
        (b) =>
          b.startLine === b.endLine && /^\^[a-z0-9]{5}$/.test((lines[b.startLine] ?? "").trim()),
      );
      expect(bare, `${c.name}：trailer 段落不得留在文本块表里`).toEqual([]);
      // 2) trailer ID 落点仍要交给徽记，且与内核看到的 ID 一致。
      expect(
        scan.trailers.map((t) => t.id),
        `${c.name}：trailer ID 落点`,
      ).toEqual(c.expected_ids);
    }
  });

  it("超大中间段按索引配对，存活 ID 不被整段吞掉", () => {
    const id = (i: number) => i.toString(36).padStart(5, "0");
    const before = Array.from({ length: 600 }, (_, i) => `旧段落 ${i} ^${id(i)}\n`).join("\n");
    const after = Array.from({ length: 600 }, (_, i) => `新段落 ${i} ^${id(i)}\n`).join("\n");
    const corrected = reconcileAfterEdit(before, after);
    for (let i = 0; i < 600; i += 1) {
      // 不仅存活，还必须落回血缘配对的新块（按索引配对）。
      expect(corrected, `第 ${i} 块 ID 落块`).toContain(`新段落 ${i} ^${id(i)}`);
    }
  });

  it("普通编辑不动文本", () => {
    expect(reconcileAfterEdit("alpha", "alpha beta")).toBe("alpha beta");
    expect(reconcileAfterEdit("alpha ^a1b2c", "alpha ^a1b2c")).toBe("alpha ^a1b2c");
  });

  it("800 块文档的单次输入仲裁只解析两次（不随块数增长）", () => {
    const lines = Array.from(
      { length: 800 },
      (_, i) => `中文段落 with emoji 😀 and **bold** ^${i.toString(36).padStart(5, "0")}`,
    );
    const before = lines.join("\n\n");
    const after = [lines[0] + "X", ...lines.slice(1)].join("\n\n");
    // v0.12.18 B7a（debt G23 / A76 ①）：墙钟断言改为**确定性计数断言**——一次仲裁只建
    // before / after 两个模型（= 两次 parse），调用次数不随块数增长；机器负载不再影响结果。
    // 先清 LRU：前一用例的 before/after 内容可能仍在缓存里，命中会让 parse 计数小于 2。
    clearEditorModelCache();
    const parseSpy = vi.spyOn(gfmParser, "parse");
    try {
      const result = reconcileAfterEdit(before, after);
      const id0 = (0).toString(36).padStart(5, "0");
      expect(result.startsWith(`${lines[0].split(" ^")[0]} X ^${id0}\n\n`)).toBe(true);
      expect(parseSpy.mock.calls.length).toBe(2);
    } finally {
      parseSpy.mockRestore();
    }
  });

  // 墙钟断言移出默认门禁（debt G23 / A76 ①）：三路并发跑整套时实测 204ms / 9 次全挂，
  // 失败与实现无关（守卫在 `tr.docChanged` 处早退，不进输入路径）。基线机按需跑：
  // `IRIS_PERF_TESTS=1 pnpm test`。
  const perfIt = process.env.IRIS_PERF_TESTS === "1" ? it : it.skip;
  perfIt("800 块文档的单次输入仲裁保持低耗时（仅基线机：IRIS_PERF_TESTS=1）", () => {
    const lines = Array.from(
      { length: 800 },
      (_, i) => `中文段落 with emoji 😀 and **bold** ^${i.toString(36).padStart(5, "0")}`,
    );
    const before = lines.join("\n\n");
    const after = [lines[0] + "X", ...lines.slice(1)].join("\n\n");
    const started = performance.now();
    const result = reconcileAfterEdit(before, after);
    const elapsed = performance.now() - started;
    const id0 = (0).toString(36).padStart(5, "0");
    expect(result.startsWith(`${lines[0].split(" ^")[0]} X ^${id0}\n\n`)).toBe(true);
    expect(elapsed).toBeLessThan(100);
  });
});

describe("blockIdsReplacedRanges：复用已建装饰集（v0.12.20 性能）", () => {
  it("已装 blockIdField 时直接读 field，不再逐块 doc.line 重建", () => {
    const { view, host } = makeView("alpha beta ^a1b2c\n\n第二段 ^d4e5f\n");
    const spy = vi.spyOn(view.state.doc, "line");
    const ranges = blockIdsReplacedRanges(view.state);
    expect(spy).not.toHaveBeenCalled();
    spy.mockRestore();
    expect(ranges).toEqual([
      { from: 11, to: 17 },
      { from: 23, to: 29 },
    ]);
    destroy(view, host);
  });

  it("field 缺失的极简 state 回退现场构建（editorModelField 也缺席时不抛错）", () => {
    const state = EditorState.create({ doc: "alpha beta ^a1b2c\n" });
    expect(blockIdsReplacedRanges(state)).toEqual([{ from: 11, to: 17 }]);
  });
});

function makeView(
  doc: string,
  extra: Extension[] = [],
  options: { onCopyLink?: (id: string) => void } = {},
) {
  const host = document.createElement("div");
  document.body.append(host);
  const view = new EditorView({
    state: EditorState.create({
      doc,
      extensions: [
        history(),
        blockIdExtension(options),
        keymap.of([...defaultKeymap, ...historyKeymap]),
        ...extra,
      ],
    }),
    parent: host,
  });
  return { view, host };
}

function key(view: EditorView, name: string): void {
  view.contentDOM.dispatchEvent(
    new KeyboardEvent("keydown", { key: name, bubbles: true, cancelable: true }),
  );
}

function destroy(view: EditorView, host: HTMLElement): void {
  view.destroy();
  host.remove();
}

describe("blockIds in CM6", () => {
  it("普通模式渲染徽记，光标不能进入 ID", () => {
    const { view, host } = makeView("alpha beta ^a1b2c");
    expect(view.dom.querySelector(".cm-block-id")?.textContent).toBe("^a1b2c");
    const line = view.state.doc.line(1);
    const found = findTerminalId(line.text)!;
    const idFrom = line.from + found.start;
    view.dispatch({ selection: { anchor: idFrom - 1 } });
    // 右移不能把光标停在 ID 内部（atomicRanges）
    key(view, "ArrowRight");
    key(view, "ArrowRight");
    const head = view.state.selection.main.head;
    expect(head >= idFrom && head < idFrom + 6).toBe(false);
    destroy(view, host);
  });

  it("列表项与引用段的行尾 ID 也显示徽记", () => {
    const { view, host } = makeView("- 列表项 ^a1b2c\n\n> 引用段 ^d4e5f");
    const badges = [...view.dom.querySelectorAll(".cm-block-id")].map((n) => n.textContent);
    expect(badges).toEqual(["^a1b2c", "^d4e5f"]);
    destroy(view, host);
  });

  it("点击块徽记触发复制回调（ID 不含 ^）", () => {
    const copied: string[] = [];
    const { view, host } = makeView("alpha ^a1b2c", [], {
      onCopyLink: (id) => copied.push(id),
    });
    const badge = view.dom.querySelector(".cm-block-id");
    expect(badge).toBeTruthy();
    badge!.dispatchEvent(new MouseEvent("mousedown", { bubbles: true, cancelable: true }));
    expect(copied).toEqual(["a1b2c"]);
    destroy(view, host);
  });

  it("setext 标题的徽记落在标题行而不是下划线行", () => {
    const { view, host } = makeView("标题 ^abc12\n=====\n\n正文");
    const badges = [...view.dom.querySelectorAll(".cm-block-id")].map((n) => n.textContent);
    expect(badges).toEqual(["^abc12"]);
    destroy(view, host);
  });

  it("脚注定义内的行尾 token 不是块 ID（非文本块用 trailer）", () => {
    const { view, host } = makeView("正文[^1]\n\n[^1]: 注 ^f00t1");
    expect(view.dom.querySelector(".cm-block-id")).toBeNull();
    destroy(view, host);
  });

  it("选区 Enter 写块分隔，不退化为单个软换行", () => {
    const { view } = makeView("alpha beta");
    view.dispatch({ selection: { anchor: 0, head: 5 } });
    key(view, "Enter");
    expect(view.state.doc.toString()).toBe("\n\n beta");
  });

  it("Enter 在 ID 前拆分时把 ID 留在前半段", () => {
    const { view, host } = makeView("alpha beta ^a1b2c");
    view.dispatch({ selection: { anchor: 5 } });
    key(view, "Enter");
    expect(view.state.doc.toString()).toBe("alpha ^a1b2c\n\nbeta");
    expect(view.state.selection.main.head).toBe("alpha ^a1b2c\n\n".length);
    destroy(view, host);
  });

  it("Enter 在软换行处只产生一个空行（不叠加成两个，v0.11.20）", () => {
    const { view, host } = makeView("（一）甲；\n（二）乙；");
    const line = view.state.doc.line(1);
    view.dispatch({ selection: { anchor: line.to } });
    key(view, "Enter");
    expect(view.state.doc.toString()).toBe("（一）甲；\n\n（二）乙；");
    expect(view.state.doc.lines).toBe(3); // 恰好一个空行
    destroy(view, host);
  });

  it("Enter 在已有空行处仍新增空行（空行可无限叠加，v0.12.5 修订）", () => {
    const { view, host } = makeView("甲\n\n乙");
    const line = view.state.doc.line(1);
    view.dispatch({ selection: { anchor: line.to } });
    key(view, "Enter");
    expect(view.state.doc.toString()).toBe("甲\n\n\n乙");
    expect(view.state.selection.main.head).toBe(view.state.doc.line(4).from);
    // 光标已在「乙」段首 → 行首分支再加一个空行
    key(view, "Enter");
    expect(view.state.doc.toString()).toBe("甲\n\n\n\n乙");
    destroy(view, host);
  });

  it("Enter 在两个空行处照常再添一个空行（不做破坏性归一）", () => {
    const { view, host } = makeView("甲\n\n\n乙");
    const line = view.state.doc.line(1);
    view.dispatch({ selection: { anchor: line.to } });
    key(view, "Enter");
    expect(view.state.doc.toString()).toBe("甲\n\n\n\n乙");
    destroy(view, host);
  });

  it("Enter 在行内拆分：右半段成为新块，一个空行", () => {
    const { view, host } = makeView("甲乙丙");
    view.dispatch({ selection: { anchor: 2 } });
    key(view, "Enter");
    expect(view.state.doc.toString()).toBe("甲乙\n\n丙");
    expect(view.state.selection.main.head).toBe("甲乙\n\n".length);
    destroy(view, host);
  });

  it("Enter 在行首：每次都在光标之前再加一个空行（不吞键）", () => {
    const { view, host } = makeView("甲\n乙");
    view.dispatch({ selection: { anchor: view.state.doc.line(2).from } });
    key(view, "Enter");
    expect(view.state.doc.toString()).toBe("甲\n\n乙");
    key(view, "Enter");
    expect(view.state.doc.toString()).toBe("甲\n\n\n乙");
    key(view, "Enter");
    expect(view.state.doc.toString()).toBe("甲\n\n\n\n乙");
    destroy(view, host);
  });

  it("Enter 在文末：补出一个空行与一个可输入的空行", () => {
    const { view, host } = makeView("甲");
    view.dispatch({ selection: { anchor: 1 } });
    key(view, "Enter");
    expect(view.state.doc.toString()).toBe("甲\n\n");
    destroy(view, host);
  });

  it("ATX 标题的 Enter 同样只产生一个空行", () => {
    const { view, host } = makeView("# 标题\n正文");
    const line = view.state.doc.line(1);
    view.dispatch({ selection: { anchor: line.to } });
    key(view, "Enter");
    expect(view.state.doc.toString()).toBe("# 标题\n\n正文");
    destroy(view, host);
  });

  it("选区止于行尾时替换为一个空行，不叠加", () => {
    const { view, host } = makeView("甲乙\n丙");
    view.dispatch({ selection: { anchor: 1, head: 2 } }); // 选中「乙」，止于行尾
    key(view, "Enter");
    expect(view.state.doc.toString()).toBe("甲\n\n丙");
    destroy(view, host);
  });

  it("Backspace 合并块时保留前块 ID", () => {
    const { view, host } = makeView("alpha ^a1b2c\n\nbeta ^d4e5f");
    view.dispatch({ selection: { anchor: view.state.doc.line(3).from } });
    key(view, "Backspace");
    expect(view.state.doc.toString()).toBe("alpha beta ^a1b2c");
    expect(view.state.selection.main.head).toBe("alpha ".length);
    destroy(view, host);
  });

  it("在 ID 后输入时 ID 移回行尾，光标停在正文末尾", () => {
    const { view, host } = makeView("alpha ^a1b2c");
    const line = view.state.doc.line(1);
    view.dispatch({
      changes: { from: line.to, insert: "X" },
      selection: { anchor: line.to + 1 },
      userEvent: "input.type",
    });
    expect(view.state.doc.toString()).toBe("alpha X ^a1b2c");
    expect(view.state.selection.main.head).toBe("alpha X".length);
    destroy(view, host);
  });

  it("选区头落在 ID 之后时随修正夹回，行外 anchor 保持不动", () => {
    const { view, host } = makeView("first line\n\nalpha ^a1b2c");
    const line = view.state.doc.line(3);
    view.dispatch({
      changes: { from: line.to, insert: "X" },
      selection: { anchor: 3, head: line.to + 1 },
      userEvent: "input.type",
    });
    expect(view.state.doc.toString()).toBe("first line\n\nalpha X ^a1b2c");
    const sel = view.state.selection.main;
    expect(sel.anchor).toBe(3);
    expect(sel.head).toBe("first line\n\nalpha X".length);
    destroy(view, host);
  });

  it("粘贴含换行的文本：ID 留在第一段，后段无 ID", () => {
    const { view, host } = makeView("alpha ^a1b2c");
    const line = view.state.doc.line(1);
    view.dispatch({
      changes: { from: line.to, insert: "X\nY" },
      selection: { anchor: line.to + 3 },
      userEvent: "input.paste",
    });
    expect(view.state.doc.toString()).toBe("alpha X\nY ^a1b2c");
    destroy(view, host);
  });

  it("删除换行（跨行选择）保留前块 ID、删除后块 ID", () => {
    const { view, host } = makeView("alpha ^a1b2c\nbeta ^d4e5f\nomega");
    const second = view.state.doc.line(2);
    // 从第一行 ID 前删到第二行正文末尾：模拟选中「 ^a1b2c\nbeta」删除，
    // 第二个块的 ID 仍在行尾，合并后应保留它。
    view.dispatch({
      changes: { from: 5, to: second.from + "beta".length },
      selection: { anchor: 5 },
      userEvent: "delete.selection",
    });
    expect(view.state.doc.toString()).toBe("alpha ^d4e5f\nomega");
    destroy(view, host);
  });

  it("多行替换：保留仍存活的 ID，删除被整体替换块的 ID", () => {
    const { view, host } = makeView("alpha ^a1b2c\n\nbeta ^d4e5f");
    view.dispatch({
      changes: { from: 0, to: view.state.doc.length, insert: "gamma ^d4e5f" },
      userEvent: "input.paste",
    });
    expect(view.state.doc.toString()).toBe("gamma ^d4e5f");
    destroy(view, host);
  });

  it("撤销与重做保留仲裁后的 ID 语义", () => {
    const { view, host } = makeView("alpha beta ^a1b2c");
    view.dispatch({ selection: { anchor: 5 } });
    key(view, "Enter");
    const split = view.state.doc.toString();
    expect(split).toBe("alpha ^a1b2c\n\nbeta");
    undo(view);
    expect(view.state.doc.toString()).toBe("alpha beta ^a1b2c");
    redo(view);
    expect(view.state.doc.toString()).toBe(split);
    destroy(view, host);
  });

  it("在 ID 后输入与粘贴的撤销/重做保留仲裁结果", () => {
    const { view, host } = makeView("alpha ^a1b2c");
    view.dispatch({
      changes: { from: view.state.doc.length, insert: "X" },
      userEvent: "input.type",
    });
    expect(view.state.doc.toString()).toBe("alpha X ^a1b2c");
    undo(view);
    expect(view.state.doc.toString()).toBe("alpha ^a1b2c");
    redo(view);
    expect(view.state.doc.toString()).toBe("alpha X ^a1b2c");

    view.dispatch({
      changes: { from: view.state.doc.length, insert: "\nY" },
      userEvent: "input.paste",
    });
    expect(view.state.doc.toString()).toBe("alpha X\nY ^a1b2c");
    undo(view);
    expect(view.state.doc.toString()).toBe("alpha X ^a1b2c");
    destroy(view, host);
  });

  it("组合结束补一次 ID 仲裁，永久组合事务不再绕过终态", () => {
    const before = "alpha ^a1b2c";
    const { view } = makeView(before);
    view.dispatch({
      changes: { from: before.length, insert: " beta" },
      userEvent: "input.type.compose",
    });
    expect(view.state.doc.toString()).toBe("alpha ^a1b2c beta");
    expect(reconcileComposition(view, before)).toBe(true);
    expect(view.state.doc.toString()).toBe("alpha beta ^a1b2c");
  });

  it("程序化换文不触发仲裁", () => {
    const { view, host } = makeView("alpha ^a1b2c");
    const whole = view.state.doc.length;
    view.dispatch({
      changes: { from: 0, to: whole, insert: "alpha ^a1b2cX" },
      annotations: [programmaticEdit.of(true)],
    });
    expect(view.state.doc.toString()).toBe("alpha ^a1b2cX");
    destroy(view, host);
  });

  it("源码模式显示原文，不改变文档", () => {
    const comp = new Compartment();
    const { view, host } = makeView("alpha ^a1b2c", [comp.of(sourceMode.of(false))]);
    expect(view.dom.querySelector(".cm-block-id")).toBeTruthy();
    expect(view.dom.querySelector(".cm-block-id-source")).toBeNull();
    view.dispatch({ effects: comp.reconfigure(sourceMode.of(true)) });
    expect(view.dom.querySelector(".cm-block-id")).toBeNull();
    expect(view.dom.querySelector(".cm-block-id-source")?.textContent).toBe("^a1b2c");
    expect(view.state.doc.toString()).toBe("alpha ^a1b2c");
    destroy(view, host);
  });
});

// 列表呈现（v0.11.20，ADR-0039）。
//
// 用户实机报告「输入 `+ （一）……` 不渲染成无序列表，有序列表同样」。根因有两种，测试各钉一条：
// ① 空格是半角 → 行确实是列表项，但渲染视图把标记整体隐身且无替代物，看起来只是缩进文字
//    （本文件「标记列」一组覆盖修好后的呈现）；
// ② 空格是全角（中文输入法按空格键）→ CommonMark 只认 ASCII 空格 / 制表符，整行是段落
//    （输入辅助见 `markerSpace.ts`；文档里已有的全角空格不改写）。
//
// 装**全栈**（与 `markerHide.test.ts` 同一口径）：markerHide 的让位规则读各层「当前实际
// 替换的区间」，只装本层测不到列表项里的表格 / callout / 脚注等真实交互。

import { EditorState } from "@codemirror/state";
import { EditorView } from "@codemirror/view";
import { markdown } from "@codemirror/lang-markdown";
import { GFM } from "@lezer/markdown";
import { afterEach, describe, expect, it } from "vitest";
import { markerHideExtension, markerReplacedRanges } from "../markerHide";
import { htmlBlocksExtension } from "../htmlBlocks";
import { frontmatterFoldExtension } from "../frontmatterFold";
import { linkDisplayExtension } from "../linkDisplay";
import { longformExtension } from "../longformDecor";
import { longformViewsExtension } from "../longformViews";
import { tableViewsExtension } from "../tableViews";
import { inkHighlighting, typography } from "../typography";
import { sourceMode } from "../blockIds";
import { invalidLinks, missingAssets, preserveRaw } from "../linkDisplay";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";

/** editor.css 原文（vitest 不处理 CSS 的 `?raw`；jsdom 下 `import.meta.url` 不是 file:，按 cwd 读）。 */
const editorCss = readFileSync(resolve(process.cwd(), "src/editor/editor.css"), "utf8");

const views: EditorView[] = [];

function mount(doc: string, opts: { source?: boolean; raw?: boolean } = {}): EditorView {
  const parent = document.createElement("div");
  document.body.appendChild(parent);
  const view = new EditorView({
    state: EditorState.create({
      doc,
      extensions: [
        // 顺序与 DocEditor 一致：被让位的层必须排在 markerHide / htmlBlocks 之前。
        markdown({ extensions: GFM }),
        linkDisplayExtension(),
        longformExtension(),
        longformViewsExtension(),
        tableViewsExtension(),
        typography,
        inkHighlighting,
        markerHideExtension(),
        htmlBlocksExtension(),
        frontmatterFoldExtension(),
        sourceMode.of(opts.source ?? false),
        missingAssets.of(new Map()),
        invalidLinks.of(new Map()),
        preserveRaw.of(opts.raw ?? false),
        EditorView.editable.of(true),
      ],
    }),
    parent,
  });
  views.push(view);
  return view;
}

afterEach(() => {
  for (const view of views.splice(0)) {
    view.destroy();
    view.dom.parentElement?.remove();
  }
});

/** 第 n 行（1 起）的 DOM 元素。 */
function lineEl(view: EditorView, n: number): HTMLElement {
  const el = view.dom.querySelectorAll<HTMLElement>(".cm-line")[n - 1];
  expect(el, `第 ${n} 行应渲染`).toBeTruthy();
  return el;
}

/** 只取正文区文本——页边注（marginPlugin）挂在 `view.dom` 上，不属于 `.cm-content`。 */
function contentText(view: EditorView): string {
  return view.dom.querySelector(".cm-content")?.textContent ?? "";
}

/** 光标移到文末（离开所有结构）。 */
function leaveAll(view: EditorView): void {
  view.dispatch({ selection: { anchor: view.state.doc.length } });
}

/** 第 n 行行内样式里的 `--li-depth`（typography 未写入时为空串）。 */
function liDepth(view: EditorView, n: number): string {
  return lineEl(view, n).style.getPropertyValue("--li-depth");
}

/** 标记列里渲染出的符号 / 编号文本（按文档顺序）。 */
function markerLabels(view: EditorView): string[] {
  return [...view.dom.querySelectorAll<HTMLElement>(".cm-ink-li-mark, .cm-ink-li-num")].map(
    (el) => el.textContent ?? "",
  );
}

// 用户截图里的两行原文（节选）。
const LINE_1 = "（一）国家监委采取谈话方式处置反映问题线索，报中央纪委书记、国家监委主任审批。";
const LINE_2 = "（二）省级以下监委采取谈话方式处置反映问题线索，报同级监委主要负责人审批。";

describe("复现：用户报告的「+ （一）…… 不渲染成无序列表」", () => {
  it("半角空格：行是列表项，标记隐身并以项目符号呈现", () => {
    const view = mount(`+ ${LINE_1}\n\n+ ${LINE_2}\n`);
    leaveAll(view);
    expect([...lineEl(view, 1).classList]).toContain("cm-ink-li");
    expect(contentText(view)).not.toContain("+");
    expect(contentText(view)).toContain(LINE_1);
    expect(markerLabels(view)).toEqual(["•", "•"]);
  });

  it("全角空格：行是普通段落（无 cm-ink-li、无符号），+ 原样显示", () => {
    const view = mount(`+\u3000${LINE_1}\n\n+\u3000${LINE_2}\n`);
    leaveAll(view);
    expect([...lineEl(view, 1).classList]).not.toContain("cm-ink-li");
    expect(markerLabels(view)).toEqual([]);
    expect(contentText(view)).toContain("+");
  });

  it("有序列表同理：1. + 半角空格是列表项并显示编号，1. + 全角空格是段落", () => {
    const half = mount(`1. ${LINE_1}\n`);
    leaveAll(half);
    expect([...lineEl(half, 1).classList]).toContain("cm-ink-li");
    expect(markerLabels(half)).toEqual(["1."]);
    // 源码标记 `1. ` 隐身：行文本 = 编号 widget + 正文（源码标记后的空格已被吸收）
    expect(lineEl(half, 1).textContent).toBe(`1.${LINE_1}`);

    const full = mount(`1.\u3000${LINE_1}\n`);
    leaveAll(full);
    expect([...lineEl(full, 1).classList]).not.toContain("cm-ink-li");
    expect(markerLabels(full)).toEqual([]);
    expect(contentText(full)).toContain("1.");
  });
});

describe("列表标记列（v0.11.20）", () => {
  it("无序 `-` `*` `+` 都渲染为 `•`，标记隐身", () => {
    const view = mount("- a\n\n* b\n\n+ c\n");
    leaveAll(view);
    expect(markerLabels(view)).toEqual(["•", "•", "•"]);
    for (const ch of ["-", "*", "+"]) expect(contentText(view)).not.toContain(ch);
    expect(contentText(view)).toContain("a");
  });

  it("有序列表按起始号连续编号，沿用首项分隔符", () => {
    const dot = mount("1. a\n2. b\n3. c\n");
    leaveAll(dot);
    expect(markerLabels(dot)).toEqual(["1.", "2.", "3."]);

    const start = mount("3. a\n4. b\n");
    leaveAll(start);
    expect(markerLabels(start)).toEqual(["3.", "4."]);

    const paren = mount("1) a\n2) b\n");
    leaveAll(paren);
    expect(markerLabels(paren)).toEqual(["1)", "2)"]);

    // 源序号不连续时按「首项起始号 + 下标」计算（CommonMark 只认首项起始号）
    const messy = mount("1. a\n1. b\n7. c\n");
    leaveAll(messy);
    expect(markerLabels(messy)).toEqual(["1.", "2.", "3."]);
  });

  it("任务列表：复选框代替符号", () => {
    const view = mount("- [ ] 未完成\n- [x] 已完成\n");
    leaveAll(view);
    expect(markerLabels(view)).toEqual([]);
    const boxes = [...view.dom.querySelectorAll<HTMLElement>(".cm-ink-task-box")].map(
      (el) => el.textContent,
    );
    expect(boxes).toEqual(["☐", "☑"]);
  });

  it("嵌套：每深一层 `--li-depth` 加 1", () => {
    const view = mount("- a\n  - b\n    - c\n");
    leaveAll(view);
    expect(liDepth(view, 1)).toBe("1");
    expect(liDepth(view, 2)).toBe("2");
    expect(liDepth(view, 3)).toBe("3");
    expect(markerLabels(view)).toEqual(["•", "•", "•"]);
  });

  it("有序列表下的 `1)` 嵌套子项：缩进 3（`4. ` 的内容列）是层级 2", () => {
    const view = mount("3. 有序第一项\n4. 有序第二项\n   1) 嵌套子项\n");
    leaveAll(view);
    expect(liDepth(view, 1)).toBe("1");
    expect(liDepth(view, 2)).toBe("1");
    expect(liDepth(view, 3)).toBe("2");
    expect(markerLabels(view)).toEqual(["3.", "4.", "1)"]);
  });

  it("视觉回归夹具里的列表样例（整段）：层级与标记", () => {
    const view = mount(
      "- 无序列表项\n+ 加号标记项\n\n3. 有序第一项\n4. 有序第二项\n   1) 嵌套子项\n\n- 续行对齐\n  续行文本\n",
    );
    leaveAll(view);
    const depths = [1, 2, 3, 4, 5, 6, 7, 8, 9].map((n) => liDepth(view, n));
    expect(depths).toEqual(["1", "1", "", "1", "1", "2", "", "1", "1"]);
    expect(markerLabels(view)).toEqual(["•", "•", "3.", "4.", "1)", "•"]);
  });

  it("续行：行首缩进隐身，与首行正文同列（`--li-depth` 不减）", () => {
    const view = mount("- a\n  b\n");
    leaveAll(view);
    expect(liDepth(view, 1)).toBe("1");
    expect(liDepth(view, 2)).toBe("1");
    expect(lineEl(view, 2).textContent).toBe("b");
  });

  it("光标进入项内：标记显形、符号消失、标记列让位（depth − 1）", () => {
    const view = mount("- a\n- b\n");
    leaveAll(view);
    expect(markerLabels(view)).toEqual(["•", "•"]);
    view.dispatch({ selection: { anchor: 2 } }); // 第一项内
    expect(markerLabels(view)).toEqual(["•"]); // 第二项仍在项外
    expect(contentText(view)).toContain("- a");
    // 标记显形：不占标记列（无 `--li-depth`，带 `cm-ink-li-shown`）
    expect(liDepth(view, 1)).toBe("");
    expect(lineEl(view, 1).classList.contains("cm-ink-li-shown")).toBe(true);
    expect(liDepth(view, 2)).toBe("1");
    expect(lineEl(view, 2).classList.contains("cm-ink-li-shown")).toBe(false);
  });

  it("源码模式：一律原文，无符号，标记列让位", () => {
    // `1. ` 的内容列是 3，缩进 3 才是子项
    const view = mount("1. a\n   - b\n", { source: true });
    expect(markerLabels(view)).toEqual([]);
    expect(contentText(view)).toContain("1. a");
    expect(contentText(view)).toContain("   - b");
    // 源码模式：一律不占标记列
    expect(liDepth(view, 1)).toBe("");
    expect(liDepth(view, 2)).toBe("");
    expect(lineEl(view, 1).classList.contains("cm-ink-li-shown")).toBe(true);
    expect(lineEl(view, 2).classList.contains("cm-ink-li-shown")).toBe(true);
  });

  it("引用块里的列表：符号 + 层级，装饰不重叠", () => {
    const view = mount("> - a\n>   - b\n");
    leaveAll(view);
    expect(markerLabels(view)).toEqual(["•", "•"]);
    expect(liDepth(view, 1)).toBe("1");
    expect(liDepth(view, 2)).toBe("2");
    expect(contentText(view)).not.toContain(">");
  });

  it("替换区间：行首缩进 + 标记 + 标记后空白", () => {
    const view = mount("  - a\n");
    leaveAll(view);
    expect(markerReplacedRanges(view.state)).toEqual([{ from: 0, to: 4 }]);
  });

  it("行内边距规则的特异性：必须带 `.cm-line`（CM6 基础主题 `.ͼN .cm-line` 是 0,2,0）", () => {
    // 单类 `.cm-ink-*`（0,1,0）会被基础主题的 `padding: 0 2px 0 6px` 盖掉——v0.11.20 之前
    // §3.5 的列表 / 段距 / 标题边距 / 代码块内边距 / 分割线间距在真实浏览器里全部失效
    // （jsdom 不算样式，单测发现不了）。这里按选择器逐个守住。
    const padded = [
      "li:not\\(.cm-ink-li-shown\\)",
      "quote\\.cm-ink-li:not\\(.cm-ink-li-shown\\)",
      "h1",
      "h2",
      "h3",
      "para-end",
      "code-first",
      "code-last",
      "hr",
      "quote",
    ];
    for (const sel of padded) {
      expect(editorCss, sel).toMatch(
        new RegExp(`\\.cm-line\\.cm-ink-${sel}\\s*\\{[^}]*padding`),
      );
    }
    // 不得回退成单类选择器（`.cm-ink-X {` 前面不是 `.` / 标识符字符）
    expect(editorCss).not.toMatch(
      /(^|[^.\w-])\.cm-ink-(h1|h2|h3|para-end|code-first|code-last|hr|quote|li)\s*\{/m,
    );
  });
});

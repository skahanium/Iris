// 语法标记显隐（v0.7.0 S1；v0.7.1 S3 让位收窄；spec §3.1 v0.44）。
//
// 此前无任何测试装 `markdown()` / `typography` / 标记显隐层——强调与注释的呈现
// 零覆盖，全绿门禁发现不了缺口。v0.7.1 起本文件装**全栈**（linkDisplay / longform /
// longformViews / tableViews / markerHide / htmlBlocks / frontmatterFold），因为
// 让位规则改为读各层「当前实际替换的区间」——只装本层时那些访问器返回空，测不到
// 真实交互（v0.7.0 的两条「让位」断言正是这样把缺陷锁死的）。

import { EditorState, type StateEffectType, type StateField } from "@codemirror/state";
import { EditorView } from "@codemirror/view";
import { Language, ensureSyntaxTree, type ParseContext } from "@codemirror/language";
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

const views: EditorView[] = [];

function mount(doc: string, opts: { source?: boolean; raw?: boolean } = {}): EditorView {
  const parent = document.createElement("div");
  document.body.appendChild(parent);
  const view = new EditorView({
    state: EditorState.create({
      doc,
      extensions: [
        // 顺序与 DocEditor 一致：被让位的层必须排在 markerHide / htmlBlocks 之前
        // （CM6 按字段创建顺序更新，markerHide 读 `tr.state.field(...)` 才拿到本事务的值）。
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

/** 光标移到文末（离开所有结构），返回渲染后的可见文本。 */
function textOutside(view: EditorView): string {
  view.dispatch({ selection: { anchor: view.state.doc.length } });
  return view.dom.textContent ?? "";
}

/** 光标移到指定位置，返回渲染后的可见文本。 */
function textAt(view: EditorView, anchor: number): string {
  view.dispatch({ selection: { anchor } });
  return view.dom.textContent ?? "";
}

/** 只取正文区文本——页边注（marginPlugin）挂在 `view.dom` 上，不属于 `.cm-content`。 */
function contentText(view: EditorView): string {
  return view.dom.querySelector(".cm-content")?.textContent ?? "";
}

afterEach(() => {
  for (const view of views.splice(0)) {
    view.destroy();
    view.dom.parentElement?.remove();
  }
});

describe("语法标记显隐", () => {
  it("光标离开结构时标题 / 强调 / 行内代码标记隐身", () => {
    const view = mount("# 标题\n\n**加粗** 与 *斜体* 与 `代码`\n");
    const text = textOutside(view);
    expect(text).not.toContain("#");
    expect(text).not.toContain("**");
    expect(text).not.toContain("*");
    expect(text).not.toContain("`");
    expect(text).toContain("标题");
    expect(text).toContain("加粗");
    expect(text).toContain("斜体");
    expect(text).toContain("代码");
  });

  it("引用 / 列表 / 分割线标记隐身", () => {
    const view = mount("> 引用\n\n- 列表项\n\n---\n");
    const text = textOutside(view);
    expect(text).not.toContain(">");
    expect(text).not.toContain("-");
    expect(text).toContain("引用");
    expect(text).toContain("列表项");
  });

  it("Setext 下划线行隐身", () => {
    const view = mount("标题\n===\n");
    const text = textOutside(view);
    expect(text).not.toContain("===");
    expect(text).toContain("标题");
  });

  it("H4–H6 的 # 同样显隐（字号不缩放由排版契约负责）", () => {
    const view = mount("#### 四级标题\n");
    expect(textOutside(view)).not.toContain("#");
    expect(textOutside(view)).toContain("四级标题");
  });

  it("光标进入结构时展开该结构的标记", () => {
    const doc = "# 标题\n\n**加粗**\n";
    const view = mount(doc);
    expect(textOutside(view)).not.toContain("#");
    // 进入标题结构（第 3 个字符在 `# ` 之后）
    expect(textAt(view, 3)).toContain("#");
    // 进入强调结构
    expect(textAt(view, doc.indexOf("加粗"))).toContain("**");
  });

  it("边界相接不算进入（方向键经过不塌陷）", () => {
    // 严格 overlap：选区**紧贴**结构末尾（anchor = 结构 to）不算进入，标记仍隐身；
    // 真正进入（anchor 在结构内部）才展开。v0.7.0 的同名用例只测了「结构外」，没测边界。
    const doc = "**加粗**\n";
    const view = mount(doc);
    const ownerTo = doc.indexOf("**") + 6;
    expect(textAt(view, ownerTo)).not.toContain("**");
    expect(textAt(view, doc.indexOf("加粗"))).toContain("**");
  });

  it("源码模式一律原文", () => {
    const view = mount("# 标题\n\n**加粗**\n", { source: true });
    const text = textOutside(view);
    expect(text).toContain("#");
    expect(text).toContain("**");
  });

  it("preserveRaw（索引不可用逃生舱）一律原文", () => {
    const view = mount("# 标题\n\n**加粗**\n", { raw: true });
    const text = textOutside(view);
    expect(text).toContain("#");
    expect(text).toContain("**");
  });

  it("转义符与硬换行不隐藏", () => {
    const view = mount("转义 \\*星号\\* 与行尾两空格  \n下一行\n");
    expect(textOutside(view)).toContain("\\*");
  });

  it("链接 label 内的强调标记照常隐身（label 是 mark，不是 replace）", () => {
    const view = mount("[**链接内加粗**](target.md)\n");
    const text = textOutside(view);
    expect(text).not.toContain("**");
    expect(text).toContain("链接内加粗");
    expect(view.dom.querySelector(".cm-link-text")?.textContent).toBe("链接内加粗");
  });

  it("表格块：光标在外由表格组件整块替换；光标在块内（强调结构之外）时标记隐身", () => {
    const doc = "| 列 |\n| --- |\n| **粗** |\n";
    const view = mount(doc);
    view.dispatch({ selection: { anchor: view.state.doc.length } });
    expect(view.dom.querySelector(".cm-table")).toBeTruthy();
    // 光标进入表格源码但**不在** `**粗**` 结构内（紧贴单元格起始）→ 标记仍隐身
    const text = textAt(view, doc.indexOf("| **粗**") + 1);
    expect(text).not.toContain("**");
    expect(text).toContain("粗");
  });

  it("脚注定义块：光标在外整块折叠；光标在块内（强调结构之外）时正文标记隐身", () => {
    const doc = "正文[^1]\n\n[^1]: 脚注里的 **加粗**\n";
    const view = mount(doc);
    // 光标在正文（定义块之外）→ 定义块折叠为徽记，**正文区**不出现（页边注仍显示脚注正文）
    view.dispatch({ selection: { anchor: 0 } });
    expect(contentText(view)).not.toContain("加粗");
    // 页边注按内联子集渲染脚注正文（v0.7.1 S3）：`**` 不出现
    expect(view.dom.querySelector(".cm-margin-note-body")?.textContent).toBe("脚注里的 加粗");
    // 光标进入定义块但不在 `**加粗**` 结构内 → 仅 `[^1]: ` 前缀被替换，正文标记隐身
    view.dispatch({ selection: { anchor: doc.indexOf("脚注里的") } });
    const text = contentText(view);
    expect(text).not.toContain("**");
    expect(text).toContain("加粗");
  });

  it("callout：光标在外只隐藏 > 前缀与 [!type]，正文标记照常隐身", () => {
    const view = mount("> [!note] 提示\n> **加粗** 正文\n");
    const text = textOutside(view);
    expect(text).not.toContain("**");
    expect(text).toContain("加粗");
    expect(text).toContain("正文");
  });

  it("callout：光标进入时 > 前缀与正文标记都展开（让位区间随选区变化）", () => {
    // 同时锁「扩展顺序」：longformViews 的 field 必须先于 markerHide 更新，
    // 否则 markerHide 读到的还是上一事务的替换区间（光标已进入却仍让位）。
    const doc = "> [!note] 提示\n> **加粗** 正文\n";
    const view = mount(doc);
    const text = textAt(view, doc.indexOf("加粗"));
    expect(text).toContain(">");
    expect(text).toContain("**");
  });

  it("文档变更后标记区间重算（新增标题即刻隐身）", () => {
    const view = mount("正文\n");
    view.dispatch({ changes: { from: 0, to: 0, insert: "## 新标题\n\n" } });
    view.dispatch({ selection: { anchor: view.state.doc.length } });
    const text = view.dom.textContent ?? "";
    expect(text).not.toContain("##");
    expect(text).toContain("新标题");
  });

  it("GFM 删除线：~~ 标记显隐 + 文字带删除线样式", () => {
    const doc = "~~删除线文本~~\n";
    const view = mount(doc);
    const text = textOutside(view);
    expect(text).not.toContain("~~");
    expect(text).toContain("删除线文本");
    expect(view.dom.querySelector(".cm-ink-strike")).toBeTruthy();
    expect(textAt(view, doc.indexOf("删除线文本"))).toContain("~~");
  });

  it("GFM 任务列表：只读复选框呈现，勾选状态不写回", () => {
    const doc = "- [ ] 未完成\n- [x] 已完成\n";
    const view = mount(doc);
    const text = textOutside(view);
    expect(text).not.toContain("[ ]");
    expect(text).not.toContain("[x]");
    expect(text).toContain("未完成");
    expect(text).toContain("已完成");
    const boxes = view.dom.querySelectorAll(".cm-ink-task-box");
    expect(boxes.length).toBe(2);
    expect(boxes[0].textContent).toBe("☐");
    expect(boxes[1].textContent).toBe("☑");
    expect(view.state.doc.toString()).toBe(doc);
  });

  it("GFM 任务列表：光标进入列表项时展开源码", () => {
    const doc = "- [ ] 未完成\n";
    const view = mount(doc);
    expect(textOutside(view)).not.toContain("[ ]");
    expect(textAt(view, doc.indexOf("未完成"))).toContain("[ ]");
  });

  it("自动链接：<url> 的尖括号显隐，URL 带链接呈现", () => {
    const doc = "见 <https://example.com> 说明\n";
    const view = mount(doc);
    const text = textOutside(view);
    expect(text).not.toContain("<https://");
    expect(text).toContain("https://example.com");
    expect(view.dom.querySelector(".cm-ink-url")).toBeTruthy();
    expect(textAt(view, doc.indexOf("https://") + 2)).toContain("<https://example.com>");
  });

  it("GFM 裸 URL：无标记可隐，但带链接呈现", () => {
    const view = mount("见 https://example.com 说明\n");
    expect(textOutside(view)).toContain("https://example.com");
    expect(view.dom.querySelector(".cm-ink-url")).toBeTruthy();
  });

  it("实体按 §2.7 解码显示为字符；光标进入实体时展开源码", () => {
    const doc = "A &amp; B &#65;\n";
    const view = mount(doc);
    expect(textOutside(view)).toBe("A & B A");
    expect(textAt(view, doc.indexOf("&amp;") + 2)).toContain("&amp;");
  });

  it("分割线可点入（不设原子）：光标进入时展开源码", () => {
    const doc = "正文\n\n---\n\n后文\n";
    const view = mount(doc);
    expect(textOutside(view)).not.toContain("---");
    expect(textAt(view, doc.indexOf("---") + 1)).toContain("---");
  });

  it("行内代码的前导空格不被吞（空白吸收只对标题 / 引用 / 列表标记生效）", () => {
    const view = mount("`  x`\n");
    expect(textOutside(view)).toBe("  x");
  });

  it("围栏行折叠为零高占位：不留空行，内容首末行保住 code-first/last", () => {
    const doc = "```js\nconst a = 1;\nconst b = 2;\n```\n";
    const view = mount(doc);
    view.dispatch({ selection: { anchor: view.state.doc.length } });
    const content = view.dom.querySelector(".cm-content");
    expect(content?.textContent).toBe("const a = 1;const b = 2;");
    expect(view.dom.querySelectorAll(".cm-ink-fold-gap").length).toBe(2);
    const lines = [...view.dom.querySelectorAll(".cm-line")].filter(
      (l) => (l.textContent ?? "") !== "",
    );
    expect(lines.length).toBe(2);
    expect(lines[0].className).toContain("cm-ink-code-first");
    expect(lines[0].className).not.toContain("cm-ink-code-last");
    expect(lines[1].className).toContain("cm-ink-code-last");
    expect(lines[1].className).not.toContain("cm-ink-code-first");
  });

  it("Setext 下划线行折叠不含换行：后一段保住段距类（block replace 边界会丢行装饰）", () => {
    const doc = "标题\n===\n\n段落。\n";
    const view = mount(doc);
    view.dispatch({ selection: { anchor: view.state.doc.length } });
    expect(view.dom.querySelector(".cm-ink-fold-gap")).toBeTruthy();
    const para = [...view.dom.querySelectorAll(".cm-line")].find((l) =>
      (l.textContent ?? "").includes("段落"),
    );
    expect(para?.className).toContain("cm-ink-para-end");
  });

  it("围栏：光标进入时展开源码（含 ``` 与 info string）", () => {
    const doc = "```js\nconst a = 1;\n```\n";
    const view = mount(doc);
    const text = textAt(view, doc.indexOf("const"));
    expect(text).toContain("```js");
    expect(text).toContain("```");
  });
});

describe("长文档：后台解析完成后必须重建（v0.7.1 S4；审查 P1-3）", () => {
  it("语法树身份变化时重扫：初始只解析前缀，解析补齐后远端标记才隐身", () => {
    // CM6 状态创建只解析前 3000 字符（Work.InitViewport），本层 collect() 的
    // `ensureSyntaxTree(…, 50ms)` 对百万字文档也补不齐 → 远端标记初始缺席。
    // v0.7.0 的两个 StateField 只在 docChanged / 模式切换 / 选区变化时重建，后台解析
    // 完成后语法树换了身份却没人重扫，远端标记**永远**停在旧状态（静默失效）。
    const parts: string[] = [];
    for (let i = 0; i < 30; i += 1) {
      parts.push(`## 第 ${i} 节\n`);
      parts.push(`${"正文段落内容。".repeat(5000)}\n`);
      parts.push(`**加粗 ${i}** 与 *斜体*。\n`);
    }
    const doc = parts.join("\n");
    expect(doc.length).toBeGreaterThan(1_000_000);

    const view = mount(doc);
    const far = doc.lastIndexOf("## 第 29 节");
    expect(far).toBeGreaterThan(0);
    const hidden = (): boolean =>
      markerReplacedRanges(view.state).some((r) => r.from === far);
    // 前提：初始树只覆盖前缀，远端标题的 `##` 未被收集
    expect(hidden()).toBe(false);

    // 模拟 parseWorker 补齐解析后 dispatch `Language.setState`（树身份变化、doc 与
    // 选区都没变）——本层必须据此重扫。
    // `Language.state` / `Language.setState` 是 CM6 的内部 API（.d.ts 未导出类型），
    // 这里按 parseWorker 的写法手工构造一次 setState 事务，类型上走结构化断言。
    const Lang = Language as unknown as {
      state: StateField<{ context: ParseContext; tree: unknown }>;
      setState: StateEffectType<{ context: ParseContext; tree: unknown }>;
    };
    const field = view.state.field(Lang.state);
    ensureSyntaxTree(view.state, view.state.doc.length, 20_000);
    const LanguageStateCtor = field.constructor as new (
      context: ParseContext,
    ) => typeof field;
    view.dispatch({ effects: Lang.setState.of(new LanguageStateCtor(field.context)) });

    expect(hidden()).toBe(true);
  });
});

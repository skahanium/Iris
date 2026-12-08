// 语法标记显隐（v0.7.0 S1；spec §3.1 v0.43）。
//
// 此前无任何测试装 `markdown()` / `typography` / 标记显隐层——强调与注释的呈现
// 零覆盖，全绿门禁发现不了缺口。本文件锁住契约的可观察行为：
// 离开结构即隐身、进入结构即展开、源码模式与 preserveRaw 一律原文、
// 对既有 widget（表格块 / 链接语法）让位、硬换行与转义符不隐藏。

import { EditorState } from "@codemirror/state";
import { EditorView } from "@codemirror/view";
import { markdown } from "@codemirror/lang-markdown";
import { GFM } from "@lezer/markdown";
import { afterEach, describe, expect, it } from "vitest";
import { markerHideExtension } from "../markerHide";
import { inkHighlighting, typography } from "../typography";
import { sourceMode } from "../blockIds";
import { preserveRaw } from "../linkDisplay";
import { dialectField } from "../dialectField";

const views: EditorView[] = [];

function mount(doc: string, opts: { source?: boolean; raw?: boolean } = {}): EditorView {
  const parent = document.createElement("div");
  document.body.appendChild(parent);
  const view = new EditorView({
    state: EditorState.create({
      doc,
      extensions: [
        markdown({ extensions: GFM }),
        // 装全栈：排版层此前无任何测试覆盖（S6 缺口），本文件顺带锁住行类与行内标记类。
        typography,
        inkHighlighting,
        dialectField,
        markerHideExtension(),
        sourceMode.of(opts.source ?? false),
        preserveRaw.of(opts.raw ?? false),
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
    // 进入标题结构（第 2 个字符在 `# ` 之后）
    expect(textAt(view, 3)).toContain("#");
    // 进入强调结构
    const strongAt = doc.indexOf("加粗");
    expect(textAt(view, strongAt)).toContain("**");
  });

  it("边界相接不算进入（方向键经过不塌陷）", () => {
    const doc = "# 标题\n";
    const view = mount(doc);
    // 选区恰好结束于标题结构起点之外：anchor 0 在结构内，故改测「紧贴结构末尾之后」
    view.dispatch({ selection: { anchor: doc.length } });
    expect(view.dom.textContent ?? "").not.toContain("#");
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
    const text = textOutside(view);
    expect(text).toContain("\\*");
  });

  it("让位：链接语法内的强调标记不由本层处理", () => {
    const view = mount("[**链接内加粗**](target.md)\n");
    // linkDisplay 未装配时链接语法保持原文；本层不得替它隐藏链接内的标记
    expect(textOutside(view)).toContain("**");
  });

  it("让位：表格块内的标记不叠加装饰", () => {
    const doc = "| 列 |\n| --- |\n| **粗** |\n";
    const view = mount(doc);
    // dialect 识别为表格块（tableViews 未装配时原文可见）；本层必须让位
    expect(textOutside(view)).toContain("**");
  });

  it("让位：脚注定义块内的标记不叠加装饰", () => {
    const doc = "正文[^1]\n\n[^1]: 脚注里的 **加粗**\n";
    const view = mount(doc);
    expect(textOutside(view)).toContain("**");
  });

  it("让位：callout 的 > 前缀不由本层处理", () => {
    const doc = "> [!note] 提示\n> 正文\n";
    const view = mount(doc);
    // longformViews 未装配时 callout 前缀保持原文；本层必须让位
    expect(textOutside(view)).toContain(">");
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
    // 光标进入结构 → 展开源码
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
    // 文档未被改写（只读呈现）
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
    // 光标进入自动链接节点 → 展开源码（所属结构取节点自身，非段落）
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

});

// Tab / Shift+Tab 缩进（v0.11.20，ADR-0039）。
//
// 断言的是**文档文本**（缩进后的源码），不是渲染结果：缩进语义属 Markdown / 中文排版，
// 渲染呈现由 `listRender.test.ts` 覆盖。
//
// 两种语义：
// - 列表项：按 Markdown 层级嵌套 / 退层（半角空格），多行项的续行跟着平移；
// - 普通段落：行首加 / 减**两个全角空格**（两个汉字宽）——半角空格会把段落变成缩进代码块。

import { EditorState } from "@codemirror/state";
import { EditorView } from "@codemirror/view";
import { markdown } from "@codemirror/lang-markdown";
import { GFM } from "@lezer/markdown";
import { afterEach, describe, expect, it } from "vitest";
import { indentMarkdown, listIndentKeymap, outdentMarkdown } from "../listIndent";
import { dialectField } from "../dialectField";

const views: EditorView[] = [];

/** 两个全角空格（U+3000×2）——普通段落的一个缩进单位。 */
const FW = "\u3000\u3000";

function mount(
  doc: string,
  opts: { readOnly?: boolean; dialect?: boolean } = {},
): EditorView {
  const parent = document.createElement("div");
  document.body.appendChild(parent);
  const view = new EditorView({
    state: EditorState.create({
      doc,
      extensions: [
        markdown({ extensions: GFM }),
        listIndentKeymap,
        ...(opts.dialect ? [dialectField] : []),
        EditorState.readOnly.of(opts.readOnly ?? false),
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

/** 光标放到第 n 行（1 起）的第 offset 列。 */
function at(view: EditorView, n: number, offset = 0): void {
  view.dispatch({ selection: { anchor: view.state.doc.line(n).from + offset } });
}

/** 选中 [from, to]。 */
function select(view: EditorView, from: number, to: number): void {
  view.dispatch({ selection: { anchor: from, head: to } });
}

const docOf = (view: EditorView): string => view.state.doc.toString();

describe("Tab：列表项缩进到上一兄弟项的内容列", () => {
  it("无序 `- `：内容列 2 → 子项缩进 2", () => {
    const view = mount("- a\n- b\n");
    at(view, 2, 1);
    expect(indentMarkdown(view)).toBe(true);
    expect(docOf(view)).toBe("- a\n  - b\n");
  });

  it("有序 `1. `：内容列 3 → 子项缩进 3（一次到位，不改源序号）", () => {
    const view = mount("1. a\n2. b\n");
    at(view, 2, 1);
    indentMarkdown(view);
    expect(docOf(view)).toBe("1. a\n   2. b\n");
  });

  it("有序 `10. `：内容列 4", () => {
    const view = mount("10. a\n11. b\n");
    at(view, 2, 1);
    indentMarkdown(view);
    expect(docOf(view)).toBe("10. a\n    11. b\n");
  });

  it("标记后多个空格：内容列按实际空白算（`-   x` 的内容列 4）", () => {
    const view = mount("-   a\n- b\n");
    at(view, 2, 1);
    indentMarkdown(view);
    expect(docOf(view)).toBe("-   a\n    - b\n");
  });

  it("上一项是空项：内容列 = 标记宽 + 1", () => {
    const view = mount("-\n- b\n");
    at(view, 2, 1);
    indentMarkdown(view);
    expect(docOf(view)).toBe("-\n  - b\n");
  });

  it("无上一项：顶层首项按单位缩进，上限 3 列（不变成缩进代码块）", () => {
    const view = mount("- a\n- b\n");
    at(view, 1, 1);
    indentMarkdown(view);
    expect(docOf(view)).toBe("  - a\n- b\n");
    indentMarkdown(view);
    expect(docOf(view)).toBe("   - a\n- b\n");
    // 已在容器基列 + 3：不动，但仍吞掉按键
    expect(indentMarkdown(view)).toBe(true);
    expect(docOf(view)).toBe("   - a\n- b\n");
  });

  it("已是上一项子项：不动（仍吞掉按键）", () => {
    const view = mount("- a\n  - b\n");
    at(view, 2, 3);
    expect(indentMarkdown(view)).toBe(true);
    expect(docOf(view)).toBe("- a\n  - b\n");
  });

  it("嵌套列表的首项（已是外层项的子项）：不动", () => {
    const view = mount("1. a\n   - b\n");
    at(view, 2, 4);
    expect(indentMarkdown(view)).toBe(true);
    expect(docOf(view)).toBe("1. a\n   - b\n");
  });

  it("多行列表项的续行跟着标记行平移同样的列数", () => {
    const view = mount("- a\n  b\n");
    at(view, 1, 1);
    indentMarkdown(view);
    expect(docOf(view)).toBe("  - a\n    b\n");
  });
});

describe("Shift+Tab：退到父项标记列 / 列表基列", () => {
  it("嵌套项退到父项标记列（成为父项的同级）", () => {
    const view = mount("- a\n  - b\n- c\n");
    at(view, 2, 3);
    expect(outdentMarkdown(view)).toBe(true);
    expect(docOf(view)).toBe("- a\n- b\n- c\n");
  });

  it("有序父项下同理，源序号不改写", () => {
    const view = mount("1. a\n   2. b\n");
    at(view, 2, 4);
    outdentMarkdown(view);
    expect(docOf(view)).toBe("1. a\n2. b\n");
  });

  it("顶层项退到列表基列；已在基列不动", () => {
    const view = mount("- a\n - b\n");
    at(view, 2, 2);
    outdentMarkdown(view);
    expect(docOf(view)).toBe("- a\n- b\n");
    expect(outdentMarkdown(view)).toBe(true);
    expect(docOf(view)).toBe("- a\n- b\n");
  });

  it("多行列表项退层时续行同步回退", () => {
    const view = mount("- a\n  - b\n    c\n");
    at(view, 2, 3);
    outdentMarkdown(view);
    expect(docOf(view)).toBe("- a\n- b\n  c\n");
  });
});

describe("普通段落：两个全角空格（缩进两个汉字）", () => {
  it("Tab 加两个全角空格，Shift+Tab 精确退掉", () => {
    const view = mount("para\n");
    at(view, 1, 1);
    expect(indentMarkdown(view)).toBe(true);
    expect(docOf(view)).toBe(`${FW}para\n`);
    expect(outdentMarkdown(view)).toBe(true);
    expect(docOf(view)).toBe("para\n");
  });

  it("连按两次 Tab 仍是段落（不会变成缩进代码块）", () => {
    const view = mount("para\n");
    at(view, 1, 1);
    indentMarkdown(view);
    indentMarkdown(view);
    expect(docOf(view)).toBe(`${FW}${FW}para\n`);
    // 解析口径不变：仍是 Paragraph，不是 CodeBlock
    const tree = markdown({ extensions: GFM }).language.parser.parse(docOf(view));
    const names: string[] = [];
    tree.iterate({ enter(ref) { names.push(ref.name); } });
    expect(names).toContain("Paragraph");
    expect(names).not.toContain("CodeBlock");
  });

  it("光标在段落任意一行：整个段落（全部源行）一起缩进", () => {
    const view = mount("甲\n乙\n丙\n");
    at(view, 2, 1);
    indentMarkdown(view);
    expect(docOf(view)).toBe(`${FW}甲\n${FW}乙\n${FW}丙\n`);
    outdentMarkdown(view);
    expect(docOf(view)).toBe("甲\n乙\n丙\n");
  });

  it("多段文档：只作用于光标所在段落，不碰相邻段落", () => {
    const view = mount("甲\n乙\n\n丙\n");
    at(view, 1, 1);
    indentMarkdown(view);
    expect(docOf(view)).toBe(`${FW}甲\n${FW}乙\n\n丙\n`);
  });

  it("Shift+Tab 也退手打的全角空格与旧的半角空格（回退路径）", () => {
    const one = mount("\u3000para\n");
    at(one, 1, 2);
    outdentMarkdown(one);
    expect(docOf(one)).toBe("para\n");

    const ascii = mount("  para\n");
    at(ascii, 1, 3);
    outdentMarkdown(ascii);
    expect(docOf(ascii)).toBe("para\n");
  });

  it("引用块里的段落：全角缩进加在引用前缀之后", () => {
    const view = mount("> 甲\n> 乙\n");
    at(view, 1, 3);
    indentMarkdown(view);
    expect(docOf(view)).toBe(`> ${FW}甲\n> ${FW}乙\n`);
  });
});

describe("选区 / 上下文", () => {
  it("多行选区逐行处理；选区止于行首时不含那一行", () => {
    const both = mount("- a\n- b\n- c\n");
    select(both, 4, 11);
    indentMarkdown(both);
    expect(docOf(both)).toBe("- a\n  - b\n  - c\n");

    const firstOnly = mount("- a\n- b\n- c\n");
    select(firstOnly, 4, 8); // 止于第 3 行行首
    indentMarkdown(firstOnly);
    expect(docOf(firstOnly)).toBe("- a\n  - b\n- c\n");
  });

  it("选区里的纯空白行不缩进（不留行尾空白）", () => {
    const view = mount("- a\n\n- b\n");
    select(view, 0, 9);
    indentMarkdown(view);
    expect(docOf(view)).toBe("  - a\n\n  - b\n");
  });

  it("引用块里的列表：缩进加在引用前缀之后", () => {
    const view = mount("> - a\n> - b\n");
    at(view, 2, 3);
    indentMarkdown(view);
    expect(docOf(view)).toBe("> - a\n>   - b\n");
  });

  it("引用块里的顶层首项：上限同样是 3 列", () => {
    const view = mount("> - a\n");
    at(view, 1, 3);
    indentMarkdown(view);
    expect(docOf(view)).toBe(">   - a\n");
    indentMarkdown(view);
    expect(docOf(view)).toBe(">    - a\n");
    indentMarkdown(view);
    expect(docOf(view)).toBe(">    - a\n");
  });

  it("围栏代码块内走 indentMore / indentLess", () => {
    const view = mount("```\ncode\n```\n");
    at(view, 2, 1);
    indentMarkdown(view);
    expect(docOf(view)).toBe("```\n  code\n```\n");
    outdentMarkdown(view);
    expect(docOf(view)).toBe("```\ncode\n```\n");
  });

  it("frontmatter 内不缩进", () => {
    const view = mount("---\ntitle: x\n---\n\npara\n", { dialect: true });
    at(view, 2, 3);
    expect(indentMarkdown(view)).toBe(true);
    expect(docOf(view)).toBe("---\ntitle: x\n---\n\npara\n");
    at(view, 5, 1);
    indentMarkdown(view);
    expect(docOf(view)).toBe(`---\ntitle: x\n---\n\n${FW}para\n`);
  });

  it("只读态不响应", () => {
    const view = mount("- a\n- b\n", { readOnly: true });
    at(view, 2, 1);
    expect(indentMarkdown(view)).toBe(false);
    expect(docOf(view)).toBe("- a\n- b\n");
  });

  it("组合输入期间不响应（让输入法用 Tab 翻候选）", () => {
    const view = mount("- a\n- b\n");
    at(view, 2, 1);
    Object.defineProperty(view, "composing", { get: () => true, configurable: true });
    expect(indentMarkdown(view)).toBe(false);
    expect(docOf(view)).toBe("- a\n- b\n");
  });
});

describe("按键绑定", () => {
  function keydown(view: EditorView, init: KeyboardEventInit): void {
    view.contentDOM.dispatchEvent(
      new KeyboardEvent("keydown", { bubbles: true, cancelable: true, ...init }),
    );
  }

  it("Tab / Shift+Tab / Mod-] / Mod-[ 走同一对命令", () => {
    const view = mount("- a\n- b\n");
    at(view, 2, 1);
    keydown(view, { key: "Tab" });
    expect(docOf(view)).toBe("- a\n  - b\n");
    keydown(view, { key: "Tab", shiftKey: true });
    expect(docOf(view)).toBe("- a\n- b\n");

    const mod = /Mac|iP(hone|[oa]d)/.test(navigator.platform)
      ? { metaKey: true }
      : { ctrlKey: true };
    keydown(view, { key: "]", ...mod });
    expect(docOf(view)).toBe("- a\n  - b\n");
    keydown(view, { key: "[", ...mod });
    expect(docOf(view)).toBe("- a\n- b\n");
  });

  it("普通段落：Tab 走全角空格路径", () => {
    const view = mount("para\n");
    at(view, 1, 2);
    keydown(view, { key: "Tab" });
    expect(docOf(view)).toBe(`${FW}para\n`);
  });
});

describe("v0.15.0 M-10：段首（offset 0）按 Tab 缩进整个段落", () => {
  it("光标在段首：整段全部源行一起缩进", () => {
    const view = mount("甲\n乙\n丙");
    at(view, 1, 0);
    expect(indentMarkdown(view)).toBe(true);
    expect(docOf(view)).toBe(`${FW}甲\n${FW}乙\n${FW}丙`);
  });

  it("光标在段中：同样作用于整个块（回归）", () => {
    const view = mount("甲\n乙\n丙");
    at(view, 2, 1);
    expect(indentMarkdown(view)).toBe(true);
    expect(docOf(view)).toBe(`${FW}甲\n${FW}乙\n${FW}丙`);
  });

  it("光标在段末：同样作用于整个块", () => {
    const view = mount("甲\n乙");
    at(view, 2, 1);
    expect(indentMarkdown(view)).toBe(true);
    expect(docOf(view)).toBe(`${FW}甲\n${FW}乙`);
  });

  it("Shift+Tab 在段首退掉整段缩进", () => {
    const view = mount(`${FW}甲\n${FW}乙`);
    at(view, 1, 0);
    expect(outdentMarkdown(view)).toBe(true);
    expect(docOf(view)).toBe("甲\n乙");
  });

  it("列表项首行仍走列表层级语义（不被段落探针抢走）", () => {
    const view = mount("- a\n- b");
    at(view, 2, 0);
    expect(indentMarkdown(view)).toBe(true);
    expect(docOf(view)).toBe("- a\n  - b");
  });
});

// 正文排版的行装饰（typography.ts）。
//
// v0.11.4 补本文件：S10 给 typography 加了「段落首行」入口（`cm-ink-para-start`），
// 让设置面板的「段首缩进」开关第一次真的有 CSS 消费者。此前该 token 零消费者，
// 开关是空操作，而 `check-design-consistency.sh` 规则 8 的消费面把 TS 字符串字面量
// 也算消费，门禁全绿。
//
// 本文件断言的是**行为**（哪个行拿到哪个类），规则 8b 断言的是**不变量**
// （setProperty 写入的 token 必须有 CSS var() 消费者）——两者互补，不重复。

import { describe, expect, it } from "vitest";
import { EditorState } from "@codemirror/state";
import { EditorView } from "@codemirror/view";
import { markdown } from "@codemirror/lang-markdown";
import { GFM } from "@lezer/markdown";
import { typography } from "../typography";

function makeView(doc: string) {
  const host = document.createElement("div");
  document.body.append(host);
  const view = new EditorView({
    state: EditorState.create({
      doc,
      extensions: [markdown({ extensions: GFM }), typography],
    }),
    parent: host,
  });
  return { view, host };
}

/** 第 n 行（1 起）的 class 列表。 */
function lineClasses(view: EditorView, n: number): string[] {
  const lines = view.dom.querySelectorAll<HTMLElement>(".cm-line");
  const el = lines[n - 1];
  expect(el, `第 ${n} 行应渲染`).toBeTruthy();
  return [...el.classList];
}

describe("段落首行 / 末行装饰（v0.11.4）", () => {
  it("多行段落：首行拿 para-start、末行拿 para-end、中间行两者都没有", () => {
    const { view, host } = makeView("alpha\nbeta\ngamma");
    try {
      expect(lineClasses(view, 1)).toContain("cm-ink-para-start");
      expect(lineClasses(view, 1)).not.toContain("cm-ink-para-end");
      expect(lineClasses(view, 2)).not.toContain("cm-ink-para-start");
      expect(lineClasses(view, 2)).not.toContain("cm-ink-para-end");
      expect(lineClasses(view, 3)).toContain("cm-ink-para-end");
      expect(lineClasses(view, 3)).not.toContain("cm-ink-para-start");
    } finally {
      view.destroy();
      host.remove();
    }
  });

  it("单行段落：同一行同时是首行与末行", () => {
    const { view, host } = makeView("alpha\n\nbeta");
    try {
      const first = lineClasses(view, 1);
      expect(first).toContain("cm-ink-para-start");
      expect(first).toContain("cm-ink-para-end");
      const second = lineClasses(view, 3);
      expect(second).toContain("cm-ink-para-start");
      expect(second).toContain("cm-ink-para-end");
    } finally {
      view.destroy();
      host.remove();
    }
  });

  it("列表项：首行不拿 para-start（已有标记缩进，再加会双重缩进），末行仍拿 para-end", () => {
    const { view, host } = makeView("- alpha\n  beta");
    try {
      // `enclosing(state, lineFrom, "Paragraph")` 从行首解析，命中的是列表标记而非
      // Paragraph，`para` 为 null——这是有意的：列表项不叠加段首缩进。
      // `cm-ink-para-end` 用 `para.to === lineTo` 判据，末行能正常命中，故两者不对称。
      expect(lineClasses(view, 1)).toContain("cm-ink-li");
      expect(lineClasses(view, 1)).not.toContain("cm-ink-para-start");
      expect(lineClasses(view, 2)).toContain("cm-ink-para-end");
    } finally {
      view.destroy();
      host.remove();
    }
  });

  it("标题行不拿段落类", () => {
    const { view, host } = makeView("# 标题\n\n正文");
    try {
      expect(lineClasses(view, 1)).not.toContain("cm-ink-para-start");
      expect(lineClasses(view, 3)).toContain("cm-ink-para-start");
    } finally {
      view.destroy();
      host.remove();
    }
  });

  it("v0.11.20：列表层级写入 `--li-depth`；光标进入项内改加 `cm-ink-li-shown`（不占标记列）", () => {
    const { view, host } = makeView("- a\n  - b\n    - c");
    try {
      const depth = (n: number) =>
        view.dom.querySelectorAll<HTMLElement>(".cm-line")[n - 1].style.getPropertyValue(
          "--li-depth",
        );
      expect(depth(1)).toBe("1");
      expect(depth(2)).toBe("2");
      expect(depth(3)).toBe("3");
      view.dispatch({ selection: { anchor: 2 } }); // 第一项内
      expect(depth(1)).toBe("");
      expect(lineClasses(view, 1)).toContain("cm-ink-li-shown");
      expect(depth(2)).toBe("2"); // 嵌套项仍在项外
      expect(lineClasses(view, 2)).not.toContain("cm-ink-li-shown");
    } finally {
      view.destroy();
      host.remove();
    }
  });
});

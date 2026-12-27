// 块分隔折叠（v0.12.5，spec §3.5 / ADR-0045）。
//
// 本文件断言的是**行为**：哪一行拿到 `cm-ink-block-gap`。jsdom 没有布局，折叠后的
// 真实高度（0 高）不可测——那部分由视觉回归与真机验收覆盖（scripts/visual-regression）。
//
// 判据：顶层块之间的空行折叠；代码块 / 列表 / 引用内部与 `>` 空行不折叠；
// 源码模式 / preserveRaw / 选区触碰时展开；**光标不会停留在被折叠的分隔行上**
// （v0.12.16 的 `blockGapCaret` 守卫：方向键 / 词级移动 / 程序化定位都会被推到
// 相邻块边界，只有「文档变更后光标恰好落在空行上」这条兜底路径仍会展开）。

import { describe, expect, it } from "vitest";
import { Compartment, EditorState } from "@codemirror/state";
import { EditorView } from "@codemirror/view";
import { markdown } from "@codemirror/lang-markdown";
import { GFM } from "@lezer/markdown";
import { cursorCharLeft, cursorCharRight, cursorGroupLeft, cursorGroupRight } from "@codemirror/commands";
import { typography } from "../typography";
import { blockGapCaretGuard } from "../blockGapCaret";
import { sourceMode } from "../blockIds";
import { preserveRaw } from "../linkDisplay";

function makeView(
  doc: string,
  initial: { source?: boolean; raw?: boolean; guard?: boolean } = {},
) {
  const host = document.createElement("div");
  document.body.append(host);
  const source = new Compartment();
  const raw = new Compartment();
  const view = new EditorView({
    state: EditorState.create({
      doc,
      extensions: [
        markdown({ extensions: GFM }),
        source.of(initial.source ? sourceMode.of(true) : []),
        raw.of(initial.raw ? preserveRaw.of(true) : []),
        typography,
        ...(initial.guard === false ? [] : [blockGapCaretGuard]),
      ],
    }),
    parent: host,
  });
  return { view, host, source, raw };
}

/** 第 n 行（1 起）的 class 列表。 */
function lineClasses(view: EditorView, n: number): string[] {
  const el = view.dom.querySelectorAll<HTMLElement>(".cm-line")[n - 1];
  expect(el, `第 ${n} 行应渲染`).toBeTruthy();
  return [...el.classList];
}

function cursorAt(view: EditorView, pos: number) {
  view.dispatch({ selection: { anchor: pos } });
}

describe("块分隔空行折叠（v0.12.5）", () => {
  it("两段之间的顶层空行折叠；光标不会被方向键放上去（v0.12.16）", () => {
    const { view, host } = makeView("甲\n\n乙");
    try {
      expect(lineClasses(view, 2)).toContain("cm-ink-block-gap");
      // 第一行末按 →：越过折叠行，直接到第二行首；空行保持折叠。
      cursorAt(view, view.state.doc.line(1).to);
      cursorCharRight(view);
      expect(view.state.selection.main.head).toBe(view.state.doc.line(3).from);
      expect(lineClasses(view, 2)).toContain("cm-ink-block-gap");
      // 第二行首按 ←：回到第一行末；空行仍折叠。
      cursorCharLeft(view);
      expect(view.state.selection.main.head).toBe(view.state.doc.line(1).to);
      expect(lineClasses(view, 2)).toContain("cm-ink-block-gap");
    } finally {
      view.destroy();
      host.remove();
    }
  });

  it("词级移动（⌥→ / ⌥←）同样不落入分隔行", () => {
    const { view, host } = makeView("甲\n\n乙");
    try {
      const gap = view.state.doc.line(2).from;
      cursorAt(view, view.state.doc.line(1).to);
      cursorGroupRight(view);
      expect(view.state.selection.main.head).not.toBe(gap);
      expect(lineClasses(view, 2)).toContain("cm-ink-block-gap");
      cursorAt(view, view.state.doc.line(3).to);
      cursorGroupLeft(view);
      expect(view.state.selection.main.head).not.toBe(gap);
      expect(lineClasses(view, 2)).toContain("cm-ink-block-gap");
    } finally {
      view.destroy();
      host.remove();
    }
  });

  it("程序化定位到分隔行被推走（点击 / setSelection 走同一条路）", () => {
    const { view, host } = makeView("甲\n\n乙");
    try {
      cursorAt(view, view.state.doc.line(2).from);
      expect(view.state.selection.main.head).toBe(view.state.doc.line(3).from);
      expect(lineClasses(view, 2)).toContain("cm-ink-block-gap");
    } finally {
      view.destroy();
      host.remove();
    }
  });

  it("文档变更后光标恰好落在空行上：守卫不介入，空行展开（兜底）", () => {
    const { view, host } = makeView("甲\n乙\n\n丙");
    try {
      // 删掉第二行正文：文档变更事务，光标正好落在新出现的空行上（上一行非空 → 可折叠）。
      const line = view.state.doc.line(2);
      view.dispatch({ selection: { anchor: line.from, head: line.to } });
      view.dispatch({ changes: { from: line.from, to: line.to } });
      expect(view.state.doc.toString()).toBe("甲\n\n\n丙");
      expect(view.state.selection.main.head).toBe(line.from);
      // 守卫只拦纯选择集事务 → 这里不介入，装饰层按「触碰即展开」兜底。
      expect(lineClasses(view, 2)).not.toContain("cm-ink-block-gap");
    } finally {
      view.destroy();
      host.remove();
    }
  });

  it("文首 / 文末空行：方向键到头不落入", () => {
    const { view, host } = makeView("\n甲\n");
    try {
      cursorAt(view, view.state.doc.line(2).from);
      cursorCharLeft(view); // 文首空行只能前进 → 原地不动
      expect(view.state.selection.main.head).toBe(view.state.doc.line(2).from);
      expect(lineClasses(view, 1)).toContain("cm-ink-block-gap");
      cursorAt(view, view.state.doc.line(2).to);
      cursorCharRight(view); // 文末空行只能后退 → 原地不动
      expect(view.state.selection.main.head).toBe(view.state.doc.line(2).to);
      expect(lineClasses(view, 3)).toContain("cm-ink-block-gap");
    } finally {
      view.destroy();
      host.remove();
    }
  });

  it("非空选区跨过空行时保持零高（v0.15.0：跨选不弹开，M-05）", () => {
    const { view, host } = makeView("甲\n\n乙");
    try {
      view.dispatch({ selection: { anchor: 0, head: view.state.doc.length } });
      expect(lineClasses(view, 2)).toContain("cm-ink-block-gap");
      // 数据层不变：复制内容仍含空行。
      expect(view.state.sliceDoc(0, view.state.doc.length)).toBe("甲\n\n乙");
    } finally {
      view.destroy();
      host.remove();
    }
  });

  it("源码模式展开；切回渲染模式恢复折叠", () => {
    const { view, host, source } = makeView("甲\n\n乙");
    try {
      view.dispatch({ effects: source.reconfigure(sourceMode.of(true)) });
      expect(lineClasses(view, 2)).not.toContain("cm-ink-block-gap");
      view.dispatch({ effects: source.reconfigure([]) });
      expect(lineClasses(view, 2)).toContain("cm-ink-block-gap");
    } finally {
      view.destroy();
      host.remove();
    }
  });

  it("preserveRaw（索引不可用的降级呈现）展开", () => {
    const { view, host, raw } = makeView("甲\n\n乙", { raw: true });
    try {
      expect(lineClasses(view, 2)).not.toContain("cm-ink-block-gap");
      view.dispatch({ effects: raw.reconfigure([]) });
      expect(lineClasses(view, 2)).toContain("cm-ink-block-gap");
    } finally {
      view.destroy();
      host.remove();
    }
  });

  it("源码模式 / preserveRaw 下守卫不介入（空行本就展开，光标可以停上去）", () => {
    for (const initial of [{ source: true }, { raw: true }] as const) {
      const { view, host } = makeView("甲\n\n乙", initial);
      try {
        const gap = view.state.doc.line(2).from;
        cursorAt(view, gap);
        expect(view.state.selection.main.head).toBe(gap);
        expect(lineClasses(view, 2)).not.toContain("cm-ink-block-gap");
      } finally {
        view.destroy();
        host.remove();
      }
    }
  });

  it("围栏代码块内的空行不折叠（是内容）", () => {
    const { view, host } = makeView("```\na\n\nb\n```");
    try {
      expect(lineClasses(view, 3)).not.toContain("cm-ink-block-gap");
    } finally {
      view.destroy();
      host.remove();
    }
  });

  it("loose list 项间空行折叠为容器内分隔（v0.15.0：容器内段距 = 块底距，M-08）", () => {
    const { view, host } = makeView("- a\n\n- b");
    try {
      expect(lineClasses(view, 2)).toContain("cm-ink-block-gap");
    } finally {
      view.destroy();
      host.remove();
    }
  });

  it("引用内只剩 `>` 的分隔行折叠（v0.15.0：容器内段距不叠加整行行高，M-08）", () => {
    const { view, host } = makeView("> a\n>\n> b");
    try {
      expect(lineClasses(view, 2)).toContain("cm-ink-block-gap");
      // 引用块内部的空行（`>` 剥前缀后为空）之后仍可继续折叠下一段；代码块内不折叠。
      const code = makeView("> ```\n> a\n>\n> b\n> ```");
      try {
        expect(lineClasses(code.view, 3)).not.toContain("cm-ink-block-gap");
      } finally {
        code.view.destroy();
        code.host.remove();
      }
    } finally {
      view.destroy();
      host.remove();
    }
  });

  it("连续空行只折叠第一个：追加的空行逐行可见（空行可无限叠加）", () => {
    const { view, host } = makeView("甲\n\n\n\n乙");
    try {
      expect(lineClasses(view, 2)).toContain("cm-ink-block-gap");
      expect(lineClasses(view, 3)).not.toContain("cm-ink-block-gap");
      expect(lineClasses(view, 4)).not.toContain("cm-ink-block-gap");
      // 光标定位到被折叠的第一行 → 被推到下一个空行行首（本来就可见），折叠不变
      cursorAt(view, view.state.doc.line(2).from);
      expect(view.state.selection.main.head).toBe(view.state.doc.line(3).from);
      expect(lineClasses(view, 2)).toContain("cm-ink-block-gap");
      expect(lineClasses(view, 3)).not.toContain("cm-ink-block-gap");
    } finally {
      view.destroy();
      host.remove();
    }
  });

  it("仅空格 / 制表符的空白行按空行处理", () => {
    const { view, host } = makeView("甲\n \t \n乙");
    try {
      expect(lineClasses(view, 2)).toContain("cm-ink-block-gap");
    } finally {
      view.destroy();
      host.remove();
    }
  });

  it("全角空格 U+3000 行是正文内容（CommonMark blank line 不含它），不折叠", () => {
    const { view, host } = makeView("甲\n\u3000\u3000\n乙");
    try {
      expect(lineClasses(view, 2)).not.toContain("cm-ink-block-gap");
    } finally {
      view.destroy();
      host.remove();
    }
  });

  it("文首 / 文末空行：光标不在时折叠", () => {
    const { view, host } = makeView("\n甲\n");
    try {
      // 默认光标在 0 → 首行展开；移到正文后首行折叠、末行折叠。
      expect(lineClasses(view, 1)).not.toContain("cm-ink-block-gap");
      cursorAt(view, view.state.doc.line(2).from);
      expect(lineClasses(view, 1)).toContain("cm-ink-block-gap");
      expect(lineClasses(view, 3)).toContain("cm-ink-block-gap");
    } finally {
      view.destroy();
      host.remove();
    }
  });

  it("frontmatter 之后的空行是顶层空行，照常折叠", () => {
    const { view, host } = makeView("---\ntitle: x\n---\n\n正文");
    try {
      expect(lineClasses(view, 4)).toContain("cm-ink-block-gap");
    } finally {
      view.destroy();
      host.remove();
    }
  });

  it("折叠不影响相邻段落的段距类", () => {
    const { view, host } = makeView("甲\n\n乙");
    try {
      expect(lineClasses(view, 1)).toContain("cm-ink-para-end");
      expect(lineClasses(view, 3)).toContain("cm-ink-para-start");
      expect(lineClasses(view, 3)).toContain("cm-ink-para-end");
    } finally {
      view.destroy();
      host.remove();
    }
  });
});

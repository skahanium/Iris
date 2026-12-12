import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { EditorState } from "@codemirror/state";
import { EditorView } from "@codemirror/view";
import { acceptCompletion, startCompletion } from "@codemirror/autocomplete";
import { keymap } from "@codemirror/view";
import { defaultKeymap, history, historyKeymap } from "@codemirror/commands";
import { markdown } from "@codemirror/lang-markdown";
import { waitFor } from "@testing-library/react";
import { blockIdExtension } from "../blockIds";
import {
  linkCompletion,
  posInsideCode,
  sanitizeTransientWikilinks,
} from "../linkCompletion";

const h = vi.hoisted(() => ({
  linkCandidates: vi.fn(),
  executeCommand: vi.fn(),
}));

vi.mock("../../ipc/commands", () => ({
  linkCandidates: h.linkCandidates,
  executeCommand: h.executeCommand,
}));

const hosts: HTMLElement[] = [];

function makeView(doc = "", withBlockKeys = false) {
  const host = document.createElement("div");
  document.body.append(host);
  hosts.push(host);
  const view = new EditorView({
    state: EditorState.create({
      doc,
      extensions: [
        ...(withBlockKeys
          ? [
              history(),
              blockIdExtension(),
              keymap.of([...defaultKeymap, ...historyKeymap]),
              markdown(),
            ]
          : []),
        linkCompletion("note.md"),
      ],
    }),
    parent: host,
  });
  return view;
}

function pressEnter(view: EditorView) {
  view.contentDOM.dispatchEvent(
    new KeyboardEvent("keydown", {
      key: "Enter",
      code: "Enter",
      keyCode: 13,
      bubbles: true,
      cancelable: true,
    }),
  );
}

function type(view: EditorView, text: string) {
  const pos = view.state.selection.main.head;
  view.dispatch({
    changes: { from: pos, insert: text },
    selection: { anchor: pos + text.length },
    userEvent: "input.type",
  });
}

afterEach(() => {
  for (const host of hosts.splice(0)) host.remove();
  document.querySelectorAll(".cm-tooltip-autocomplete").forEach((el) => el.remove());
});

beforeEach(() => {
  h.linkCandidates.mockReset();
  h.executeCommand.mockReset();
});

describe("sanitizeTransientWikilinks", () => {
  it("只剥未闭合的补全触发符；已闭合的 wikilink 原样保留", () => {
    expect(sanitizeTransientWikilinks("参考 [[术语")).toBe("参考 术语");
    expect(sanitizeTransientWikilinks("参考 [[文献]] 后")).toBe("参考 [[文献]] 后");
    expect(sanitizeTransientWikilinks("[[a]] 和 [[b")).toBe("[[a]] 和 b");
    expect(sanitizeTransientWikilinks("[[文献|别名]]")).toBe("[[文献|别名]]");
    expect(sanitizeTransientWikilinks("[[文献#标题]]")).toBe("[[文献#标题]]");
    expect(sanitizeTransientWikilinks("[[a[[b]]")).toBe("[[a[[b]]");
  });

  it("代码区内的 [[ 原样保留", () => {
    const inline = "`[[code`";
    const fence = "```\n[[code\n```\n";
    expect(sanitizeTransientWikilinks(inline)).toBe(inline);
    expect(sanitizeTransientWikilinks(fence)).toBe(fence);
  });

  it("没有 [[ 时原样返回，不触发解析", () => {
    expect(sanitizeTransientWikilinks("普通 [单括号](x.md)")).toBe(
      "普通 [单括号](x.md)",
    );
  });

  it("未闭合触发符一并剥离；已闭合的嵌套形态按原文保留", () => {
    expect(sanitizeTransientWikilinks("[[a[[b]]")).toBe("[[a[[b]]");
    expect(sanitizeTransientWikilinks("[[a[[b")).toBe("ab");
    expect(sanitizeTransientWikilinks("[[a[[b]]c")).toBe("[[a[[b]]c");
  });

  it("代码区内的 ]] 不当作闭合符，不破坏代码内容", () => {
    const line = "x [[y `]]` z";
    expect(sanitizeTransientWikilinks(line)).toBe("x y `]]` z");
    const fence = "[[查询\n```\n]]\n```\n";
    expect(sanitizeTransientWikilinks(fence)).toBe("查询\n```\n]]\n```\n");
  });

  it("闭合符只认同一行；跨行 [[ 的后续行不受影响", () => {
    expect(sanitizeTransientWikilinks("[[foo\nbar]]")).toBe("foo\nbar]]");
    expect(sanitizeTransientWikilinks("[[foo\n[[bar]]")).toBe("foo\n[[bar]]");
  });

  it("查询外的孤立 ]] 是普通文本", () => {
    expect(sanitizeTransientWikilinks("a ]] b")).toBe("a ]] b");
  });

  // 手动性能口径（同 Rust 侧 `#[ignore]`）：IRIS_PERF=1 npx vitest run 本文件。
  it.skipIf(!process.env.IRIS_PERF)(
    "perf：30k 文档含 [[ 时单次 sanitize 在 50ms 输入预算内",
    () => {
      const para = "这是正文段落，含公式 $E=mc^2$ 与 [[待补全 的查询。\n\n";
      const code = "```ts\nconst s = \"[[ not a link ]]\";\n```\n\n";
      let doc = "";
      while (doc.length < 30_000) doc += para + code;
      const runs = 20;
      const samples: number[] = [];
      for (let i = 0; i < runs; i += 1) {
        const t0 = performance.now();
        sanitizeTransientWikilinks(doc);
        samples.push(performance.now() - t0);
      }
      samples.sort((a, b) => a - b);
      const p50 = samples[Math.floor(runs * 0.5)];
      const p95 = samples[Math.min(runs - 1, Math.floor(runs * 0.95))];
      console.log(
        `sanitize_30k p50=${p50.toFixed(2)}ms p95=${p95.toFixed(2)}ms len=${doc.length}`,
      );
      expect(p95).toBeLessThan(50);
    },
  );
});

describe("posInsideCode", () => {
  it("区分代码区与正文，供补全与保存守卫共用", () => {
    const state = EditorState.create({ doc: "正文\n\n```\n[[\n```\n" });
    expect(posInsideCode(state, 2)).toBe(false);
    expect(posInsideCode(state, 9)).toBe(true);
  });
});

describe("linkCompletion", () => {
  it("输入 [[ 自动打开候选（activateOnTyping）", async () => {
    h.linkCandidates.mockResolvedValue([
      { doc: "lit.md", title: "文献", block_id: null, snapshot: "文献", kind: "doc" },
    ]);
    const view = makeView();
    view.focus();
    type(view, "[[");
    await waitFor(
      () => expect(document.querySelector(".cm-tooltip-autocomplete")).toBeTruthy(),
      { timeout: 1000 },
    );
    view.destroy();
  });

  it("输入 [[ 打开候选，选中后经 link.insert 落标准 Markdown", async () => {
    h.linkCandidates.mockResolvedValue([
      {
        doc: "lit.md",
        title: "文献",
        block_id: null,
        snapshot: "文献",
        kind: "doc",
      },
    ]);
    h.executeCommand.mockResolvedValue({ markdown: "[文献](lit.md)" });
    const view = makeView();
    view.focus();
    type(view, "[[");
    // activateOnTyping 有 100ms 延迟；显式 start 保证确定性。
    startCompletion(view);
    await waitFor(() =>
      expect(document.querySelector(".cm-tooltip-autocomplete")).toBeTruthy(),
    );
    expect(document.body.textContent).toContain("文献");
    // autocomplete 的 interactionDelay 默认 75ms；等过窗口再接受。
    await new Promise((resolve) => setTimeout(resolve, 120));
    expect(acceptCompletion(view)).toBe(true);
    await waitFor(() => expect(view.state.doc.toString()).toBe("[文献](lit.md)"));
    expect(view.state.doc.toString()).not.toContain("[[");
    expect(h.executeCommand).toHaveBeenCalledWith(
      "link.insert",
      expect.objectContaining({
        sourceDoc: "note.md",
        targetDoc: "lit.md",
      }),
      expect.anything(),
    );
    view.destroy();
  });

  it("补全打开时 Enter 接受候选，不插入块分隔（与 blockId 键位共存）", async () => {
    h.linkCandidates.mockResolvedValue([
      {
        doc: "lit.md",
        title: "文献",
        block_id: null,
        snapshot: "文献",
        kind: "doc",
      },
    ]);
    h.executeCommand.mockResolvedValue({ markdown: "[文献](lit.md)" });
    const view = makeView("", true);
    view.focus();
    type(view, "[[");
    startCompletion(view);
    await waitFor(() =>
      expect(document.querySelector(".cm-tooltip-autocomplete")).toBeTruthy(),
    );
    await new Promise((resolve) => setTimeout(resolve, 120));
    pressEnter(view);
    await waitFor(() => expect(view.state.doc.toString()).toBe("[文献](lit.md)"));
    expect(view.state.doc.toString()).not.toContain("\n");
    view.destroy();
  });

  it("块候选携带 blockId，选中后插入块引用", async () => {
    h.linkCandidates.mockResolvedValue([
      {
        doc: "lit.md",
        title: "文献",
        block_id: "b0b0b",
        snapshot: "关键段落",
        kind: "block",
      },
    ]);
    h.executeCommand.mockResolvedValue({
      markdown: "[关键段落](lit.md#^b0b0b)",
    });
    const view = makeView();
    view.focus();
    type(view, "[[");
    startCompletion(view);
    await waitFor(() =>
      expect(document.querySelector(".cm-tooltip-autocomplete")).toBeTruthy(),
    );
    await new Promise((resolve) => setTimeout(resolve, 120));
    expect(acceptCompletion(view)).toBe(true);
    await waitFor(() =>
      expect(view.state.doc.toString()).toBe("[关键段落](lit.md#^b0b0b)"),
    );
    expect(h.executeCommand).toHaveBeenCalledWith(
      "link.insert",
      expect.objectContaining({ targetBlock: "b0b0b" }),
      expect.anything(),
    );
    view.destroy();
  });

  it("行内代码/围栏代码里的 [[ 不触发补全", async () => {
    h.linkCandidates.mockResolvedValue([
      { doc: "lit.md", title: "文献", block_id: null, snapshot: "文献", kind: "doc" },
    ]);
    const view = makeView("`[[`");
    view.focus();
    view.dispatch({ selection: { anchor: 3 } });
    startCompletion(view);
    await new Promise((resolve) => setTimeout(resolve, 200));
    expect(document.querySelector(".cm-tooltip-autocomplete")).toBeNull();
    expect(h.linkCandidates).not.toHaveBeenCalled();
    view.destroy();
  });

  it("候选查询失败时保留原文，不产生半截链接", async () => {
    h.linkCandidates.mockRejectedValue(new Error("boom"));
    const view = makeView("[[");
    view.focus();
    view.dispatch({ selection: { anchor: 2 } });
    startCompletion(view);
    await new Promise((resolve) => setTimeout(resolve, 150));
    expect(view.state.doc.toString()).toBe("[[");
    view.destroy();
  });
});

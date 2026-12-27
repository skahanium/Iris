import { afterEach, describe, expect, it, vi } from "vitest";
import { EditorState, type Extension } from "@codemirror/state";
import { EditorView } from "@codemirror/view";
import { history, undo } from "@codemirror/commands";
import { markdown } from "@codemirror/lang-markdown";
import { GFM } from "@lezer/markdown";
import { handlePaste, pasteExtension, type PasteDeps } from "../paste";

const views: EditorView[] = [];

afterEach(() => {
  for (const view of views.splice(0)) {
    view.destroy();
    view.dom.parentElement?.remove();
  }
});

function makeView(
  doc: string,
  deps: PasteDeps,
  opts: { readOnly?: boolean; extra?: Extension[] } = {},
) {
  const host = document.createElement("div");
  document.body.append(host);
  const view = new EditorView({
    state: EditorState.create({
      doc,
      extensions: [
        history(),
        markdown({ extensions: GFM }),
        pasteExtension(deps),
        EditorState.readOnly.of(opts.readOnly ?? false),
        ...(opts.extra ?? []),
      ],
    }),
    parent: host,
  });
  views.push(view);
  return { view, host };
}

interface ClipboardOpts {
  html?: string;
  text?: string;
  files?: File[];
}

function clipboard(opts: ClipboardOpts): DataTransfer {
  const files = opts.files ?? [];
  return {
    files,
    items: files.map((f) => ({
      kind: "file",
      type: f.type,
      getAsFile: () => f,
    })),
    getData: (t: string) =>
      t === "text/html" ? (opts.html ?? "") : t === "text/plain" ? (opts.text ?? "") : "",
  } as unknown as DataTransfer;
}

function pasteEvent(data: DataTransfer): ClipboardEvent {
  const ev = new Event("paste", { bubbles: true, cancelable: true });
  Object.defineProperty(ev, "clipboardData", { value: data });
  return ev as unknown as ClipboardEvent;
}

function pngFile(bytes: number[] = [0x89, 0x50, 0x4e, 0x47]): File {
  return new File([new Uint8Array(bytes)], "shot.png", { type: "image/png" });
}

function expectedBase64(bytes: number[]): string {
  return btoa(String.fromCharCode(...bytes));
}

function makeDeps(overrides: Partial<PasteDeps> = {}) {
  const onError = vi.fn();
  const saveAsset = vi.fn(async (_args: { doc: string; ext: string; data: string }) => ({
    path: "assets/1700000000000-abcd1234.png",
  }));
  const deps: PasteDeps = {
    docPath: "notes/a.md",
    saveAsset,
    onError,
    ...overrides,
  };
  return { deps, saveAsset, onError };
}

describe("粘贴：HTML 富文本清洗为 Markdown", () => {
  it("经 paste 扩展接管：一次事务替换选区、进入撤销栈、可整体撤销", () => {
    const { deps, onError } = makeDeps();
    const { view } = makeView("前后", deps);
    view.dispatch({ selection: { anchor: 1 } });
    const spy = vi.spyOn(view, "dispatch");
    const changes: string[] = [];
    const ev = pasteEvent(
      clipboard({ html: "<p><strong>加粗</strong> 与 <em>斜体</em></p>", text: "加粗 与 斜体" }),
    );
    view.contentDOM.dispatchEvent(ev);
    expect(ev.defaultPrevented).toBe(true);
    expect(view.state.doc.toString()).toBe("前**加粗** 与 *斜体*后");
    expect(spy).toHaveBeenCalledTimes(1);
    expect(onError).not.toHaveBeenCalled();
    undo(view);
    expect(view.state.doc.toString()).toBe("前后");
    void changes;
    spy.mockRestore();
  });

  it("纯文本粘贴不拦截（交给 CM6 默认粘贴）", () => {
    const { deps } = makeDeps();
    const { view } = makeView("前后", deps);
    view.dispatch({ selection: { anchor: 1 } });
    const ev = pasteEvent(clipboard({ text: "纯文本" }));
    expect(handlePaste(ev, view, deps)).toBe(false);
    expect(ev.defaultPrevented).toBe(false);
    expect(view.state.doc.toString()).toBe("前后");
  });

  it("清洗后为空的 HTML 回退到纯文本（不拦截）", () => {
    const { deps } = makeDeps();
    const { view } = makeView("甲", deps);
    const ev = pasteEvent(clipboard({ html: "<script>x</script>", text: "回退" }));
    expect(handlePaste(ev, view, deps)).toBe(false);
    expect(ev.defaultPrevented).toBe(false);
  });

  it("HTML 片段只产出 Markdown，不保留样式/脚本", () => {
    const { deps } = makeDeps();
    const { view } = makeView("", deps);
    const ev = pasteEvent(
      clipboard({
        html: '<h2 style="color:red">标题</h2><p onclick="x()">正文 <a href="https://example.com">链</a></p><script>alert(1)</script>',
      }),
    );
    expect(handlePaste(ev, view, deps)).toBe(true);
    expect(view.state.doc.toString()).toBe("## 标题\n\n正文 [链](https://example.com)");
  });
});

describe("粘贴：剪贴板图片经 doc.saveAsset 落盘", () => {
  it("成功后插入标准图片链接（替换选区）、单事务、可撤销", async () => {
    const bytes = [0x89, 0x50, 0x4e, 0x47];
    const { deps, saveAsset, onError } = makeDeps();
    const { view } = makeView("前选区后", deps);
    view.dispatch({ selection: { anchor: 1, head: 3 } });
    const spy = vi.spyOn(view, "dispatch");
    const ev = pasteEvent(clipboard({ files: [pngFile(bytes)] }));
    expect(handlePaste(ev, view, deps)).toBe(true);
    expect(ev.defaultPrevented).toBe(true);
    await vi.waitFor(() => expect(saveAsset).toHaveBeenCalledTimes(1));
    expect(saveAsset.mock.calls[0][0]).toEqual({
      doc: "notes/a.md",
      ext: "png",
      data: expectedBase64(bytes),
    });
    await vi.waitFor(() =>
      expect(view.state.doc.toString()).toBe(
        "前![图片](assets/1700000000000-abcd1234.png)后",
      ),
    );
    expect(spy).toHaveBeenCalledTimes(1);
    expect(view.state.selection.main.head).toBe(1 + "![图片](assets/1700000000000-abcd1234.png)".length);
    expect(onError).not.toHaveBeenCalled();
    undo(view);
    expect(view.state.doc.toString()).toBe("前选区后");
    spy.mockRestore();
  });

  it("MIME 映射：jpeg → jpg、gif、webp", async () => {
    for (const [mime, ext] of [
      ["image/jpeg", "jpg"],
      ["image/gif", "gif"],
      ["image/webp", "webp"],
    ] as const) {
      const { deps, saveAsset } = makeDeps();
      const { view } = makeView("", deps);
      const file = new File([new Uint8Array([1, 2, 3])], "x", { type: mime });
      const ev = pasteEvent(clipboard({ files: [file] }));
      expect(handlePaste(ev, view, deps)).toBe(true);
      await vi.waitFor(() => expect(saveAsset).toHaveBeenCalledTimes(1));
      expect(saveAsset.mock.calls[0][0].ext).toBe(ext);
    }
  });

  it("落盘失败：显式提示且不插入坏链接、不产生事务", async () => {
    const { deps, onError } = makeDeps({
      saveAsset: vi.fn(async () => {
        throw { code: "IO", message: "磁盘已满" };
      }),
    });
    const { view } = makeView("原文", deps);
    const spy = vi.spyOn(view, "dispatch");
    const ev = pasteEvent(clipboard({ files: [pngFile()] }));
    expect(handlePaste(ev, view, deps)).toBe(true);
    expect(ev.defaultPrevented).toBe(true);
    await vi.waitFor(() => expect(onError).toHaveBeenCalledTimes(1));
    const message = String(onError.mock.calls[0][0]);
    expect(message).toContain("磁盘已满");
    expect(message).toContain("未插入链接");
    expect(view.state.doc.toString()).toBe("原文");
    expect(spy).not.toHaveBeenCalled();
  });

  it("内核未返回路径：显式失败，不插入链接", async () => {
    const { deps, onError } = makeDeps({
      saveAsset: vi.fn(async () => ({ path: "" })),
    });
    const { view } = makeView("原文", deps);
    const ev = pasteEvent(clipboard({ files: [pngFile()] }));
    expect(handlePaste(ev, view, deps)).toBe(true);
    await vi.waitFor(() => expect(onError).toHaveBeenCalledTimes(1));
    expect(String(onError.mock.calls[0][0])).toContain("未返回附件路径");
    expect(view.state.doc.toString()).toBe("原文");
  });

  it("不支持的图片 MIME：显式提示、不调用 saveAsset", () => {
    const { deps, saveAsset, onError } = makeDeps();
    const { view } = makeView("原文", deps);
    const file = new File([new Uint8Array([1])], "x.bmp", { type: "image/bmp" });
    const ev = pasteEvent(clipboard({ files: [file] }));
    expect(handlePaste(ev, view, deps)).toBe(true);
    expect(onError).toHaveBeenCalledTimes(1);
    expect(String(onError.mock.calls[0][0])).toContain("不支持粘贴该图片格式");
    expect(saveAsset).not.toHaveBeenCalled();
    expect(view.state.doc.toString()).toBe("原文");
  });

  it("没有打开的文档（docPath 为空）：显式提示、不落盘", () => {
    const { deps, saveAsset, onError } = makeDeps({ docPath: "" });
    const { view } = makeView("原文", deps);
    const ev = pasteEvent(clipboard({ files: [pngFile()] }));
    expect(handlePaste(ev, view, deps)).toBe(true);
    expect(onError).toHaveBeenCalledTimes(1);
    expect(String(onError.mock.calls[0][0])).toContain("没有打开的文档");
    expect(saveAsset).not.toHaveBeenCalled();
    expect(view.state.doc.toString()).toBe("原文");
  });
});

describe("粘贴：只读态", () => {
  it("只读态不落盘、不改文档，并阻止默认插入", () => {
    const { deps, saveAsset, onError } = makeDeps();
    const { view } = makeView("原文", deps, { readOnly: true });
    const spy = vi.spyOn(view, "dispatch");
    const imageEv = pasteEvent(clipboard({ files: [pngFile()] }));
    expect(handlePaste(imageEv, view, deps)).toBe(true);
    expect(imageEv.defaultPrevented).toBe(true);
    expect(saveAsset).not.toHaveBeenCalled();
    const htmlEv = pasteEvent(clipboard({ html: "<p><strong>加粗</strong></p>" }));
    expect(handlePaste(htmlEv, view, deps)).toBe(true);
    expect(htmlEv.defaultPrevented).toBe(true);
    expect(onError).not.toHaveBeenCalled();
    expect(view.state.doc.toString()).toBe("原文");
    expect(spy).not.toHaveBeenCalled();
  });
});

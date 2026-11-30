import { afterEach, describe, expect, it, vi } from "vitest";

const invoke = vi.hoisted(() => vi.fn());

vi.mock("@tauri-apps/api/core", () => ({ invoke }));

import {
  backlinksFor,
  blockGet,
  blockGetById,
  docSaveExecutor,
  executeCommand,
  linksForSource,
  listCommands,
} from "../commands";
import { SaveCoordinator } from "../../editor/autosave";

afterEach(() => {
  invoke.mockReset();
});

describe("docSaveExecutor", () => {
  it("保存请求固定携带 hasDoc 上下文（when=HasDoc 复核）", async () => {
    invoke.mockResolvedValueOnce({ ok: true, value: { hash: "h1" } });
    const save = docSaveExecutor("论文/main.md");
    const result = await save("内容", "h0");
    expect(result).toEqual({ hash: "h1" });

    expect(invoke).toHaveBeenCalledTimes(1);
    const [name, args] = invoke.mock.calls[0];
    expect(name).toBe("command_execute");
    expect(args.request.id).toBe("doc.save");
    expect(args.request.params).toEqual({
      path: "论文/main.md",
      content: "内容",
      expectedHash: "h0",
    });
    expect(args.request.context).toEqual({ hasDoc: true, isDirty: true });
  });

  it("真实 SaveCoordinator 经 docSaveExecutor 只 mock 传输层即可落盘", async () => {
    invoke.mockResolvedValueOnce({ ok: true, value: { hash: "h1", mtime_ms: 1 } });
    const coordinator = new SaveCoordinator("", "h0", {
      save: docSaveExecutor("论文/main.md"),
    });
    coordinator.noteChange("真实保存内容");
    await coordinator.requestSave();

    expect(coordinator.isDirty()).toBe(false);
    expect(coordinator.getStatus().kind).toBe("saved");
    expect(invoke).toHaveBeenCalledTimes(1);
    const [name, args] = invoke.mock.calls[0];
    expect(name).toBe("command_execute");
    expect(args.request.id).toBe("doc.save");
    expect(args.request.params).toEqual({
      path: "论文/main.md",
      content: "真实保存内容",
      expectedHash: "h0",
    });
    coordinator.dispose();
  });
});

describe("命令通道", () => {
  it("executeCommand 透传 context", async () => {
    invoke.mockResolvedValueOnce({ ok: true, value: null });
    await executeCommand("doc.reload", { path: "a.md" }, { hasDoc: true, isDirty: false });
    const [, args] = invoke.mock.calls[0];
    expect(args.request.context).toEqual({ hasDoc: true, isDirty: false });
  });

  it("listCommands 携带上下文过滤", async () => {
    invoke.mockResolvedValueOnce([]);
    await listCommands({ hasDoc: true, isDirty: false });
    const [, args] = invoke.mock.calls[0];
    expect(args.context).toEqual({ hasDoc: true, isDirty: false });
  });
});

describe("块只读查询（S0）", () => {
  it("blockGet 走只读 IPC，参数为 doc/address", async () => {
    const record = {
      doc: "a.md",
      address: "#1/¶2",
      block_id: "a1b2c",
      kind: "paragraph",
      start_byte: 5,
      end_byte: 12,
      start_utf16: 5,
      end_utf16: 12,
      text: "段落 ^a1b2c",
    };
    invoke.mockResolvedValueOnce(record);
    await expect(blockGet("a.md", "#1/¶2")).resolves.toEqual(record);
    expect(invoke).toHaveBeenCalledWith("block_get", { doc: "a.md", address: "#1/¶2" });
  });

  it("linksForSource 与 backlinksFor 走只读 IPC", async () => {
    invoke.mockResolvedValueOnce([]);
    await linksForSource("a.md");
    expect(invoke).toHaveBeenLastCalledWith("links_for_source", { doc: "a.md" });

    invoke.mockResolvedValueOnce([]);
    await backlinksFor("b.md", "b0b0b");
    expect(invoke).toHaveBeenLastCalledWith("backlinks_for", {
      doc: "b.md",
      blockId: "b0b0b",
    });

    invoke.mockResolvedValueOnce([]);
    await backlinksFor("b.md");
    expect(invoke).toHaveBeenLastCalledWith("backlinks_for", {
      doc: "b.md",
      blockId: null,
    });
  });

  it("blockGetById 走只读 IPC，参数为 id", async () => {
    invoke.mockResolvedValueOnce({
      doc: "a.md",
      address: "#1/¶2",
      block_id: "a1b2c",
      kind: "paragraph",
      start_byte: 5,
      end_byte: 12,
      start_utf16: 5,
      end_utf16: 12,
      text: "段落 ^a1b2c",
    });
    await blockGetById("a1b2c");
    expect(invoke).toHaveBeenCalledWith("block_get_by_id", { id: "a1b2c" });
  });
});

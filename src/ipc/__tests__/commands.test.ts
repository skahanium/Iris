import { afterEach, describe, expect, it, vi } from "vitest";

const invoke = vi.hoisted(() => vi.fn());
const convertFileSrc = vi.hoisted(() => vi.fn((p: string) => `asset://localhost/${p}`));

// v0.12.18 B7a：`toAssetSrc` 封装了 core 的 `convertFileSrc`，mock 必须同时提供它。
vi.mock("@tauri-apps/api/core", () => ({ invoke, convertFileSrc }));

import {
  backlinksFor,
  blockGet,
  blockGetById,
  docSaveExecutor,
  executeCommand,
  linksForSource,
  listCommands,
  setPropertyAndSync,
  toAssetSrc,
} from "../commands";
import { SaveCoordinator } from "../../editor/autosave";

afterEach(() => {
  invoke.mockReset();
  convertFileSrc.mockClear();
});

describe("toAssetSrc（v0.12.18 B7a / debt G19）", () => {
  it("文件系统绝对路径经 convertFileSrc 转 asset URL", () => {
    expect(toAssetSrc("/vault/assets/fig.png")).toBe("asset://localhost//vault/assets/fig.png");
    expect(convertFileSrc).toHaveBeenCalledWith("/vault/assets/fig.png");
  });

  it("已是 URL（视觉回归 mock 的 dev server / data / asset URL）时直通，不调 convertFileSrc", () => {
    for (const url of ["http://localhost:5173/fig.png", "data:image/png;base64,AAA", "asset://x"]) {
      expect(toAssetSrc(url)).toBe(url);
    }
    expect(convertFileSrc).not.toHaveBeenCalled();
  });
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

describe("setPropertyAndSync（spec §3.1 自写协议）", () => {
  const docContent = (text: string, hash: string) => ({
    rel_path: "a.md",
    text,
    hash,
    mtime_ms: 1,
    original_line_ending: "lf" as const,
  });

  it("写前 ensureSaved、expectedHash 取写前 hash、写后重挂缓冲", async () => {
    const calls: string[] = [];
    const ensureSaved = vi.fn(async () => {
      calls.push("ensureSaved");
      return true;
    });
    const readDoc = vi.fn(async (path: string) => {
      calls.push(`readDoc:${path}`);
      return calls.filter((c) => c.startsWith("readDoc")).length === 1
        ? docContent("---\nk: 旧\n---\n", "h0")
        : docContent("---\nk: 新\n---\n", "h1");
    });
    const attachDoc = vi.fn((path: string, _text: string, hash: string) => {
      calls.push(`attachDoc:${path}:${hash}`);
    });
    invoke.mockResolvedValueOnce({
      ok: true,
      value: { hash: "h1", key: "k", value: "新" },
    });

    const result = await setPropertyAndSync({
      doc: "a.md",
      key: "k",
      value: "新",
      ensureSaved,
      readDoc,
      attachDoc,
    });

    expect(result).toEqual({ hash: "h1", key: "k", value: "新" });
    // 协议顺序：冲刷 → 读 hash → 写 → 读新文 → 重挂
    expect(calls).toEqual([
      "ensureSaved",
      "readDoc:a.md",
      "readDoc:a.md",
      "attachDoc:a.md:h1",
    ]);
    const [name, args] = invoke.mock.calls[0];
    expect(name).toBe("command_execute");
    expect(args.request.id).toBe("property.set");
    expect(args.request.params.expectedHash).toBe("h0");
    // 重挂的是写后内容（旧缓冲不得回滚属性）
    expect(attachDoc.mock.calls[0][1]).toBe("---\nk: 新\n---\n");
  });

  it("ensureSaved 失败则不写不挂", async () => {
    const ensureSaved = vi.fn(async () => false);
    const readDoc = vi.fn();
    const attachDoc = vi.fn();
    const result = await setPropertyAndSync({
      doc: "a.md",
      key: "k",
      value: "x",
      ensureSaved,
      readDoc,
      attachDoc,
    });
    expect(result).toBeNull();
    expect(invoke).not.toHaveBeenCalled();
    expect(readDoc).not.toHaveBeenCalled();
    expect(attachDoc).not.toHaveBeenCalled();
  });
});

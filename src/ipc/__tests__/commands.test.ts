import { afterEach, describe, expect, it, vi } from "vitest";

const invoke = vi.hoisted(() => vi.fn());

vi.mock("@tauri-apps/api/core", () => ({ invoke }));

import { docSaveExecutor, executeCommand, listCommands } from "../commands";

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

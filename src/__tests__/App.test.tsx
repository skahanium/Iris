import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";

const h = vi.hoisted(() => {
  type FakeStatus = {
    kind: string;
    baselineHash: string;
    savedAt?: string;
    message?: string;
  };
  type FakeCoordinatorOptions = {
    onStatus?: (status: FakeStatus) => void;
  };
  type CloseHandler = (event: { preventDefault: () => void }) => unknown;

  const open = vi.fn();
  const confirm = vi.fn();
  const listCommands = vi.fn();
  const executeCommand = vi.fn();
  const readDoc = vi.fn();
  const docList = vi.fn();
  const close = vi.fn();
  let closeHandler: CloseHandler | null = null;
  const onCloseRequested = vi.fn(async (handler: CloseHandler) => {
    closeHandler = handler;
    return () => {};
  });

  type EventHandler = (event: { payload: unknown }) => void;
  const eventHandlers = new Map<string, EventHandler[]>();
  const listen = vi.fn(async (name: string, handler: EventHandler) => {
    const list = eventHandlers.get(name) ?? [];
    list.push(handler);
    eventHandlers.set(name, list);
    return () => {
      eventHandlers.set(
        name,
        (eventHandlers.get(name) ?? []).filter((h) => h !== handler),
      );
    };
  });
  // 传输层统一为 iris:kernel；测试按逻辑事件名发送。
  const emit = async (name: string, payload: unknown) => {
    const envelope = { payload: { name, payload } };
    for (const handler of eventHandlers.get("iris:kernel") ?? []) {
      await handler(envelope);
    }
  };

  const instances: FakeSaveCoordinator[] = [];

  class FakeSaveCoordinator {
    dirty = false;
    status: FakeStatus = { kind: "saved", baselineHash: "h0" };
    latest = "";
    disposed = false;
    private readonly opts: FakeCoordinatorOptions;

    constructor(text: string, _hash: string, opts: FakeCoordinatorOptions) {
      this.latest = text;
      this.opts = opts;
      instances.push(this);
    }

    noteChange(text: string, _composing = false): void {
      this.latest = text;
      this.dirty = true;
      this.emit({ kind: "dirty", baselineHash: "h0" });
    }

    async requestSave(): Promise<void> {
      this.dirty = false;
      this.emit({ kind: "saved", baselineHash: "h1" });
    }

    isDirty(): boolean {
      return this.dirty;
    }

    getStatus(): FakeStatus {
      return this.status;
    }

    getLatestText(): string {
      return this.latest;
    }

    setBaseline(hash: string): void {
      this.dirty = true;
      this.emit({ kind: "dirty", baselineHash: hash });
    }

    resolveConflict(text: string, hash: string): void {
      this.latest = text;
      this.dirty = false;
      this.emit({ kind: "saved", baselineHash: hash });
    }

    markExternalConflict(): void {
      this.emit({ kind: "conflict", baselineHash: "h0" });
    }

    dispose(): void {
      this.disposed = true;
    }

    emit(status: FakeStatus): void {
      this.status = status;
      this.opts.onStatus?.(status);
    }
  }

  const saveBeforeClose = vi.fn(
    async (
      coordinator: FakeSaveCoordinator,
      ask: (message: string) => Promise<boolean>,
      done: () => void,
    ) => {
      if (!coordinator.isDirty()) {
        done();
        return;
      }
      await coordinator.requestSave();
      if (!coordinator.isDirty()) {
        done();
        return;
      }
      if (await ask("有未保存的更改，仍要关闭？")) done();
    },
  );

  const errorText = (e: unknown): string =>
    e && typeof e === "object" && "message" in e
      ? String((e as { message: unknown }).message)
      : String(e);

  return {
    open,
    confirm,
    listCommands,
    executeCommand,
    readDoc,
    docList,
    close,
    onCloseRequested,
    listen,
    eventHandlers,
    emit,
    getCloseHandler: () => closeHandler,
    setCloseHandler: (handler: CloseHandler | null) => {
      closeHandler = handler;
    },
    instances,
    FakeSaveCoordinator,
    saveBeforeClose,
    errorText,
  };
});

vi.mock("@tauri-apps/plugin-dialog", () => ({
  open: h.open,
  confirm: h.confirm,
}));

vi.mock("@tauri-apps/api/window", () => ({
  getCurrentWindow: () => ({
    close: h.close,
    onCloseRequested: h.onCloseRequested,
  }),
}));

vi.mock("@tauri-apps/api/event", () => ({
  listen: h.listen,
}));

vi.mock("../ipc/commands", () => ({
  listCommands: h.listCommands,
  executeCommand: h.executeCommand,
  readDoc: h.readDoc,
  docList: h.docList,
  indexStatus: async () => ({
    state: "ready",
    done: 0,
    total: 0,
    docs: 0,
    blocks: 0,
    parse_errors: 0,
  }),
  indexErrors: async () => [],
  docSaveExecutor: (relPath: string) => async (content: string, expectedHash: string) => {
    const value = (await h.executeCommand(
      "doc.save",
      { path: relPath, content, expectedHash },
      { hasDoc: true, isDirty: true },
    )) as { hash: string } | null;
    return { hash: value?.hash ?? "h1" };
  },
}));

vi.mock("../editor/autosave", () => ({
  SaveCoordinator: h.FakeSaveCoordinator,
  saveBeforeClose: h.saveBeforeClose,
  errorText: h.errorText,
}));

import App from "../App";

const vaultInfo = {
  root: "/vault",
  name: "vault",
  docs: [{ rel_path: "a.md", title: "a", size: 5, mtime_ms: 0 }],
  warnings: [],
};

const docContent = {
  rel_path: "a.md",
  text: "hello",
  hash: "h0",
  mtime_ms: 0,
  original_line_ending: "lf",
};

const commands = [
  {
    id: "app.about",
    title: "关于 Iris",
    description: "",
    visibility: "public",
    milestone: "M0",
    shortcut: null,
  },
  {
    id: "app.openVault",
    title: "打开文件夹…",
    description: "",
    visibility: "internal",
    milestone: "M0",
    shortcut: "Cmd+O",
  },
  {
    id: "doc.create",
    title: "新建文档",
    description: "",
    visibility: "public",
    milestone: "M0",
    shortcut: "Cmd+N",
  },
  {
    id: "doc.reload",
    title: "重新载入",
    description: "",
    visibility: "internal",
    milestone: "M0",
    shortcut: null,
  },
  {
    id: "editor.toggleSource",
    title: "切换源码模式",
    description: "",
    visibility: "public",
    milestone: "M1a",
    shortcut: null,
  },
];

afterEach(cleanup);

beforeEach(() => {
  h.open.mockReset();
  h.confirm.mockReset();
  h.listCommands.mockReset();
  h.executeCommand.mockReset();
  h.readDoc.mockReset();
  h.docList.mockReset();
  h.docList.mockResolvedValue([]);
  h.close.mockReset();
  h.onCloseRequested.mockClear();
  h.listen.mockClear();
  h.eventHandlers.clear();
  h.saveBeforeClose.mockClear();
  h.instances.length = 0;
  h.setCloseHandler(null);

  h.open.mockResolvedValue("/vault");
  h.confirm.mockResolvedValue(false);
  h.listCommands.mockResolvedValue(commands);
  h.readDoc.mockResolvedValue(docContent);
  h.executeCommand.mockImplementation(async (id: string) => {
    if (id === "app.about") return { name: "Iris", version: "0.1.0" };
    if (id === "app.openVault") return vaultInfo;
    if (id === "doc.reload") return docContent;
    if (id === "doc.create")
      return { rel_path: "new.md", hash: "h-new", mtime_ms: 0 };
    if (id === "doc.save") return { hash: "h-save", mtime_ms: 0 };
    if (id === "editor.toggleSource") return { action: "toggleSource" };
    return {};
  });
});

async function mountWithDoc() {
  render(<App />);
  await waitFor(() => expect(h.listCommands).toHaveBeenCalled());
  fireEvent.click(screen.getByText("打开…"));
  await screen.findByTitle("a.md");
  fireEvent.click(screen.getByTitle("a.md"));
  await waitFor(() => expect(h.instances).toHaveLength(1));
  return h.instances[0];
}

describe("App 导航守卫与关窗", () => {
  it("脏状态打开新 vault：确认取消则不调用 openVault", async () => {
    const coordinator = await mountWithDoc();
    coordinator.dirty = true;
    coordinator.requestSave = vi.fn(async () => {
      // 保存失败：保持 dirty
    });
    h.open.mockResolvedValue("/vault2");
    h.confirm.mockResolvedValue(false);

    fireEvent.click(screen.getByText("打开…"));

    await waitFor(() => expect(h.confirm).toHaveBeenCalledTimes(1));
    expect(
      h.executeCommand.mock.calls.filter(([id]) => id === "app.openVault"),
    ).toHaveLength(1);
  });

  it("脏状态新建文档：确认取消则不调用 doc.create", async () => {
    const coordinator = await mountWithDoc();
    coordinator.dirty = true;
    coordinator.requestSave = vi.fn(async () => {
      // 保存失败：保持 dirty
    });
    h.confirm.mockResolvedValue(false);

    fireEvent.keyDown(window, { key: "n", metaKey: true });

    await waitFor(() => expect(h.confirm).toHaveBeenCalled());
    expect(
      h.executeCommand.mock.calls.some(([id]) => id === "doc.create"),
    ).toBe(false);
  });

  it("脏状态从命令面板重新载入：确认取消则不调用 doc.reload", async () => {
    const coordinator = await mountWithDoc();
    coordinator.dirty = true;
    coordinator.requestSave = vi.fn(async () => {
      // 保存失败：保持 dirty
    });
    h.confirm.mockResolvedValue(false);

    fireEvent.keyDown(window, { key: "k", metaKey: true });
    const input = await screen.findByLabelText("命令过滤");
    fireEvent.change(input, { target: { value: "重新载入" } });
    fireEvent.click(screen.getByText("重新载入"));

    await waitFor(() => expect(h.confirm).toHaveBeenCalled());
    expect(
      h.executeCommand.mock.calls.some(([id]) => id === "doc.reload"),
    ).toBe(false);
  });

  it("关窗：保存成功后关闭窗口", async () => {
    const coordinator = await mountWithDoc();
    coordinator.dirty = true;
    coordinator.requestSave = vi.fn(async () => {
      coordinator.dirty = false;
      coordinator.emit({ kind: "saved", baselineHash: "h1" });
    });
    await waitFor(() => expect(h.getCloseHandler()).not.toBeNull());

    const event = { preventDefault: vi.fn() };
    await act(async () => {
      await h.getCloseHandler()!(event);
    });

    expect(event.preventDefault).toHaveBeenCalled();
    expect(h.saveBeforeClose).toHaveBeenCalledTimes(1);
    expect(h.close).toHaveBeenCalledTimes(1);
  });

  it("关窗：保存失败且用户取消确认则不关闭", async () => {
    const coordinator = await mountWithDoc();
    coordinator.dirty = true;
    coordinator.requestSave = vi.fn(async () => {
      // 保存失败：保持 dirty
    });
    h.confirm.mockResolvedValue(false);
    await waitFor(() => expect(h.getCloseHandler()).not.toBeNull());

    const event = { preventDefault: vi.fn() };
    await act(async () => {
      await h.getCloseHandler()!(event);
    });

    expect(event.preventDefault).toHaveBeenCalled();
    expect(h.close).not.toHaveBeenCalled();
  });

  it("覆盖再次冲突时保留冲突对话框", async () => {
    const coordinator = await mountWithDoc();
    coordinator.emit({ kind: "conflict", baselineHash: "h0" });
    expect(await screen.findByText("写入冲突")).toBeTruthy();

    coordinator.requestSave = vi.fn(async () => {
      coordinator.emit({ kind: "conflict", baselineHash: "h1" });
    });
    h.readDoc.mockResolvedValue({ ...docContent, hash: "h-new" });

    fireEvent.click(screen.getByText("覆盖"));

    await waitFor(() => expect(h.readDoc).toHaveBeenCalled());
    expect(screen.getByText("写入冲突")).toBeTruthy();
  });

  it("⌘P 经 doc.openQuickly 命令后再打开面板", async () => {
    await mountWithDoc();
    h.executeCommand.mockClear();
    fireEvent.keyDown(window, { key: "p", metaKey: true });
    await waitFor(() =>
      expect(
        h.executeCommand.mock.calls.some(([id]) => id === "doc.openQuickly"),
      ).toBe(true),
    );
    expect(await screen.findByLabelText("快速打开过滤")).toBeTruthy();
  });

  it("源码模式命令只切换装饰，不触发保存", async () => {
    h.readDoc.mockResolvedValue({ ...docContent, text: "alpha ^a1b2c" });
    const coordinator = await mountWithDoc();
    const save = vi.spyOn(coordinator, "requestSave");
    expect(document.querySelector(".cm-block-id")).toBeTruthy();

    fireEvent.keyDown(window, { key: "k", metaKey: true });
    const input = await screen.findByLabelText("命令过滤");
    fireEvent.change(input, { target: { value: "源码" } });
    fireEvent.click(await screen.findByText("切换源码模式"));

    await waitFor(() => expect(document.querySelector(".cm-block-id")).toBeNull());
    expect(document.querySelector(".cm-block-id-source")?.textContent).toBe("^a1b2c");
    expect(save).not.toHaveBeenCalled();
    expect(
      h.executeCommand.mock.calls.some(([id]) => id === "editor.toggleSource"),
    ).toBe(true);
  });

  it("外部修改干净文档：自动采纳磁盘内容，不弹冲突框", async () => {
    const coordinator = await mountWithDoc();
    coordinator.dirty = false;
    h.readDoc.mockClear();
    h.readDoc.mockResolvedValue({ ...docContent, text: "disk", hash: "h-disk" });

    await act(async () => {
      await h.emit("doc.changed", { relPath: "a.md", change: "modified" });
    });

    await waitFor(() => expect(h.readDoc).toHaveBeenCalledWith("a.md"));
    await waitFor(() => expect(screen.queryByText("写入冲突")).toBeNull());
  });

  it("外部修改脏文档：进入冲突三选一，不自动覆盖", async () => {
    const coordinator = await mountWithDoc();
    coordinator.dirty = true;
    h.readDoc.mockResolvedValue({ ...docContent, text: "disk", hash: "h-disk" });

    await act(async () => {
      await h.emit("doc.changed", { relPath: "a.md", change: "modified" });
    });

    expect(await screen.findByText("写入冲突")).toBeTruthy();
  });

  it("外部新建或文档集合变化：树刷新", async () => {
    await mountWithDoc();
    h.docList.mockResolvedValue([
      ...vaultInfo.docs,
      { rel_path: "b.md", title: "b", size: 1, mtime_ms: 0 },
    ]);
    await act(async () => {
      await h.emit("doc.changed", { relPath: "b.md", change: "created" });
    });
    expect(await screen.findByTitle("b.md")).toBeTruthy();
  });

  it("当前文档被外部删除：提示失效并保留缓冲", async () => {
    await mountWithDoc();
    await act(async () => {
      await h.emit("doc.changed", { relPath: "a.md", change: "deleted" });
    });
    expect(await screen.findByText(/已在外部删除或移动/)).toBeTruthy();
  });

  it("非法文件名文档显示只读标记", async () => {
    h.executeCommand.mockImplementation(async (id: string) => {
      if (id === "app.about") return { name: "Iris", version: "0.1.0" };
      if (id === "app.openVault") {
        return {
          ...vaultInfo,
          warnings: [{ kind: "invalid_name", path: "a.md", message: "" }],
        };
      }
      return {};
    });

    await mountWithDoc();
    expect(await screen.findByText("只读（文件名非法）")).toBeTruthy();
  });
});

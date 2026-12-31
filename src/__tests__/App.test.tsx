import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { Profiler } from "react";
import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/react";
import { EditorView } from "@codemirror/view";
import { linkViews } from "../editor/linkViews";
import { resetImeStateForTests } from "../shared/ime";
import { danglingLinks, invalidLinks, missingAssets, preserveRaw } from "../editor/linkDisplay";

const h = vi.hoisted(() => {
  type FakeStatus = {
    kind: string;
    baselineHash: string;
    savedAt?: string;
    message?: string;
  };
  type FakeCoordinatorOptions = {
    onStatus?: (status: FakeStatus) => void;
    /** App 传入的真实保存执行器（→ `doc.save`）；fake 在 `requestSave` 里调用它。 */
    save?: (content: string, expectedHash: string) => Promise<{ hash: string }>;
  };
  type CloseHandler = (event: { preventDefault: () => void }) => unknown;

  const open = vi.fn();
  const confirm = vi.fn();
  const listCommands = vi.fn();
  const executeCommand = vi.fn();
  const cancelCommand = vi.fn();
  const reloadPage = vi.fn();
  const readDoc = vi.fn();
  const docList = vi.fn();
  const blockAt = vi.fn();
  const blockGet = vi.fn();
  const blockGetById = vi.fn();
  const outline = vi.fn();
  const missingAssets = vi.fn();
  const invalidLinks = vi.fn();
  const fileList = vi.fn();
  const linkCandidates = vi.fn();
  const linksForSource = vi.fn();
  const backlinksFor = vi.fn();
  const propertiesGet = vi.fn();
  const typesGet = vi.fn();
  const searchFullText = vi.fn();
  const viewsList = vi.fn();
  const viewQuery = vi.fn();
  const indexErrors = vi.fn();
  const viewNoteModel = vi.fn();
  const viewStateGet = vi.fn();
  const setViewState = vi.fn();
  const renameDoc = vi.fn();
  const moveDoc = vi.fn();
  const rewriteLinks = vi.fn();
  const setPropertyAndSync = vi.fn();
  // M6-8G：准入快照与插槽激活（默认空快照 / 成功 null；用例按需覆盖）。
  const pluginAdmission = vi.fn();
  const pluginSlotActivate = vi.fn();
  // M6-8H：安全模式状态与两个入口（默认未挂起；用例按需覆盖）。
  const pluginSafeModeState = vi.fn();
  const pluginSafeModeApply = vi.fn();
  const close = vi.fn();
  // Windows 自绘标题栏（ADR-0026）的窗口控制 mock
  const minimize = vi.fn(async () => undefined);
  const toggleMaximize = vi.fn(async () => undefined);
  const isMaximized = vi.fn(async () => false);
  const onResized = vi.fn(async (_handler: () => void) => () => {});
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
  // 属性面板 mock 由各用例自行设定返回值
  propertiesGet.mockResolvedValue({
    doc: "a.md",
    type: "source",
    properties: [
      { key: "type", type: "text", value: "source" },
      { key: "title", type: "text", value: "样例" },
    ],
    warnings: [],
  });
  typesGet.mockResolvedValue({
    dialect: 1,
    types: {
      source: {
        properties: {
          title: { type: "text", label: "标题" },
          year: { type: "number" },
        },
        property_order: ["title", "year"],
      },
    },
    warnings: [],
  });
  setPropertyAndSync.mockResolvedValue({ hash: "h1", key: "title", value: "新标题" });

  class FakeSaveCoordinator {
    dirty = false;
    status: FakeStatus = { kind: "saved", baselineHash: "h0" };
    latest = "";
    savedText = "";
    disposed = false;
    private readonly opts: FakeCoordinatorOptions;

    constructor(text: string, _hash: string, opts: FakeCoordinatorOptions) {
      this.latest = text;
      this.savedText = text;
      this.opts = opts;
      instances.push(this);
    }

    noteChange(text: string, _composing = false): void {
      this.latest = text;
      this.dirty = text !== this.savedText;
      if (this.dirty) this.emit({ kind: "dirty", baselineHash: "h0" });
    }

    async requestSave(): Promise<void> {
      if (!this.dirty) return;
      // v0.12.15 / B6b：走 App 传入的真实 `save`（→ executeCommand("doc.save")），与生产
      // SaveCoordinator 一致——此前 fake 直接改状态不落盘，视图「返回表格」后重新读盘拿不到
      // 编辑后的源码（内核 `view_note_model` 读盘，不再读编辑器缓冲）。
      const { hash } = (await this.opts.save?.(this.latest, "h0")) ?? { hash: "h1" };
      this.savedText = this.latest;
      this.dirty = false;
      this.emit({ kind: "saved", baselineHash: hash });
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
      this.dirty = this.latest !== this.savedText;
      this.emit({ kind: "dirty", baselineHash: hash });
    }

    resolveConflict(text: string, hash: string): void {
      this.latest = text;
      this.savedText = text;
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

  return {
    open,
    confirm,
    listCommands,
    executeCommand,
    cancelCommand,
    reloadPage,
    readDoc,
    docList,
    blockAt,
    blockGet,
    blockGetById,
    outline,
    missingAssets,
    invalidLinks,
    fileList,
    linkCandidates,
    linksForSource,
    backlinksFor,
    propertiesGet,
    typesGet,
    searchFullText,
    viewsList,
    viewQuery,
    indexErrors,
    viewNoteModel,
    viewStateGet,
    setViewState,
    renameDoc,
    moveDoc,
    rewriteLinks,
    setPropertyAndSync,
    pluginAdmission,
    pluginSlotActivate,
    pluginSafeModeState,
    pluginSafeModeApply,
    close,
    minimize,
    toggleMaximize,
    isMaximized,
    onResized,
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
  };
});

// v0.16.8：设置内搜索的几何 marker 断言需要测试钩子；默认关闭（等价于非测试构建），
// 仅用例显式打开 hook 并记录 test_marker，避免影响其余 App 用例。
const markerLog = vi.hoisted(() => ({
  hook: false,
  entries: [] as Array<{ step: string; data: unknown }>,
}));

vi.mock("../ipc/testHooks", async (importOriginal) => {
  const actual = await importOriginal<typeof import("../ipc/testHooks")>();
  return {
    ...actual,
    testConfig: vi.fn(async () =>
      markerLog.hook ? { hook: true, vault: "/vault" } : null,
    ),
    testMarker: vi.fn(async (step: string, data?: unknown) => {
      markerLog.entries.push({ step, data });
    }),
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
    minimize: h.minimize,
    toggleMaximize: h.toggleMaximize,
    isMaximized: h.isMaximized,
    onResized: h.onResized,
  }),
}));

vi.mock("@tauri-apps/api/event", () => ({
  listen: h.listen,
}));

vi.mock("../shell/appMenu", () => ({
  installAppMenu: vi.fn(async () => undefined),
}));

vi.mock("../shell/reload", () => ({
  reloadPage: h.reloadPage,
}));

vi.mock("../ipc/commands", () => ({
  assetUrl: async () => null,
  toAssetSrc: (abs: string) => abs,
  listCommands: h.listCommands,
  executeCommand: h.executeCommand,
  // M6-7：开库与索引长任务都带 runId / 取消入口，mock 需与真实模块同形。
  newRunId: () => "run-test",
  cancelCommand: h.cancelCommand,
  readDoc: h.readDoc,
  docList: h.docList,
  blockAt: h.blockAt,
  blockGet: h.blockGet,
  blockGetById: h.blockGetById,
  outline: h.outline,
  missingAssets: h.missingAssets,
  invalidLinks: h.invalidLinks,
  fileList: h.fileList,
  linkCandidates: h.linkCandidates,
  linksForSource: h.linksForSource,
  backlinksFor: h.backlinksFor,
  propertiesGet: h.propertiesGet,
  typesGet: h.typesGet,
  searchFullText: h.searchFullText,
  viewsList: h.viewsList,
  viewQuery: h.viewQuery,
  viewNoteModel: h.viewNoteModel,
  viewStateGet: h.viewStateGet,
  setViewState: h.setViewState,
  renameDoc: h.renameDoc,
  moveDoc: h.moveDoc,
  rewriteLinks: h.rewriteLinks,
  setPropertyAndSync: h.setPropertyAndSync,
  indexStatus: async () => ({
    state: "ready",
    done: 0,
    total: 0,
    docs: 0,
    blocks: 0,
    parse_errors: 0,
  }),
  indexErrors: h.indexErrors,
  // M6-8G：围栏渲染器 / 状态栏插槽的准入快照与渲染调用（mock 需与真实模块同形）。
  pluginAdmission: h.pluginAdmission,
  pluginRender: async () => ({ kind: "text", value: "" }),
  pluginSlotActivate: h.pluginSlotActivate,
  // M6-8H：安全模式状态与入口（mock 需与真实模块同形）。
  pluginSafeModeState: h.pluginSafeModeState,
  pluginSafeModeApply: h.pluginSafeModeApply,
  saveAsset: (args: { doc: string; ext: string; data: string }) =>
    h.executeCommand("doc.saveAsset", args, { hasDoc: true, isDirty: false }),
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
}));

import App from "../App";

const vaultInfo = {
  root: "/vault",
  name: "vault",
  docs: [{ rel_path: "a.md", title: "a", size: 5, mtime_ms: 0 }],
  warnings: [],
};

/**
 * 测试夹具：从 mocked 磁盘文本派生 `view_note_model` 的返回（v0.12.15 / B6b）。
 * 生产实现是内核 `view::view_note_model`；这里只复刻两个用例需要的字段。
 */
function noteModelOf(text: string) {
  const m = /^---\n[\s\S]*?\n---\n/.exec(text);
  const body = m ? text.slice(m[0].length) : text;
  const iris = /```iris\n([\s\S]*?)\n```/.exec(body);
  const explanation = body
    .replace(/```iris\n[\s\S]*?\n```\n?/, "")
    .replace(/^\s*# .*\n/m, "")
    .trim();
  return {
    name: "文献库",
    layout: "table" as const,
    folder: null,
    row_type: null,
    iris: iris ? { query: iris[1], start_line: 0, end_line: 0 } : null,
    explanation,
    sort: [] as Array<[string, boolean]>,
    errors: iris ? [] : ["缺少 iris 查询块"],
    warnings: [],
  };
}

async function defaultExecute(id: string) {
  if (id === "app.about")
    return {
      name: "Iris",
      version: "0.1.0",
      build: "debug",
      platform: "macos-aarch64",
    };
  if (id === "app.openSettings") return { action: "openSettings" };
  if (id === "app.openVault") return vaultInfo;
  if (id === "doc.reload") return docContent;
  if (id === "doc.create")
    return { rel_path: "new.md", hash: "h-new", mtime_ms: 0 };
  if (id === "folder.create") return { rel_path: "新夹" };
  if (id === "doc.save") return { hash: "h-save", mtime_ms: 0 };
  if (id === "doc.saveAsset") return { path: "assets/1700000000000-abcd1234.png" };
  if (id === "editor.toggleSource") return { action: "toggleSource" };
  if (id === "editor.focusMode") return { action: "toggleFocusMode" };
  if (id === "panel.toggleBacklinks") return { action: "toggleBacklinks" };
  if (id === "block.copyLink") return { markdown: "[alpha](#^a1b2c)" };
  if (id === "block.freeze") return { block_id: "abc12" };
  return {};
}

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
    id: "index.rebuild",
    title: "重建索引",
    description: "",
    visibility: "internal",
    milestone: "M0",
    shortcut: null,
  },
  {
    id: "index.verify",
    title: "校验索引",
    description: "",
    visibility: "internal",
    milestone: "v0.4.1",
    shortcut: null,
  },
  {
    id: "doc.rename",
    title: "重命名",
    description: "",
    visibility: "public",
    milestone: "M1b",
    shortcut: null,
  },
  {
    id: "doc.move",
    title: "移动",
    description: "",
    visibility: "public",
    milestone: "M1b",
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
  {
    id: "editor.focusMode",
    title: "专注模式",
    description: "隐藏侧栏/右栏/状态栏，只留正文",
    visibility: "public",
    milestone: "M4",
    shortcut: null,
  },
  {
    id: "link.insert",
    title: "插入链接",
    description: "",
    visibility: "public",
    milestone: "M1a",
    shortcut: null,
  },
  {
    id: "block.copyLink",
    title: "复制块链接",
    description: "",
    visibility: "public",
    milestone: "M1a",
    shortcut: null,
  },
  {
    id: "block.freeze",
    title: "冻结当前块",
    description: "",
    visibility: "internal",
    milestone: "M1a",
    shortcut: null,
  },
  {
    id: "panel.toggleBacklinks",
    title: "切换反链面板",
    description: "",
    visibility: "internal",
    milestone: "M1a",
    shortcut: "Cmd+Shift+B",
  },
  {
    id: "com.example.chart.decorate",
    title: "插件命令",
    description: "",
    visibility: "public",
    origin: "plugin",
    milestone: "M6",
    shortcut: null,
  },
];

afterEach(cleanup);

beforeEach(() => {
  markerLog.hook = false;
  markerLog.entries.length = 0;
  h.open.mockReset();
  h.confirm.mockReset();
  h.listCommands.mockReset();
  h.typesGet.mockClear();
  h.executeCommand.mockReset();
  h.reloadPage.mockReset();
  h.readDoc.mockReset();
  h.docList.mockReset();
  h.docList.mockResolvedValue([]);
  h.searchFullText.mockReset();
  h.searchFullText.mockResolvedValue([]);
  h.viewsList.mockReset();
  h.viewsList.mockResolvedValue([]);
  h.viewQuery.mockReset();
  h.indexErrors.mockReset();
  h.indexErrors.mockResolvedValue([]);
  h.viewStateGet.mockReset();
  h.viewStateGet.mockResolvedValue({ version: 1, views: {} });
  h.setViewState.mockReset();
  h.setViewState.mockResolvedValue({ version: 1, views: {} });
  h.renameDoc.mockReset();
  h.moveDoc.mockReset();
  h.rewriteLinks.mockReset();
  h.rewriteLinks.mockResolvedValue({ rewritten: [], failed: [] });
  h.blockAt.mockReset();
  h.blockGet.mockReset();
  h.blockGet.mockResolvedValue({
    doc: "b.md",
    address: "#1/¶1",
    block_id: null,
    kind: "paragraph",
    start_byte: 0,
    end_byte: 5,
    start_utf16: 5,
    end_utf16: 10,
    text: "来源",
  });
  h.linkCandidates.mockReset();
  h.linkCandidates.mockResolvedValue([]);
  h.blockGetById.mockReset();
  h.blockGetById.mockResolvedValue({
    doc: "lit.md",
    address: "#1/¶2",
    block_id: "l1t1t",
    kind: "paragraph",
    start_byte: 0,
    end_byte: 5,
    start_utf16: 0,
    end_utf16: 5,
    text: "关键段落内容",
  });
  h.outline.mockReset();
  h.outline.mockResolvedValue([]);
  h.missingAssets.mockReset();
  h.missingAssets.mockResolvedValue([]);
  h.invalidLinks.mockReset();
  h.invalidLinks.mockResolvedValue([]);
  h.fileList.mockReset();
  h.fileList.mockResolvedValue({
    entries: [
      { rel_path: "a.md", kind: "md", size: 5 },
      { rel_path: "assets/fig.png", kind: "attachment", size: 3 },
    ],
    warnings: [],
  });
  h.linksForSource.mockReset();
  h.linksForSource.mockResolvedValue([]);
  h.backlinksFor.mockReset();
  h.backlinksFor.mockResolvedValue([]);
  h.close.mockReset();
  h.onCloseRequested.mockClear();
  h.listen.mockClear();
  h.eventHandlers.clear();
  h.saveBeforeClose.mockClear();
  h.instances.length = 0;
  h.setCloseHandler(null);
  localStorage.clear();
  document.documentElement.removeAttribute("data-theme");
  document.documentElement.removeAttribute("style");

  h.open.mockResolvedValue("/vault");
  h.confirm.mockResolvedValue(false);
  h.listCommands.mockResolvedValue(commands);
  h.readDoc.mockResolvedValue(docContent);
  h.executeCommand.mockImplementation(defaultExecute);
  h.cancelCommand.mockReset();
  h.cancelCommand.mockResolvedValue({ accepted: true, reason: "cancelling" });
  h.pluginAdmission.mockReset();
  h.pluginAdmission.mockResolvedValue({
    enabledPluginIds: [],
    admittedPluginIds: [],
    grants: [],
    renderers: [],
    slots: [],
  });
  h.pluginSlotActivate.mockReset();
  h.pluginSlotActivate.mockResolvedValue(null);
  h.pluginSafeModeState.mockReset();
  h.pluginSafeModeState.mockResolvedValue({ active: false, nextLaunch: false });
  h.pluginSafeModeApply.mockReset();
  h.pluginSafeModeApply.mockResolvedValue({
    active: false,
    nextLaunch: false,
    purgedKeys: 0,
    purgeError: null,
  });
});

describe("设置「索引与维护」页签（v0.16.3）", () => {
  function openIndexTab(dialog: HTMLElement) {
    fireEvent.click(within(dialog).getByRole("button", { name: "索引与维护" }));
  }

  it("点全量重建索引 → 确认 → index.rebuild；运行中入口禁用；取消带同一 runId", async () => {
    localStorage.setItem(
      "iris.recentVaults",
      JSON.stringify([{ path: "/vaults/latest", name: "Latest", openedAt: 300 }]),
    );
    let resolveRebuild: (value: unknown) => void = () => {};
    const rebuildPromise = new Promise((resolve) => {
      resolveRebuild = resolve;
    });
    h.executeCommand.mockImplementation(async (id: string) => {
      if (id === "index.rebuild") return rebuildPromise;
      return defaultExecute(id);
    });
    h.confirm.mockResolvedValue(true);

    render(<App />);
    await waitFor(() => expect(document.querySelector("#file-sidebar")).toBeTruthy());
    fireEvent.click(screen.getByRole("button", { name: "设置" }));
    const dialog = await screen.findByTestId("settings-panel");
    openIndexTab(dialog);

    fireEvent.click(within(dialog).getByRole("button", { name: "全量重建索引" }));
    await waitFor(() =>
      expect(
        h.executeCommand.mock.calls.some(([id]) => id === "index.rebuild"),
      ).toBe(true),
    );
    const call = h.executeCommand.mock.calls.find(
      ([id]) => id === "index.rebuild",
    )!;
    expect(call[3]).toBe("run-test");
    expect(h.confirm).toHaveBeenCalledWith(
      expect.stringContaining("全量重建索引？期间保存与检索会变慢"),
      expect.objectContaining({ title: "Iris", okLabel: "继续", cancelLabel: "取消" }),
    );

    const rebuild = within(dialog).getByRole("button", { name: "全量重建索引" });
    const verify = within(dialog).getByRole("button", {
      name: "全量校验索引与文件一致",
    });
    await waitFor(() => expect(rebuild.hasAttribute("disabled")).toBe(true));
    expect(verify.hasAttribute("disabled")).toBe(true);
    // 入口禁用态：指针点击不触发第二次执行（App 级守卫另见下方命令面板用例）。
    fireEvent.click(rebuild);
    expect(
      h.executeCommand.mock.calls.filter(([id]) => id === "index.rebuild"),
    ).toHaveLength(1);

    fireEvent.click(within(dialog).getByRole("button", { name: "取消" }));
    await waitFor(() => expect(h.cancelCommand).toHaveBeenCalledWith("run-test"));

    await act(async () => {
      resolveRebuild({ docs: 5, blocks: 20 });
      await rebuildPromise;
    });
    await waitFor(() =>
      expect(
        within(dialog).queryByRole("button", { name: "取消" }),
      ).toBeNull(),
    );
  });

  async function openPending(taskId: "index.rebuild" | "index.verify") {
    localStorage.setItem(
      "iris.recentVaults",
      JSON.stringify([{ path: "/vaults/latest", name: "Latest", openedAt: 300 }]),
    );
    let resolveTask: (value: unknown) => void = () => {};
    const pending = new Promise((resolve) => {
      resolveTask = resolve;
    });
    h.executeCommand.mockImplementation(async (id: string) =>
      id === taskId ? pending : defaultExecute(id),
    );
    h.confirm.mockResolvedValue(true);
    render(<App />);
    await waitFor(() => expect(document.querySelector("#file-sidebar")).toBeTruthy());
    fireEvent.click(screen.getByRole("button", { name: "设置" }));
    const dialog = await screen.findByTestId("settings-panel");
    openIndexTab(dialog);
    return { dialog, resolveTask, pending };
  }

  it("确认取消：不启动 index.rebuild，也不出现进度与取消", async () => {
    localStorage.setItem(
      "iris.recentVaults",
      JSON.stringify([{ path: "/vaults/latest", name: "Latest", openedAt: 300 }]),
    );
    h.confirm.mockResolvedValue(false);
    render(<App />);
    await waitFor(() => expect(document.querySelector("#file-sidebar")).toBeTruthy());
    fireEvent.click(screen.getByRole("button", { name: "设置" }));
    const dialog = await screen.findByTestId("settings-panel");
    openIndexTab(dialog);
    fireEvent.click(within(dialog).getByRole("button", { name: "全量重建索引" }));
    await waitFor(() => expect(h.confirm).toHaveBeenCalled());
    expect(
      h.executeCommand.mock.calls.some(([id]) => id === "index.rebuild"),
    ).toBe(false);
    expect(within(dialog).queryByRole("button", { name: "取消" })).toBeNull();
    expect(within(dialog).queryByText(/进度|正在准备/)).toBeNull();
  });

  it("全量校验入口经确认后调用 index.verify", async () => {
    localStorage.setItem(
      "iris.recentVaults",
      JSON.stringify([{ path: "/vaults/latest", name: "Latest", openedAt: 300 }]),
    );
    h.confirm.mockResolvedValue(true);
    render(<App />);
    await waitFor(() => expect(document.querySelector("#file-sidebar")).toBeTruthy());
    fireEvent.click(screen.getByRole("button", { name: "设置" }));
    const dialog = await screen.findByTestId("settings-panel");
    openIndexTab(dialog);
    fireEvent.click(
      within(dialog).getByRole("button", { name: "全量校验索引与文件一致" }),
    );
    await waitFor(() =>
      expect(
        h.executeCommand.mock.calls.some(([id]) => id === "index.verify"),
      ).toBe(true),
    );
    expect(h.confirm).toHaveBeenCalledWith(
      expect.stringContaining("全量校验索引与文件一致？期间保存与检索会变慢"),
      expect.objectContaining({ okLabel: "继续", cancelLabel: "取消" }),
    );
  });

  it("取消被拒（accepted:false）：提示无法取消，不卡在「正在取消…」", async () => {
    const { dialog, resolveTask, pending } = await openPending("index.rebuild");
    h.cancelCommand.mockResolvedValue({ accepted: false, reason: "committing" });
    fireEvent.click(within(dialog).getByRole("button", { name: "全量重建索引" }));
    await waitFor(() =>
      expect(
        within(dialog)
          .getByRole("button", { name: "全量重建索引" })
          .hasAttribute("disabled"),
      ).toBe(true),
    );
    fireEvent.click(within(dialog).getByRole("button", { name: "取消" }));
    await waitFor(() => expect(h.cancelCommand).toHaveBeenCalledWith("run-test"));
    const toast = await waitFor(() => {
      const el = document.querySelector<HTMLElement>("[data-toast]");
      expect(el).toBeTruthy();
      return el!;
    });
    expect(toast.textContent).toContain("无法取消：任务已进入提交或已完成");
    const cancel = within(dialog).getByRole("button", { name: "取消" });
    expect(cancel.hasAttribute("disabled")).toBe(false);
    await act(async () => {
      resolveTask({ docs: 5, blocks: 20 });
      await pending;
    });
  });

  it("运行中经命令面板再发起被 startIndexTask 守卫拒绝（不产生第二次执行）", async () => {
    const { resolveTask, pending } = await openPending("index.rebuild");
    const dialog = screen.getByTestId("settings-panel");
    fireEvent.click(within(dialog).getByRole("button", { name: "全量重建索引" }));
    await waitFor(() =>
      expect(
        h.executeCommand.mock.calls.some(([id]) => id === "index.rebuild"),
      ).toBe(true),
    );
    await waitFor(() =>
      expect(
        within(dialog)
          .getByRole("button", { name: "全量重建索引" })
          .hasAttribute("disabled"),
      ).toBe(true),
    );
    fireEvent.keyDown(document, { key: "Escape" });
    await waitFor(() => expect(screen.queryByTestId("settings-panel")).toBeNull());
    const input = await openPalette();
    fireEvent.change(input, { target: { value: "重建" } });
    fireEvent.click(await screen.findByText("重建索引"));
    await waitFor(() => expect(h.confirm).toHaveBeenCalledTimes(2));
    const toast = await waitFor(() => {
      const el = document.querySelector<HTMLElement>("[data-toast]");
      expect(el).toBeTruthy();
      return el!;
    });
    expect(toast.textContent).toContain("已有全量重建索引在进行，请先取消或等待完成");
    expect(
      h.executeCommand.mock.calls.filter(([id]) => id === "index.rebuild"),
    ).toHaveLength(1);
    await act(async () => {
      resolveTask({ docs: 5, blocks: 20 });
      await pending;
    });
  });
});

describe("设置「命令与快捷键」页签（v0.16.5）", () => {
  const saveCommand = {
    id: "doc.save",
    title: "保存",
    description: "保存当前文档",
    visibility: "public",
    origin: "host",
    milestone: "M0",
    shortcut: "Cmd+S",
  };

  function openCommandsTab(dialog: HTMLElement) {
    fireEvent.click(within(dialog).getByRole("button", { name: "命令与快捷键" }));
    return within(dialog).getByTestId("settings-commands-tab");
  }

  it("挂载调用点写入原始清单：设置页列出命令面板隐藏的宿主命令", async () => {
    localStorage.setItem("iris.autoOpenLastVault", "false");
    render(<App />);
    await waitFor(() => expect(h.listCommands).toHaveBeenCalled());
    fireEvent.click(screen.getByRole("button", { name: "设置" }));
    const dialog = await screen.findByTestId("settings-panel");
    const tab = openCommandsTab(dialog);
    await waitFor(() => within(tab).getByText("关于 Iris"));
    within(tab).getByText("app.about");
    // 插件命令不列（与命令面板同口径）
    expect(within(tab).queryByText("插件命令")).toBeNull();
    expect(within(tab).queryByText("com.example.chart.decorate")).toBeNull();
  });

  it("上下文 effect 写入原始清单：选中文档后设置页列出面板隐藏的 doc.save", async () => {
    h.listCommands.mockImplementation(async (context: { hasDoc?: boolean } | null) =>
      context?.hasDoc ? [...commands, saveCommand] : commands,
    );
    await mountWithDoc();
    // 打开文档后，上下文 effect 以 hasDoc=true 重新拉取命令清单。
    await waitFor(() => expect(h.listCommands.mock.calls.length).toBeGreaterThanOrEqual(2));
    fireEvent.click(screen.getByRole("button", { name: "设置" }));
    const dialog = await screen.findByTestId("settings-panel");
    const tab = openCommandsTab(dialog);
    await waitFor(() => within(tab).getByText("保存"));
    within(tab).getByText("doc.save");
    expect(within(tab).queryByText("插件命令")).toBeNull();
  });

  it("命令面板调用点写入原始清单；面板仍过滤隐藏与插件命令", async () => {
    let paletteList = false;
    h.listCommands.mockImplementation(async () =>
      paletteList ? [...commands, saveCommand] : commands,
    );
    await mountWithDoc();
    await waitFor(() => expect(h.listCommands.mock.calls.length).toBeGreaterThanOrEqual(2));
    paletteList = true;
    await openPalette();
    expect(screen.queryByText("保存")).toBeNull();
    expect(screen.queryByText("关于 Iris")).toBeNull();
    expect(screen.queryByText("插件命令")).toBeNull();
    fireEvent.keyDown(document, { key: "Escape" });
    await waitFor(() => expect(screen.queryByLabelText("命令过滤")).toBeNull());

    fireEvent.click(screen.getByRole("button", { name: "设置" }));
    const dialog = await screen.findByTestId("settings-panel");
    const tab = openCommandsTab(dialog);
    within(tab).getByText("保存");
    within(tab).getByText("doc.save");
    within(tab).getByText("关于 Iris");
    within(tab).getByText("app.about");
    within(tab).getByText("app.openVault");
    expect(within(tab).queryByText("插件命令")).toBeNull();
  });
});

async function mountWithDoc() {
  render(<App />);
  await waitFor(() => expect(h.listCommands).toHaveBeenCalled());
  fireEvent.keyDown(window, { key: "o", metaKey: true });
  await screen.findByTitle("a.md");
  fireEvent.click(screen.getByTitle("a.md"));
  await waitFor(() => expect(h.instances).toHaveLength(1));
  await waitFor(() =>
    expect(
      document.querySelector('[data-nav-lock="idle"]'),
    ).toBeTruthy(),
  );
  return h.instances[0];
}

/** 等徽记装饰完成（DocEditor 挂载与 Lezer 解析是异步渲染）。 */
async function waitBadge(): Promise<HTMLElement> {
  return await waitFor(() => {
    const badge = document.querySelector<HTMLElement>(".cm-block-id");
    expect(badge).toBeTruthy();
    return badge!;
  });
}

/** 等文档导航锁释放后再触发 ⌘K；面板打开是异步的，重试按键避免时序抖动。 */
async function openPalette() {
  await waitFor(() => {
    fireEvent.keyDown(window, { key: "k", metaKey: true });
    expect(screen.queryByLabelText("命令过滤")).not.toBeNull();
  });
  return screen.getByLabelText("命令过滤");
}

/** 文件行 ⋯ 菜单：重命名 / 移动 / 导出 / 删除的入口（v0.11.19 起不再经命令面板）。 */
function openRowMenu(relPath: string, item: string) {
  fireEvent.click(document.querySelector<HTMLElement>(`[data-file-action="${relPath}"]`)!);
  fireEvent.click(screen.getByRole("menuitem", { name: item }));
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

    fireEvent.keyDown(window, { key: "o", metaKey: true });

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

    const input = await openPalette();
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

  it("关窗：默认名空白标签被销毁后关窗（v0.12.16 / v0.12.17）", async () => {
    h.executeCommand.mockImplementation(async (id: string) => {
      if (id === "doc.create") return { rel_path: "未命名.md", hash: "h-new", mtime_ms: 0 };
      return defaultExecute(id);
    });
    h.readDoc.mockImplementation(async (path: string) =>
      path === "未命名.md"
        ? { ...docContent, rel_path: path, text: "", hash: "h-blank" }
        : docContent,
    );
    await mountWithDoc();
    const topbar = document.querySelector<HTMLElement>("[data-shell-topbar]")!;
    fireEvent.click(within(topbar).getByRole("button", { name: "新建笔记" }));
    await screen.findByRole("tab", { name: /未命名/ });
    await waitFor(() => expect(h.getCloseHandler()).not.toBeNull());

    const event = { preventDefault: vi.fn() };
    await act(async () => {
      await h.getCloseHandler()!(event);
    });

    expect(event.preventDefault).toHaveBeenCalled();
    await waitFor(() =>
      expect(
        h.executeCommand.mock.calls.some(
          ([id, args]) =>
            id === "doc.delete" &&
            (args as { path?: string } | undefined)?.path === "未命名.md",
        ),
      ).toBe(true),
    );
    await waitFor(() => expect(h.close).toHaveBeenCalledTimes(1));
  });

  it("关窗：销毁读盘挂住也按时关窗（时序上限，v0.12.17）", async () => {
    h.executeCommand.mockImplementation(async (id: string) => {
      if (id === "doc.create") return { rel_path: "未命名.md", hash: "h-new", mtime_ms: 0 };
      return defaultExecute(id);
    });
    h.readDoc.mockImplementation(async (path: string) =>
      path === "未命名.md"
        ? new Promise<typeof docContent>(() => {}) // 永不 resolve：模拟 IPC 挂住
        : docContent,
    );
    await mountWithDoc();
    const topbar = document.querySelector<HTMLElement>("[data-shell-topbar]")!;
    fireEvent.click(within(topbar).getByRole("button", { name: "新建笔记" }));
    await screen.findByRole("tab", { name: /未命名/ });
    await waitFor(() => expect(h.getCloseHandler()).not.toBeNull());

    const event = { preventDefault: vi.fn() };
    await act(async () => {
      await h.getCloseHandler()!(event);
    });

    expect(event.preventDefault).toHaveBeenCalled();
    // 销毁循环被时序上限截断 → 仍然关窗（文件留着，下次启动仍可清理）
    await waitFor(() => expect(h.close).toHaveBeenCalledTimes(1), { timeout: 5000 });
    expect(h.executeCommand.mock.calls.some(([id]) => id === "doc.delete")).toBe(false);
  });

  it("关窗：无默认名标签且不脏 → 默认放行（不拦关窗）", async () => {
    await mountWithDoc();
    await waitFor(() => expect(h.getCloseHandler()).not.toBeNull());

    const event = { preventDefault: vi.fn() };
    await act(async () => {
      await h.getCloseHandler()!(event);
    });

    expect(event.preventDefault).not.toHaveBeenCalled();
    expect(h.saveBeforeClose).not.toHaveBeenCalled();
    expect(h.close).not.toHaveBeenCalled();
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
    screen.getByText("写入冲突");
  });

  it("⌘P 经 doc.openQuickly 命令后再打开统一搜索", async () => {
    await mountWithDoc();
    h.executeCommand.mockClear();
    fireEvent.keyDown(window, { key: "p", metaKey: true });
    await waitFor(() =>
      expect(
        h.executeCommand.mock.calls.some(([id]) => id === "doc.openQuickly"),
      ).toBe(true),
    );
    expect(await screen.findByRole("combobox", { name: "搜索笔记与内容" })).toBeTruthy();
  });

  // v0.11.19（ADR-0038）：侧栏「筛选笔记…」行内输入框改为统一搜索入口的假输入框，行内
  // 筛选不复存在。入口经命令层——面板条目砍掉后，doc.openQuickly 的调用方只剩 ⌘P 与这里。
  it("侧栏搜索入口经 doc.openQuickly 打开统一搜索；树里不再有筛选框", async () => {
    await mountWithDoc();
    h.executeCommand.mockClear();
    expect(screen.queryByRole("searchbox")).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "搜索笔记与内容" }));
    await waitFor(() =>
      expect(
        h.executeCommand.mock.calls.some(([id]) => id === "doc.openQuickly"),
      ).toBe(true),
    );
    expect(await screen.findByRole("combobox", { name: "搜索笔记与内容" })).toBeTruthy();
  });

  it("命令面板不再列出已收敛入口的命令（v0.11.19）", async () => {
    await mountWithDoc();
    await openPalette();
    // 关于 → 设置面板；重命名 / 移动 → 文件行 ⋯ 菜单；切换反链 → 顶栏开关 + ⌘⇧B
    for (const title of ["关于 Iris", "重命名", "移动", "切换反链面板"]) {
      expect(screen.queryByText(title)).toBeNull();
    }
    // 内部组展开后同样没有：砍的是面板可见性，不是把它挪进折叠组
    fireEvent.click(screen.getByText(/内部命令（\d+）/));
    expect(screen.queryByText("切换反链面板")).toBeNull();
    screen.getByText("重新载入");
    // 真正的命令型动作仍在
    screen.getByText("新建文档");
    screen.getByText("打开文件夹…");
  });

  it("编辑区右缘悬浮按钮列承载命令面板与导出；无文档时导出禁用（v0.11.19）", async () => {
    await mountWithDoc();
    const rail = document.querySelector<HTMLElement>("[data-chrome-rail]");
    expect(rail).toBeTruthy();
    const buttons = within(rail!).getAllByRole("button");
    // 角标按平台给（macOS ⌘ / Windows Ctrl），只断言键位
    expect(buttons[0].getAttribute("aria-label")).toMatch(/^命令面板（.+K）$/);
    expect(buttons[1].getAttribute("aria-label")).toBe("导出当前文档");
    expect(buttons[1].hasAttribute("disabled")).toBe(false);

    fireEvent.click(rail!.querySelector("[data-chrome-palette]")!);
    expect(await screen.findByLabelText("命令过滤")).toBeTruthy();
    // v0.12.20（debt A76 ②）：不再用 5s 墙钟死线；用 waitFor 默认窗口吸收 React 的
    // 异步 flush。v0.13.4（debt C45）：孤儿 compositionend 不武装宽限窗口，迟到的孤儿 end
    // 已挡住；但**成对**的迟到组合（编辑器异步补发的 start+end）仍按设计开 100ms 宽限窗口，
    // Esc 落进去会被守卫吞掉——表现为全量跑偶发红（v0.13.4 gates --tier behavior 实测一次）。
    // 本断言的前提是「此刻没有组合在途」，所以派发前显式归零（时钟一并恢复缺省）；
    // 「Esc 必须能关面板」这一断言不变，IME 守卫本身由 Modal / CommandPalette 的
    // isComposing 用例与 src/shell/__tests__/ime.test.ts 覆盖。
    resetImeStateForTests();
    fireEvent.keyDown(document, { key: "Escape" });
    await waitFor(() => {
      expect(screen.queryByLabelText("命令过滤")).toBeNull();
    });

    fireEvent.click(rail!.querySelector("[data-chrome-export]")!);
    await waitFor(() => {
      expect(document.getElementById("export-dialog-title")).toBeTruthy();
    });
  });

  it("无库时由扉页取代工作台，不渲染右缘工具列", async () => {
    render(<App />);
    await waitFor(() => expect(h.listCommands).toHaveBeenCalled());
    expect(document.querySelector("[data-launcher]")).toBeTruthy();
    expect(document.querySelector("[data-chrome-rail]")).toBeNull();
    expect(document.querySelector("[data-chrome-export]")).toBeNull();
  });

  it("命令面板列出插入链接/复制块链接；冻结点在「内部」组（v0.10.2 分组）", async () => {
    await mountWithDoc();
    await openPalette();
    screen.getByText("插入链接");
    screen.getByText("复制块链接");
    // 内部命令默认折叠：先展开（有搜索词时也会自动展开）
    fireEvent.click(screen.getByText(/内部命令（\d+）/));
    screen.getByText("冻结当前块");
  });

  it("点击块徽记复制标准块链接", async () => {
    h.readDoc.mockResolvedValue({ ...docContent, text: "alpha ^a1b2c" });
    const writeText = vi.fn().mockResolvedValue(undefined);
    Object.defineProperty(navigator, "clipboard", {
      configurable: true,
      value: { writeText },
    });
    await mountWithDoc();
    const badge = await waitBadge();
    fireEvent.mouseDown(badge);
    await waitFor(() => expect(writeText).toHaveBeenCalledWith("[alpha](#^a1b2c)"));
    expect(
      h.executeCommand.mock.calls.some(
        ([id, params]) =>
          id === "block.copyLink" &&
          (params as { blockId?: string }).blockId === "a1b2c",
      ),
    ).toBe(true);
  });

  it("冻结当前块：先保存、查光标块并调用 block.freeze", async () => {
    h.blockAt.mockResolvedValue({
      doc: "a.md",
      address: "#1/¶2",
      block_id: null,
      kind: "paragraph",
      start_byte: 0,
      end_byte: 1,
      start_utf16: 0,
      end_utf16: 1,
      text: "hello",
    });
    h.readDoc.mockResolvedValue({
      ...docContent,
      text: "hello ^abc12",
      hash: "h-freeze",
    });
    const coordinator = await mountWithDoc();
    await openPalette();
    fireEvent.click(screen.getByText(/内部命令（\d+）/));
    fireEvent.click(screen.getByText("冻结当前块"));
    await waitFor(() =>
      expect(
        h.executeCommand.mock.calls.some(
          ([id, params]) =>
            id === "block.freeze" &&
            (params as { address?: string }).address === "#1/¶2",
        ),
      ).toBe(true),
    );
    expect(coordinator.isDirty()).toBe(false);
    await waitFor(() => expect(h.readDoc).toHaveBeenCalledTimes(2)); // 打开 + 冻结后重载
  });

  it("invalid_links 驱动正文非法链接占位", async () => {
    h.readDoc.mockResolvedValue({
      ...docContent,
      text: "见 [逃逸](../out.md) 后。",
    });
    h.invalidLinks.mockResolvedValue([
      { raw: "[逃逸](../out.md)", path: "../out.md" },
    ]);
    await mountWithDoc();
    await waitFor(() => {
      expect(document.querySelector(".cm-invalid-link")?.textContent).toBe(
        "〔非法链接 · ../out.md〕",
      );
    });
    expect(document.querySelector(".cm-content")?.textContent).not.toContain(
      "逃逸",
    );
  });

  it("links_for_source 的悬空状态驱动正文目标已删除标记", async () => {
    h.readDoc.mockResolvedValue({
      ...docContent,
      text: "见 [历史快照](missing.md)。",
    });
    h.linksForSource.mockResolvedValue([
      {
        source_doc: "a.md",
        source_block: "#0/¶1",
        source_text: "见 [历史快照](missing.md)。",
        target_doc: "missing.md",
        target_block: null,
        kind: "doc",
        raw: "[历史快照](missing.md)",
        snapshot: "历史快照",
        status: "dangling",
      },
    ]);
    await mountWithDoc();
    await waitFor(() => {
      expect(document.querySelector(".cm-link-dangling-note")?.textContent).toBe(
        "目标已删除",
      );
    });
    expect(document.querySelector(".cm-content")?.textContent).toContain(
      "历史快照",
    );
    const dom = document.querySelector(".cm-editor") as HTMLElement | null;
    const view = dom ? EditorView.findFromDOM(dom) : null;
    const info = view
      ?.state.facet(linkViews)
      .get("[历史快照](missing.md)");
    expect(info?.sourceDoc).toBe("a.md");
    expect(info?.sourceBlock).toBe("#0/¶1");
    expect(info?.sourceTitle).toBe("a");
  });

  it("瞬态 [[ 不丢前置文本：可落盘缓冲保留并标脏", async () => {
    const coordinator = await mountWithDoc();
    const dom = document.querySelector(".cm-editor") as HTMLElement | null;
    const view = dom ? EditorView.findFromDOM(dom) : null;
    expect(view).toBeTruthy();
    view!.dispatch({
      changes: { from: 0, insert: "参考 [[术语" },
      selection: { anchor: 7 },
    });

    await waitFor(() =>
      expect(coordinator.getLatestText()).toBe("参考 术语hello"),
    );
    expect(coordinator.getLatestText()).not.toContain("[[");
    expect(coordinator.isDirty()).toBe(true);
  });

  it("瞬态 [[ 下切换文档仍会冲刷前置正文", async () => {
    const coordinator = await mountWithDoc();
    const dom = document.querySelector(".cm-editor") as HTMLElement | null;
    const view = dom ? EditorView.findFromDOM(dom) : null;
    view!.dispatch({
      changes: { from: 0, insert: "参考 [[术语" },
      selection: { anchor: 7 },
    });
    await waitFor(() =>
      expect(coordinator.getLatestText()).toBe("参考 术语hello"),
    );
    const save = vi.spyOn(coordinator, "requestSave");

    fireEvent.keyDown(window, { key: "o", metaKey: true });
    await waitFor(() => expect(save).toHaveBeenCalled());
    expect(coordinator.getLatestText()).toBe("参考 术语hello");
  });

  it("插入链接命令写 [[ 并打开补全，瞬态输入不进入保存缓冲", async () => {
    const coordinator = await mountWithDoc();
    await openPalette();
    fireEvent.click(screen.getByText("插入链接"));
    await waitFor(() =>
      expect(document.querySelector(".cm-content")?.textContent).toContain("[["),
    );
    expect(coordinator.getLatestText().includes("[[")).toBe(false);
    expect(coordinator.isDirty()).toBe(false);
  });

  it("源码模式命令只切换装饰，不触发保存", async () => {
    h.readDoc.mockResolvedValue({ ...docContent, text: "alpha ^a1b2c" });
    const coordinator = await mountWithDoc();
    const save = vi.spyOn(coordinator, "requestSave");
    await waitBadge();

    const input = await openPalette();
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
    expect(coordinator.getLatestText()).toBe("disk");
    expect(document.querySelector(".cm-content")?.textContent).toContain("disk");
    expect(
      h.executeCommand.mock.calls.some(([id]) => id === "doc.save"),
    ).toBe(false);
  });

  it("外部修改脏文档：进入冲突三选一，不自动覆盖", async () => {
    const coordinator = await mountWithDoc();
    coordinator.dirty = true;
    h.readDoc.mockResolvedValue({ ...docContent, text: "disk", hash: "h-disk" });

    await act(async () => {
      await h.emit("doc.changed", { relPath: "a.md", change: "modified" });
    });

    expect(await screen.findByText("写入冲突")).toBeTruthy();
    expect(coordinator.getLatestText()).not.toBe("disk");
    expect(
      h.executeCommand.mock.calls.some(([id]) => id === "doc.save"),
    ).toBe(false);
  });

  it("保存中收到外部修改：进入冲突而不是自动重载", async () => {
    const coordinator = await mountWithDoc();
    coordinator.dirty = true;
    coordinator.status = { kind: "saving", baselineHash: "h0" };
    h.readDoc.mockResolvedValue({ ...docContent, text: "disk", hash: "h-disk" });

    await act(async () => {
      await h.emit("doc.changed", { relPath: "a.md", change: "modified" });
    });

    expect(await screen.findByText("写入冲突")).toBeTruthy();
    expect(coordinator.getLatestText()).not.toBe("disk");
  });


  it("并发外部修改只让最新一次读取落地", async () => {
    const coordinator = await mountWithDoc();
    coordinator.dirty = false;
    h.readDoc.mockClear();
    let resolveOld: (v: typeof docContent) => void = () => undefined;
    let resolveNew: (v: typeof docContent) => void = () => undefined;
    let calls = 0;
    h.readDoc.mockImplementation(() => {
      calls += 1;
      return new Promise((resolve) => {
        if (calls === 1) resolveOld = resolve;
        else resolveNew = resolve;
      });
    });

    await act(async () => {
      await h.emit("doc.changed", { relPath: "a.md", change: "modified" });
      await h.emit("doc.changed", { relPath: "a.md", change: "modified" });
    });
    await waitFor(() => expect(h.readDoc).toHaveBeenCalledTimes(2));

    await act(async () => resolveNew({ ...docContent, text: "latest", hash: "h2" }));
    await waitFor(() =>
      expect(document.querySelector(".cm-content")?.textContent).toContain("latest"),
    );

    await act(async () => resolveOld({ ...docContent, text: "stale", hash: "h1" }));
    expect(document.querySelector(".cm-content")?.textContent).toContain("latest");
    expect(coordinator.getLatestText()).toBe("latest");
  });

  it("外部新建或文档集合变化：树刷新", async () => {
    await mountWithDoc();
    h.docList.mockResolvedValue([
      ...vaultInfo.docs,
      { rel_path: "b.md", title: "b", size: 1, mtime_ms: 0 },
    ]);
    h.fileList.mockResolvedValue({
      entries: [
        { rel_path: "a.md", kind: "md", size: 5 },
        { rel_path: "b.md", kind: "md", size: 1 },
        { rel_path: "assets/fig.png", kind: "attachment", size: 3 },
      ],
      warnings: [],
    });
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

  it("⌘⇧B 打开反链面板：分组、当前块朱砂线与悬空", async () => {
    h.backlinksFor.mockResolvedValue([
      {
        source_doc: "a.md",
        source_block: "#1/¶2",
        source_text: "原文块： [历史快照](a.md#^a1b2c) 被引用。",
        target_doc: "a.md",
        target_block: "a1b2c",
        kind: "block",
        raw: "[历史快照](a.md#^a1b2c)",
        snapshot: "历史快照",
        status: "ok",
      },
      {
        source_doc: "b.md",
        source_block: "#1/¶1",
        source_text: "见 [丢失快照](a.md#^zzzzz)。",
        target_doc: "a.md",
        target_block: "zzzzz",
        kind: "block",
        raw: "[丢失快照](a.md#^zzzzz)",
        snapshot: "丢失快照",
        status: "dangling",
      },
    ]);
    h.blockAt.mockResolvedValue({
      doc: "a.md",
      address: "#1/¶2",
      block_id: "a1b2c",
      kind: "paragraph",
      start_byte: 0,
      end_byte: 5,
      start_utf16: 5,
      end_utf16: 10,
      text: "alpha ^a1b2c",
    });
    await mountWithDoc();
    await new Promise((resolve) => setTimeout(resolve, 20));
    fireEvent.keyDown(window, { key: "b", metaKey: true, shiftKey: true });

    await waitFor(() =>
      screen.getByText(/反向链接 · 2/),
    );
    expect(
      h.executeCommand.mock.calls.some(([id]) => id === "panel.toggleBacklinks"),
    ).toBe(true);
    screen.getByText("历史快照", { exact: false });
    const current = await waitFor(() => {
      const item = document.querySelector<HTMLElement>(
        'button[data-current="true"]',
      );
      expect(item).toBeTruthy();
      return item!;
    });
    expect(current.textContent).toContain("历史快照");
    expect(document.querySelector('button[data-dangling="true"]')?.textContent).toContain(
      "目标已删除",
    );
    screen.getByText(/悬空 1/);
  });

  it("links.changed 在 1 秒内刷新反链面板且不打断编辑", async () => {
    const first = {
      source_doc: "a.md",
      source_block: "#1/¶2",
      source_text: "[快照一](a.md)",
      target_doc: "a.md",
      target_block: null,
      kind: "doc" as const,
      raw: "[快照一](a.md)",
      snapshot: "快照一",
      status: "ok" as const,
    };
    const second = {
      ...first,
      source_doc: "b.md",
      source_text: "[快照二](a.md)",
      raw: "[快照二](a.md)",
      snapshot: "快照二",
    };
    h.backlinksFor.mockResolvedValue([first]);
    await mountWithDoc();
    fireEvent.click(screen.getByRole("button", { name: "展开面板" }));
    await waitFor(() => screen.getByText(/反向链接 · 1/));

    h.backlinksFor.mockResolvedValue([first, second]);
    await act(async () => {
      await h.emit("links.changed", { relPath: "a.md" });
    });
    await waitFor(
      () => screen.getByText(/反向链接 · 2/),
      { timeout: 1000 },
    );
    expect(document.querySelector(".cm-content")).toBeTruthy();
    expect(
      h.executeCommand.mock.calls.some(([id]) => id === "doc.save"),
    ).toBe(false);
  });

  it("点击反链打开来源文档并定位来源块", async () => {
    const item = {
      source_doc: "b.md",
      source_block: "#1/¶2",
      source_text: "原文块： [历史快照](a.md) 被引用。",
      target_doc: "a.md",
      target_block: null,
      kind: "doc" as const,
      raw: "[历史快照](a.md)",
      snapshot: "历史快照",
      status: "ok" as const,
    };
    h.backlinksFor.mockResolvedValue([item]);
    h.blockGet.mockResolvedValue({
      doc: "b.md",
      address: "#1/¶2",
      block_id: null,
      kind: "paragraph",
      start_byte: 6,
      end_byte: 12,
      start_utf16: 7,
      end_utf16: 13,
      text: "来源块",
    });
    h.readDoc.mockImplementation(async (path: string) =>
      path === "b.md"
        ? { ...docContent, rel_path: "b.md", text: "# B\n\n来源块", hash: "hb" }
        : docContent,
    );
    await mountWithDoc();
    fireEvent.click(screen.getByRole("button", { name: "展开面板" }));
    const button = await screen.findByRole("button", {
      name: /跳转到 b.md/,
    });
    fireEvent.click(button);

    await waitFor(() => expect(h.blockGet).toHaveBeenCalledWith("b.md", "#1/¶2"));
    await waitFor(() => expect(h.readDoc).toHaveBeenCalledWith("b.md"));
    await waitFor(() =>
      expect(document.querySelector(".cm-content")?.textContent).toContain("来源块"),
    );
  });

  it("点击同文档反链原地定位，不重新读文档", async () => {
    const item = {
      source_doc: "a.md",
      source_block: "#1/¶2",
      source_text: "原文块： [历史快照](a.md#^a1b2c) 被引用。",
      target_doc: "a.md",
      target_block: "a1b2c",
      kind: "block" as const,
      raw: "[历史快照](a.md#^a1b2c)",
      snapshot: "历史快照",
      status: "ok" as const,
    };
    h.backlinksFor.mockResolvedValue([item]);
    h.blockGet.mockResolvedValue({
      doc: "a.md",
      address: "#1/¶2",
      block_id: "a1b2c",
      kind: "paragraph",
      start_byte: 0,
      end_byte: 5,
      start_utf16: 3,
      end_utf16: 8,
      text: "hello",
    });
    await mountWithDoc();
    fireEvent.click(screen.getByRole("button", { name: "展开面板" }));
    const button = await screen.findByRole("button", {
      name: /跳转到 a/,
    });
    fireEvent.click(button);

    await waitFor(() => expect(h.blockGet).toHaveBeenCalledWith("a.md", "#1/¶2"));
    expect(h.readDoc).toHaveBeenCalledTimes(1);
    expect(document.querySelector(".cm-content")).toBeTruthy();
  });

  it("索引不可用时反链面板显示原因，不阻塞编辑", async () => {
    h.backlinksFor.mockRejectedValue({
      code: "INDEX_UNAVAILABLE",
      message: "索引不可用",
    });
    await mountWithDoc();
    fireEvent.click(screen.getByRole("button", { name: "展开面板" }));
    expect((await screen.findByRole("alert")).textContent).toContain("索引不可用");
    expect(document.querySelector(".cm-content")).toBeTruthy();
  });

  it("大纲 tab 显示标题树，点击定位到标题偏移", async () => {
    h.readDoc.mockResolvedValue({
      ...docContent,
      text: "# 一\n\n正文段落\n\n## 二\n\n更多正文\n",
    });
    h.outline.mockResolvedValue([
      {
        level: 1,
        text: "一",
        block_id: null,
        address: "#1/¶1",
        start_utf16: 0,
      },
      {
        level: 2,
        text: "二",
        block_id: "e2e2e",
        address: "#2/¶1",
        start_utf16: 14,
      },
    ]);
    await mountWithDoc();
    fireEvent.click(screen.getByRole("button", { name: "展开面板" }));
    fireEvent.click(await screen.findByRole("tab", { name: "大纲" }));
    await waitFor(() => expect(h.outline).toHaveBeenCalledWith("a.md"));
    // v0.7.0 S2 起排版契约不再给标题文本加 span（cm-ink-h1-text 等死类已删）；
    // 这里仍按大纲项的 aria-label 定位——语义更准，且不依赖编辑器内部 DOM 结构。
    expect(await screen.findByRole("button", { name: "跳转到 一" })).toBeTruthy();
    screen.getByRole("button", { name: "跳转到 二" });

    fireEvent.click(screen.getByRole("button", { name: "跳转到 二" }));
    await waitFor(() => {
      const dom = document.querySelector<HTMLElement>(".cm-editor");
      const view = dom ? EditorView.findFromDOM(dom) : null;
      expect(view?.state.selection.main.head).toBe(14);
    });
  });

  it("大纲空态：无标题文档显示空白提示", async () => {
    h.outline.mockResolvedValue([]);
    await mountWithDoc();
    fireEvent.click(screen.getByRole("button", { name: "展开面板" }));
    fireEvent.click(await screen.findByRole("tab", { name: "大纲" }));
    expect(await screen.findByText("这篇文档还没有标题。")).toBeTruthy();
  });

  it("独占段落嵌入解析目标内容并渲染只读卡片", async () => {
    const raw = "[关键段落](lit.md#^l1t1t)";
    h.readDoc.mockResolvedValue({
      ...docContent,
      text: `${raw}\n\n正文\n`,
    });
    h.linksForSource.mockResolvedValue([
      {
        source_doc: "a.md",
        source_block: "#1/¶1",
        source_text: raw,
        target_doc: "lit.md",
        target_block: "l1t1t",
        kind: "embed",
        raw,
        snapshot: "关键段落",
        status: "ok",
      },
    ]);
    await mountWithDoc();
    const card = await waitFor(() => {
      const el = document.querySelector<HTMLElement>(".cm-embed");
      expect(el).toBeTruthy();
      return el!;
    });
    expect(card.textContent).toContain("关键段落内容");
    expect(card.textContent).toContain("lit"); // 标题退回目标文件名
    expect(card.textContent).toContain("^l1t1t"); // 头部标注目标块
    expect(document.querySelector(".cm-content")?.textContent).not.toContain("lit.md");
  });

  it("同一链接行内与独占双出现：独占处渲染嵌入卡片，行内保留引框", async () => {
    const raw = "[关键段落](lit.md#^l1t1t)";
    h.readDoc.mockResolvedValue({
      ...docContent,
      text: `前 ${raw} 后\n\n${raw}\n`,
    });
    h.linksForSource.mockResolvedValue([
      {
        source_doc: "a.md",
        source_block: "#1/¶1",
        source_text: `前 ${raw} 后`,
        target_doc: "lit.md",
        target_block: "l1t1t",
        kind: "block",
        raw,
        snapshot: "关键段落",
        status: "ok",
      },
      {
        source_doc: "a.md",
        source_block: "#1/¶2",
        source_text: raw,
        target_doc: "lit.md",
        target_block: "l1t1t",
        kind: "embed",
        raw,
        snapshot: "关键段落",
        status: "ok",
      },
    ]);
    await mountWithDoc();
    await waitFor(() => {
      expect(document.querySelector(".cm-embed")).toBeTruthy();
    });
    // 行内的同 raw 不渲染卡片，但显示引用框
    expect(document.querySelectorAll(".cm-embed")).toHaveLength(1);
    const brackets = document.querySelectorAll(".cm-link-ref-bracket");
    expect(brackets.length).toBe(2);
    expect(brackets[0].textContent).toBe("［引：");
  });

  it("打开第二篇文档新增标签，可切换并关闭", async () => {
    h.fileList.mockResolvedValue({
      entries: [
        { rel_path: "a.md", kind: "md", size: 5 },
        { rel_path: "b.md", kind: "md", size: 5 },
      ],
      warnings: [],
    });
    h.readDoc.mockImplementation(async (path: string) =>
      path === "b.md"
        ? { rel_path: "b.md", text: "beta", hash: "hb", mtime_ms: 0, original_line_ending: "lf" }
        : docContent,
    );
    await mountWithDoc();
    fireEvent.click(screen.getByTitle("b.md"));
    await waitFor(() =>
      expect(screen.getByRole("tab", { name: /b\.md/ }).getAttribute("aria-selected")).toBe("true"),
    );
    expect(screen.getAllByRole("tab")).toHaveLength(2);

    fireEvent.click(screen.getByRole("tab", { name: /a\.md/ }));
    await waitFor(() =>
      expect(screen.getByRole("tab", { name: /a\.md/ }).getAttribute("aria-selected")).toBe("true"),
    );
    fireEvent.click(screen.getByRole("button", { name: "关闭 b.md" }));
    await waitFor(() => expect(screen.queryByRole("tab", { name: /b\.md/ })).toBeNull());
    expect(screen.getByRole("tab", { name: /a\.md/ }).getAttribute("aria-selected")).toBe("true");
  });


  it("切换脏文档前先保存，保存成功才切换", async () => {
    h.fileList.mockResolvedValue({
      entries: [
        { rel_path: "a.md", kind: "md", size: 5 },
        { rel_path: "b.md", kind: "md", size: 5 },
      ],
      warnings: [],
    });
    h.readDoc.mockImplementation(async (path: string) =>
      path === "b.md"
        ? { rel_path: "b.md", text: "beta", hash: "hb", mtime_ms: 0, original_line_ending: "lf" }
        : docContent,
    );
    const coordinator = await mountWithDoc();
    coordinator.dirty = true;
    const save = vi.spyOn(coordinator, "requestSave");
    fireEvent.click(screen.getByTitle("b.md"));
    await waitFor(() => expect(save).toHaveBeenCalledTimes(1));
    await waitFor(() =>
      expect(screen.getByRole("tab", { name: /b\.md/ }).getAttribute("aria-selected")).toBe("true"),
    );
    await waitFor(() =>
      expect(document.querySelector(".cm-content")?.textContent).toContain("beta"),
    );
  });

  it("切换脏文档保存失败时阻止切换", async () => {
    h.fileList.mockResolvedValue({
      entries: [
        { rel_path: "a.md", kind: "md", size: 5 },
        { rel_path: "b.md", kind: "md", size: 5 },
      ],
      warnings: [],
    });
    const coordinator = await mountWithDoc();
    coordinator.dirty = true;
    coordinator.requestSave = vi.fn(async () => {});
    fireEvent.click(screen.getByTitle("b.md"));
    await waitFor(() =>
      screen.getByText("有未保存的更改，请先处理冲突或重试保存"),
    );
    expect(screen.getByRole("tab", { name: /a\.md/ }).getAttribute("aria-selected")).toBe("true");
    expect(screen.queryByRole("tab", { name: /b\.md/ })).toBeNull();
  });

  it("库头「更多」菜单新建文件夹调用 folder.create 并刷新清单", async () => {
    await mountWithDoc();
    fireEvent.click(screen.getByRole("button", { name: "排序与更多" }));
    fireEvent.click(screen.getByRole("menuitem", { name: "新建文件夹…" }));
    fireEvent.change(screen.getByRole("textbox", { name: "文件夹名称" }), {
      target: { value: "新夹" },
    });
    fireEvent.click(screen.getByRole("button", { name: "创建" }));
    await waitFor(() =>
      expect(
        h.executeCommand.mock.calls.some(
          ([id, params]) =>
            id === "folder.create" &&
            params?.folder === "" &&
            params?.name === "新夹",
        ),
      ).toBe(true),
    );
  });

  it("底部设置齿轮打开设置面板，主题/字号/栏宽即时生效并持久化", async () => {
    await mountWithDoc();
    fireEvent.click(screen.getByRole("button", { name: "设置" }));
    const dialog = await screen.findByTestId("settings-panel");
    await waitFor(() =>
      expect(h.executeCommand).toHaveBeenCalledWith(
        "app.openSettings",
        null,
        expect.anything(),
      ),
    );

    fireEvent.click(within(dialog).getByRole("button", { name: "深色" }));
    await waitFor(() =>
      expect(document.documentElement.dataset.theme).toBe("dark"),
    );
    expect(
      JSON.parse(localStorage.getItem("iris.appearance") ?? "{}"),
    ).toMatchObject({ theme: "dark", fontSize: 17, contentWidth: 68 });

    fireEvent.change(within(dialog).getByRole("slider", { name: "正文字号" }), {
      target: { value: "18" },
    });
    await waitFor(() =>
      expect(
        document.documentElement.style.getPropertyValue("--fs-prose"),
      ).toBe("18px"),
    );

    fireEvent.change(within(dialog).getByRole("slider", { name: "正文栏宽" }), {
      target: { value: "70" },
    });
    await waitFor(() =>
      expect(
        document.documentElement.style.getPropertyValue("--content-width"),
      ).toBe("70ch"),
    );

    // 同 debt C45（v0.13.4）：孤儿 compositionend 不武装宽限窗口；成对迟到组合仍会开
    // 宽限窗口，断言前提是「无组合在途」，故派发前显式归零（理由见上方命令面板用例）。
    resetImeStateForTests();
    fireEvent.keyDown(document, { key: "Escape" });
    await waitFor(() =>
      expect(screen.queryByTestId("settings-panel")).toBeNull(),
    );

    // 设置只落应用偏好：不触发任何 vault 写入 IPC。
    const commandIds = h.executeCommand.mock.calls.map(([id]) => id);
    expect(commandIds).not.toContain("doc.save");
    expect(commandIds).not.toContain("property.set");
    expect(h.setPropertyAndSync).not.toHaveBeenCalled();
  });

  it("无 vault 也能打开设置面板（应用级命令）", async () => {
    render(<App />);
    await waitFor(() => expect(h.listCommands).toHaveBeenCalled());
    fireEvent.click(screen.getByRole("button", { name: "设置" }));
    expect(await screen.findByTestId("settings-panel")).toBeTruthy();
    expect(screen.queryByText("先打开一个文件夹")).toBeNull();
  });

  it("设置「关于与诊断」显示版本、构建、平台与四类诊断信息", async () => {
    await mountWithDoc();
    h.executeCommand.mockImplementation(async (id: string) => {
      if (id === "app.pluginList") {
        return [
          {
            pluginId: "com.example.chart",
            enabled: true,
            admitted: true,
            declared: [],
            granted: [],
            effective: [],
            refusal: null,
          },
        ];
      }
      return defaultExecute(id);
    });
    h.pluginSafeModeState.mockResolvedValue({ active: true, nextLaunch: false });
    fireEvent.click(screen.getByRole("button", { name: "设置" }));
    const dialog = await screen.findByTestId("settings-panel");
    fireEvent.click(within(dialog).getByRole("button", { name: "关于与诊断" }));
    await waitFor(() =>
      expect(within(dialog).getByTestId("about-version").textContent).toBe(
        "0.1.0",
      ),
    );
    expect(within(dialog).getByTestId("about-build").textContent).toContain(
      "debug",
    );
    expect(within(dialog).getByTestId("about-build").textContent).toContain(
      "macos-aarch64",
    );
    expect(within(dialog).getByTestId("about-vault").textContent).toBe(
      "vault · 1 篇文档",
    );
    await waitFor(() =>
      expect(within(dialog).getByTestId("about-plugins").textContent).toBe(
        "已发现 1 个 · 已准入 1 个",
      ),
    );
    await waitFor(() =>
      expect(within(dialog).getByTestId("about-safe-mode").textContent).toBe(
        "生效中 · 下次启动正常",
      ),
    );
    const prefText = within(dialog).getByTestId("about-ui-prefs").textContent;
    expect(prefText).toMatch(/^\d+ 项$/);
    expect(Number.parseInt(prefText ?? "0", 10)).toBeGreaterThan(0);
  });

  it("关于与诊断：确认后清空 iris.* 并重载，不碰其他 localStorage 键", async () => {
    localStorage.setItem("iris.sidebarWidth", "300");
    localStorage.setItem("other.key", "keep");
    h.confirm.mockResolvedValue(true);
    render(<App />);
    await waitFor(() => expect(h.listCommands).toHaveBeenCalled());
    fireEvent.click(screen.getByRole("button", { name: "设置" }));
    const dialog = await screen.findByTestId("settings-panel");
    fireEvent.click(within(dialog).getByRole("button", { name: "关于与诊断" }));
    fireEvent.click(
      within(dialog).getByRole("button", { name: "清除界面偏好并重载" }),
    );
    await waitFor(() => expect(h.reloadPage).toHaveBeenCalledTimes(1));
    expect(h.confirm).toHaveBeenCalledWith(
      expect.stringContaining(
        "外观、最近库、启动开关、布局宽度、文件树与视图分区偏好",
      ),
      expect.objectContaining({ title: "Iris", okLabel: "清除并重载" }),
    );
    expect(h.confirm.mock.calls[0][0]).toContain("不修改库与文档");
    expect(h.confirm.mock.calls[0][0]).toContain("请先保存当前文档");
    const irisKeys = Array.from(
      { length: localStorage.length },
      (_, i) => localStorage.key(i),
    ).filter((key) => key?.startsWith("iris."));
    expect(irisKeys).toEqual([]);
    expect(localStorage.getItem("other.key")).toBe("keep");
  });

  it("关于与诊断：清除确认取消则不清空、不重载", async () => {
    localStorage.setItem("iris.sidebarWidth", "300");
    h.confirm.mockResolvedValue(false);
    render(<App />);
    await waitFor(() => expect(h.listCommands).toHaveBeenCalled());
    fireEvent.click(screen.getByRole("button", { name: "设置" }));
    const dialog = await screen.findByTestId("settings-panel");
    fireEvent.click(within(dialog).getByRole("button", { name: "关于与诊断" }));
    fireEvent.click(
      within(dialog).getByRole("button", { name: "清除界面偏好并重载" }),
    );
    await waitFor(() => expect(h.confirm).toHaveBeenCalled());
    expect(localStorage.getItem("iris.sidebarWidth")).toBe("300");
    expect(h.reloadPage).not.toHaveBeenCalled();
  });

  it("关于与诊断：当前文档保存失败时不清空偏好、不重载", async () => {
    const coordinator = await mountWithDoc();
    coordinator.dirty = true;
    coordinator.requestSave = vi.fn(async () => {});
    localStorage.setItem("iris.sidebarWidth", "300");
    h.confirm.mockResolvedValue(true);
    fireEvent.click(screen.getByRole("button", { name: "设置" }));
    const dialog = await screen.findByTestId("settings-panel");
    fireEvent.click(within(dialog).getByRole("button", { name: "关于与诊断" }));
    fireEvent.click(
      within(dialog).getByRole("button", { name: "清除界面偏好并重载" }),
    );
    await waitFor(() => expect(coordinator.requestSave).toHaveBeenCalled());
    expect(h.confirm).toHaveBeenCalled();
    expect(h.reloadPage).not.toHaveBeenCalled();
    expect(localStorage.getItem("iris.sidebarWidth")).toBe("300");
  });

  it("设置「插件」：重新读取插件列表再次拉取 app.pluginList", async () => {
    await mountWithDoc();
    fireEvent.click(screen.getByRole("button", { name: "设置" }));
    const dialog = await screen.findByTestId("settings-panel");
    fireEvent.click(within(dialog).getByRole("button", { name: "插件" }));
    const refresh = await within(dialog).findByRole("button", {
      name: "重新读取插件列表",
    });
    const before = h.executeCommand.mock.calls.filter(
      ([id]) => id === "app.pluginList",
    ).length;
    fireEvent.click(refresh);
    await waitFor(() =>
      expect(
        h.executeCommand.mock.calls.filter(([id]) => id === "app.pluginList")
          .length,
      ).toBe(before + 1),
    );
  });

  it("设置「文件与库」：打开时拉一次 types_get，关闭后不再拉，重开再拉", async () => {
    await mountWithDoc();
    h.typesGet.mockClear();
    fireEvent.click(screen.getByRole("button", { name: "设置" }));
    const dialog = await screen.findByTestId("settings-panel");
    await waitFor(() => expect(h.typesGet).toHaveBeenCalledTimes(1));
    fireEvent.click(within(dialog).getByRole("button", { name: "文件与库" }));
    await waitFor(() =>
      expect(within(dialog).getByTestId("types-dialect").textContent).toBe("1"),
    );
    within(dialog).getByText("source");
    within(dialog).getByText("标题");
    resetImeStateForTests();
    fireEvent.keyDown(document, { key: "Escape" });
    await waitFor(() => expect(screen.queryByTestId("settings-panel")).toBeNull());
    expect(h.typesGet).toHaveBeenCalledTimes(1);

    fireEvent.click(screen.getByRole("button", { name: "设置" }));
    await screen.findByTestId("settings-panel");
    await waitFor(() => expect(h.typesGet).toHaveBeenCalledTimes(2));
  });

  it("类型注册表 malformed：面板显示注册表错误而不是空注册表", async () => {
    await mountWithDoc();
    h.typesGet.mockRejectedValueOnce({
      code: "INVALID_REGISTRY",
      message: "iris.yaml 解析失败",
    });
    fireEvent.click(screen.getByRole("button", { name: "设置" }));
    const dialog = await screen.findByTestId("settings-panel");
    fireEvent.click(within(dialog).getByRole("button", { name: "文件与库" }));
    const group = await waitFor(() => {
      const el = dialog.querySelector<HTMLElement>(
        '[data-settings-group="type-registry"]',
      );
      expect(el).toBeTruthy();
      return el!;
    });
    await waitFor(() =>
      expect(within(group).getByRole("alert").textContent).toContain(
        "iris.yaml 无法解析",
      ),
    );
    expect(within(group).getByRole("alert").textContent).toContain(
      "类型注册表不可用",
    );
    expect(within(group).queryByTestId("types-empty")).toBeNull();
    expect(group.querySelector("[data-settings-type]")).toBeNull();
  });

  it("设置内搜索不影响 settings_geometry 的既有字段（tab / panel / controls）", async () => {
    // 走测试钩子路径：打开设置后，SettingsPanel 的 marker 会落到 test_marker；
    // 这里只验证 settings_geometry 的既有字段仍齐备，不改变其形状。
    markerLog.hook = true;
    render(<App />);
    await waitFor(() => expect(h.listCommands).toHaveBeenCalled());
    await screen.findByTitle("a.md");
    await waitFor(() =>
      expect(document.querySelector('[data-nav-lock="idle"]')).toBeTruthy(),
    );
    fireEvent.click(screen.getByRole("button", { name: "设置" }));
    const dialog = await screen.findByTestId("settings-panel");
    const geometryEntries = () =>
      markerLog.entries
        .filter((entry) => entry.step === "settings_geometry")
        .map(
          (entry) =>
            entry.data as {
              tab: string;
              viewport: { w: number; h: number };
              panel: { x: number; y: number; w: number; h: number } | null;
              controls: Array<{ key: string }>;
            },
        );
    await waitFor(() => expect(geometryEntries().length).toBeGreaterThan(0));
    const before = geometryEntries().at(-1)!;
    expect(before.tab).toBe("appearance");
    expect(before.panel).not.toBeNull();
    expect(Array.isArray(before.controls)).toBe(true);
    const beforeKeys = before.controls.map((control) => control.key);
    expect(beforeKeys).toEqual(
      expect.arrayContaining([
        "settings-search",
        "nav-appearance",
        "font-size",
      ]),
    );

    // 搜「索引」并点击页签入口结果：切到索引页签后，既有字段仍齐备，
    // 且新键 settings-search 进入 controls，不带坏既有键。
    const input = within(dialog).getByRole("searchbox", { name: "搜索设置" });
    fireEvent.change(input, { target: { value: "索引" } });
    const results = within(dialog).getByTestId("settings-search-results");
    const indexEntry = results.querySelector<HTMLElement>(
      '[data-settings-search-result="nav-index"]',
    );
    expect(indexEntry).not.toBeNull();
    fireEvent.click(indexEntry!);
    await waitFor(() => expect(geometryEntries().length).toBeGreaterThan(1));
    const after = geometryEntries().at(-1)!;
    expect(after.tab).toBe("index");
    expect(after.panel).not.toBeNull();
    expect(Array.isArray(after.controls)).toBe(true);
    const afterKeys = after.controls.map((control) => control.key);
    expect(afterKeys).toEqual(
      expect.arrayContaining([
        "settings-search",
        "nav-index",
        "index-rebuild",
        "index-verify",
      ]),
    );
    expect(after.viewport.w).toBeGreaterThan(0);
    expect(after.viewport.h).toBeGreaterThan(0);
    expect(screen.queryByTestId("settings-search-results")).toBeNull();
    expect(
      within(dialog)
        .getByRole("heading", { name: "索引与维护" })
        .textContent,
    ).toBe("索引与维护");
  });

  it("偏好写入失败时提示并回退默认", async () => {
    await mountWithDoc();
    const original = Storage.prototype.setItem;
    const spy = vi
      .spyOn(Storage.prototype, "setItem")
      .mockImplementation(() => {
        throw new Error("quota");
      });
    try {
      fireEvent.click(screen.getByRole("button", { name: "设置" }));
      const dialog = await screen.findByTestId("settings-panel");
      fireEvent.click(within(dialog).getByRole("button", { name: "深色" }));
      await waitFor(() =>
        expect(
          within(dialog).getByRole("alert").textContent,
        ).toContain("设置未能保存"),
      );
      // v0.6.0 S7：默认 theme 是 system（解析后为 light——测试环境 matchMedia 桩
      // 的 prefers-color-scheme: dark 不匹配），故 dataset.theme 仍是 light，
      // 但设置面板里按下的是「跟随系统」而非「浅色」。
      expect(document.documentElement.dataset.theme).toBe("light");
      expect(
        within(dialog)
          .getByRole("button", { name: "跟随系统" })
          .getAttribute("aria-pressed"),
      ).toBe("true");
      expect(
        within(dialog)
          .getByRole("button", { name: "浅色" })
          .getAttribute("aria-pressed"),
      ).toBe("false");
    } finally {
      spy.mockRestore();
      expect(original).toBe(Storage.prototype.setItem);
    }
  });

  it("打开 type:view 笔记渲染只读表格，行点击跳转笔记", async () => {
    const viewText =
      '---\ntype: view\nname: 文献库\nlayout: table\n---\n# 文献库\n\n```iris\nwhere: type = "source"\nsort: rating desc\ncolumns: [title, rating]\n```\n\n评分 ≥4 的文献。\n';
    h.fileList.mockResolvedValue({
      entries: [{ rel_path: "文献库.md", kind: "md", size: 10 }],
      warnings: [],
    });
    h.readDoc.mockImplementation(async (path: string) =>
      path === "文献库.md"
        ? {
            rel_path: "文献库.md",
            text: viewText,
            hash: "hv",
            mtime_ms: 0,
            original_line_ending: "lf",
          }
        : { ...docContent, rel_path: path },
    );
    h.viewsList.mockResolvedValue([
      { path: "文献库.md", name: "文献库", layout: "table" },
    ]);
    h.viewQuery.mockResolvedValue({
      name: "文献库",
      layout: "table",
      group: null,
      columns: ["title", "rating"],
      rows: [
        {
          path: "lit-000.md",
          fields: { title: "注意力机制", rating: 5 },
        },
      ],
      errors: [],
      warnings: [],
      truncated: false,
    });
    h.viewNoteModel.mockImplementation(async () =>
      noteModelOf((await h.readDoc("文献库.md")).text),
    );

    render(<App />);
    await waitFor(() => expect(h.listCommands).toHaveBeenCalled());
    fireEvent.keyDown(window, { key: "o", metaKey: true });
    // 视图在侧栏「数据库」分区（普通文件列表隐藏 type: view）
    fireEvent.click(await screen.findByTitle("文献库（table）"));
    await waitFor(() =>
      expect(h.viewQuery).toHaveBeenCalledWith("文献库.md"),
    );
    const table = await screen.findByRole("table");
    within(table).getByText("注意力机制");
    screen.getByText("评分 ≥4 的文献。");

    fireEvent.click(screen.getByRole("button", { name: "编辑源码" }));
    screen.getByText(/正在编辑视图源码/);
    fireEvent.click(screen.getByRole("button", { name: "返回表格" }));
    const tableAgain = await screen.findByRole("table");

    fireEvent.click(within(tableAgain).getByText("注意力机制"));
    await waitFor(() =>
      expect(h.readDoc).toHaveBeenCalledWith("lit-000.md"),
    );
  });

  it("行笔记外部修改（doc.changed）后视图行集重查（v0.15.2 步骤 02 / debt A83）", async () => {
    const viewText =
      '---\ntype: view\nname: 文献库\nlayout: table\n---\n# 文献库\n\n```iris\nwhere: type = "source"\nsort: rating desc\ncolumns: [title, rating]\n```\n\n评分 ≥4 的文献。\n';
    h.fileList.mockResolvedValue({
      entries: [{ rel_path: "文献库.md", kind: "md", size: 10 }],
      warnings: [],
    });
    h.readDoc.mockImplementation(async (path: string) =>
      path === "文献库.md"
        ? {
            rel_path: "文献库.md",
            text: viewText,
            hash: "hv",
            mtime_ms: 0,
            original_line_ending: "lf",
          }
        : { ...docContent, rel_path: path },
    );
    h.viewsList.mockResolvedValue([
      { path: "文献库.md", name: "文献库", layout: "table" },
    ]);
    const queryResult = (withRow: boolean) => ({
      name: "文献库",
      layout: "table",
      group: null,
      columns: ["title", "rating"],
      rows: withRow
        ? [{ path: "lit-000.md", fields: { title: "注意力机制", rating: 5 } }]
        : [],
      errors: [],
      warnings: [],
      truncated: false,
    });
    h.viewQuery.mockResolvedValue(queryResult(true));
    h.viewNoteModel.mockImplementation(async () =>
      noteModelOf((await h.readDoc("文献库.md")).text),
    );

    render(<App />);
    await waitFor(() => expect(h.listCommands).toHaveBeenCalled());
    fireEvent.keyDown(window, { key: "o", metaKey: true });
    fireEvent.click(await screen.findByTitle("文献库（table）"));
    await waitFor(() => expect(h.viewQuery).toHaveBeenCalledWith("文献库.md"));
    await screen.findByRole("table");

    const before = h.viewQuery.mock.calls.length;
    // 行笔记在应用外被修改 → 内核重索引并发 doc.changed → 外壳合并刷新 → 视图重查。
    h.viewQuery.mockResolvedValue(queryResult(false));
    await act(async () => {
      await h.emit("doc.changed", { relPath: "lit-000.md", change: "modified" });
    });
    await waitFor(() => expect(h.viewQuery.mock.calls.length).toBeGreaterThan(before));
    await waitFor(() => expect(screen.getByTestId("view-meta").textContent).toContain("0 行"));
  });

  it("视图顶部提示解析失败未入集，入口打开状态栏解析错误浮层（v0.15.2 步骤 03 / debt C51）", async () => {
    const viewText =
      '---\ntype: view\nname: 文献库\nlayout: table\n---\n# 文献库\n\n```iris\nwhere: type = "source"\ncolumns: [title]\n```\n';
    h.fileList.mockResolvedValue({
      entries: [{ rel_path: "文献库.md", kind: "md", size: 10 }],
      warnings: [],
    });
    h.readDoc.mockImplementation(async (path: string) =>
      path === "文献库.md"
        ? {
            rel_path: "文献库.md",
            text: viewText,
            hash: "hv",
            mtime_ms: 0,
            original_line_ending: "lf",
          }
        : { ...docContent, rel_path: path },
    );
    h.viewsList.mockResolvedValue([
      { path: "文献库.md", name: "文献库", layout: "table" },
    ]);
    h.viewQuery.mockResolvedValue({
      name: "文献库",
      layout: "table",
      group: null,
      folder: "library/",
      row_type: "source",
      columns: ["title"],
      rows: [{ path: "lit-000.md", fields: { title: "注意力机制" } }],
      errors: [],
      warnings: [],
      truncated: false,
      excluded_parse_errors: 2,
    });
    h.viewNoteModel.mockImplementation(async () =>
      noteModelOf((await h.readDoc("文献库.md")).text),
    );
    h.indexErrors.mockResolvedValue([
      { path: "坏一.md", message: "frontmatter 无法解析" },
      { path: "坏二.md", message: "frontmatter 无法解析" },
    ]);

    render(<App />);
    await waitFor(() => expect(h.listCommands).toHaveBeenCalled());
    fireEvent.keyDown(window, { key: "o", metaKey: true });
    fireEvent.click(await screen.findByTitle("文献库（table）"));
    await screen.findByRole("table");

    // 计数来自 view_query（内核），清单来自 index_errors——两者同谓词同源。
    const notice = await screen.findByText("2 篇笔记因解析失败未入集");
    expect(notice).toBeTruthy();
    // 入口复用状态栏浮层：点一下，状态栏解析错误列表展开。
    expect(screen.queryByText("坏一.md")).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "查看解析错误" }));
    expect(await screen.findByText("坏一.md")).toBeTruthy();
    expect(screen.getByTestId("parse-errors").getAttribute("aria-expanded")).toBe("true");
  });

  it("专注模式下「查看解析错误」仍可用：点击退出专注并打开浮层（spec §2.6 无专注例外）", async () => {
    const viewText =
      '---\ntype: view\nname: 文献库\nlayout: table\n---\n# 文献库\n\n```iris\nwhere: type = "source"\ncolumns: [title]\n```\n';
    h.fileList.mockResolvedValue({
      entries: [{ rel_path: "文献库.md", kind: "md", size: 10 }],
      warnings: [],
    });
    h.readDoc.mockImplementation(async (path: string) =>
      path === "文献库.md"
        ? {
            rel_path: "文献库.md",
            text: viewText,
            hash: "hv",
            mtime_ms: 0,
            original_line_ending: "lf",
          }
        : { ...docContent, rel_path: path },
    );
    h.viewsList.mockResolvedValue([
      { path: "文献库.md", name: "文献库", layout: "table" },
    ]);
    h.viewQuery.mockResolvedValue({
      name: "文献库",
      layout: "table",
      group: null,
      folder: "library/",
      row_type: "source",
      columns: ["title"],
      rows: [{ path: "lit-000.md", fields: { title: "注意力机制" } }],
      errors: [],
      warnings: [],
      truncated: false,
      excluded_parse_errors: 2,
    });
    h.viewNoteModel.mockImplementation(async () =>
      noteModelOf((await h.readDoc("文献库.md")).text),
    );
    h.indexErrors.mockResolvedValue([
      { path: "坏一.md", message: "frontmatter 无法解析" },
      { path: "坏二.md", message: "frontmatter 无法解析" },
    ]);

    render(<App />);
    await waitFor(() => expect(h.listCommands).toHaveBeenCalled());
    fireEvent.keyDown(window, { key: "o", metaKey: true });
    fireEvent.click(await screen.findByTitle("文献库（table）"));
    await screen.findByText("2 篇笔记因解析失败未入集");

    // 进入专注模式：状态栏不再渲染。
    fireEvent.keyDown(document.body, { key: "k", metaKey: true });
    await screen.findByTestId("palette-backdrop");
    fireEvent.click(document.querySelector('[data-command-id="editor.focusMode"]')!);
    await waitFor(() => expect(screen.queryByTestId("parse-errors")).toBeNull());

    // 入口仍在，点击后退出专注模式（状态栏回来）并展开解析错误列表。
    fireEvent.click(screen.getByRole("button", { name: "查看解析错误" }));
    expect(await screen.findByText("坏一.md")).toBeTruthy();
    expect(screen.getByTestId("parse-errors").getAttribute("aria-expanded")).toBe("true");
  });

  it("关闭脏标签在保存失败时阻止关闭", async () => {
    const coordinator = await mountWithDoc();
    coordinator.dirty = true;
    coordinator.requestSave = vi.fn(async () => {});
    fireEvent.click(screen.getByRole("button", { name: "关闭 a.md" }));
    await waitFor(() =>
      screen.getByText("有未保存的更改，请先处理冲突或重试保存"),
    );
    screen.getByRole("tab", { name: /a\.md/ });
  });

  it("关闭最后一个标签回到未选择文档", async () => {
    await mountWithDoc();
    fireEvent.click(screen.getByRole("button", { name: "关闭 a.md" }));
    await waitFor(() => screen.getByText("未选择文档"));
    expect(screen.queryAllByRole("tab")).toHaveLength(0);
  });

  it("顶部 + 通过 doc.create 新建实际文档并打开标签", async () => {
    await mountWithDoc();
    const topbar = document.querySelector<HTMLElement>("[data-shell-topbar]")!;
    fireEvent.click(within(topbar).getByRole("button", { name: "新建笔记" }));
    await waitFor(() => screen.getByRole("tab", { name: /new\.md/ }));
  });

  it("关闭实质空白且文件名未改的标签 → 物理删除该文件（v0.12.16）", async () => {
    h.executeCommand.mockImplementation(async (id: string) => {
      if (id === "doc.create") return { rel_path: "未命名.md", hash: "h-new", mtime_ms: 0 };
      return defaultExecute(id);
    });
    h.readDoc.mockImplementation(async (path: string) =>
      path === "未命名.md"
        ? { ...docContent, rel_path: path, text: "", hash: "h-blank" }
        : docContent,
    );
    await mountWithDoc();
    const topbar = document.querySelector<HTMLElement>("[data-shell-topbar]")!;
    fireEvent.click(within(topbar).getByRole("button", { name: "新建笔记" }));
    await screen.findByRole("tab", { name: /未命名/ });
    fireEvent.click(screen.getByRole("button", { name: "关闭 未命名.md" }));
    await waitFor(() =>
      expect(
        h.executeCommand.mock.calls.some(
          ([id, args]) =>
            id === "doc.delete" &&
            (args as { path?: string } | undefined)?.path === "未命名.md" &&
            (args as { expectedHash?: string } | undefined)?.expectedHash === "h-blank",
        ),
      ).toBe(true),
    );
  });

  it("默认名但磁盘有内容 → 保留文件（不吞外部写入）", async () => {
    h.executeCommand.mockImplementation(async (id: string) => {
      if (id === "doc.create") return { rel_path: "未命名.md", hash: "h-new", mtime_ms: 0 };
      return defaultExecute(id);
    });
    h.readDoc.mockImplementation(async (path: string) =>
      path === "未命名.md"
        ? { ...docContent, rel_path: path, text: "外部写入", hash: "h-ext" }
        : docContent,
    );
    await mountWithDoc();
    const topbar = document.querySelector<HTMLElement>("[data-shell-topbar]")!;
    fireEvent.click(within(topbar).getByRole("button", { name: "新建笔记" }));
    await screen.findByRole("tab", { name: /未命名/ });
    fireEvent.click(screen.getByRole("button", { name: "关闭 未命名.md" }));
    await waitFor(() => expect(screen.queryByRole("tab", { name: /未命名/ })).toBeNull());
    expect(h.executeCommand.mock.calls.some(([id]) => id === "doc.delete")).toBe(false);
  });

  it("关闭有内容的标签不删除文件", async () => {
    await mountWithDoc();
    fireEvent.click(screen.getByRole("button", { name: "关闭 a.md" }));
    await waitFor(() => screen.getByText("未选择文档"));
    expect(h.executeCommand.mock.calls.some(([id]) => id === "doc.delete")).toBe(false);
  });

  it("文件浏览器列出 md 与附件；附件只显示路径不打开", async () => {
    await mountWithDoc();
    // 一级文件夹默认展开：assets 下的附件直接可见，附件行带格式徽标
    expect(await screen.findByText("assets")).toBeTruthy();
    expect(await screen.findByText("png")).toBeTruthy();
    fireEvent.click(screen.getByText("png"));
    screen.getByText(/只读附件 · assets\/fig\.png/);
    // 文档区仍是 a.md（附件不抢焦点/不打开）
    expect(document.querySelector(".cm-content")).toBeTruthy();
  });

  it("侧栏可收起与恢复", async () => {
    await mountWithDoc();
    fireEvent.click(screen.getByLabelText("收起侧栏"));
    screen.getByLabelText("展开侧栏");
    fireEvent.click(screen.getByLabelText("展开侧栏"));
    screen.getByLabelText("收起侧栏");
  });

  it("缺失附件渲染占位框 + 路径", async () => {
    const img = "![缺图](assets/missing.png)";
    h.readDoc.mockResolvedValue({
      ...docContent,
      text: `正文 ${img}\n`,
    });
    h.missingAssets.mockResolvedValue([
      { raw: img, path: "assets/missing.png" },
    ]);
    await mountWithDoc();
    const box = await waitFor(() => {
      const el = document.querySelector(".cm-asset-missing");
      expect(el).toBeTruthy();
      return el!;
    });
    expect(box.textContent).toContain("assets/missing.png");
    expect(document.querySelector(".cm-content")?.textContent).toContain(
      "assets/missing.png",
    );
  });

  it("链接视图查询失败时保留原文，不隐藏路径", async () => {
    h.readDoc.mockResolvedValue({
      ...docContent,
      text: "见 [显示](b.md#^a1b2c)。",
    });
    h.linksForSource.mockRejectedValue({
      code: "INDEX_UNAVAILABLE",
      message: "索引不可用",
    });
    await mountWithDoc();
    await waitFor(() => {
      expect(
        document.querySelector(".cm-content")?.textContent,
      ).toContain("[显示](b.md#^a1b2c)");
    });
    expect(document.querySelector(".cm-link-text")).toBeNull();
  });

  it("嵌入目标缺失退化为快照占位，不写入文件", async () => {
    const raw = "[历史快照](lit.md#^gone)";
    h.readDoc.mockResolvedValue({
      ...docContent,
      text: `${raw}\n`,
    });
    h.linksForSource.mockResolvedValue([
      {
        source_doc: "a.md",
        source_block: "#1/¶1",
        source_text: raw,
        target_doc: "lit.md",
        target_block: "gone",
        kind: "embed",
        raw,
        snapshot: "历史快照",
        status: "dangling",
      },
    ]);
    await mountWithDoc();
    const card = await waitFor(() => {
      const el = document.querySelector<HTMLElement>(".cm-embed");
      expect(el).toBeTruthy();
      return el!;
    });
    expect(card.getAttribute("data-dangling")).toBe("true");
    expect(card.textContent).toContain("历史快照");
    expect(card.textContent).toContain("目标已删除");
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

describe("统一搜索（M1b S4 集成；v0.11.19 起全文结果在内容分区）", () => {
  it("⌘⇧F 搜索、Enter 打开结果并定位块", async () => {
    h.searchFullText.mockResolvedValue([
      {
        path: "a.md",
        title: "a",
        address: "#1/¶1",
        snippet: "hello",
        ranges: [{ start: 0, end: 5 }],
        score: 1,
        short_query: false,
      },
    ]);
    await mountWithDoc();
    fireEvent.keyDown(window, { key: "f", metaKey: true, shiftKey: true });
    const input = await screen.findByRole("combobox", { name: "搜索笔记与内容" });
    fireEvent.change(input, { target: { value: "hello" } });
    await waitFor(() =>
      expect(document.querySelector("[data-search-result]")).toBeTruthy(),
    );
    fireEvent.keyDown(input, { key: "Enter" });
    await waitFor(() => expect(h.blockGet).toHaveBeenCalledWith("a.md", "#1/¶1"));
    await waitFor(() => {
      const dom = document.querySelector<HTMLElement>(".cm-editor");
      const view = dom ? EditorView.findFromDOM(dom) : null;
      expect(view?.state.selection.main.head).toBe(5);
    });
  });
});

describe("属性面板（M1b S3 集成）", () => {
  it("切到属性 tab 载入字段；写回后单步撤销写回旧值", async () => {
    await mountWithDoc();
    // ⌘⇧B 打开右栏
    fireEvent.keyDown(window, { key: "b", metaKey: true, shiftKey: true });
    await screen.findByRole("tab", { name: "属性" });
    fireEvent.click(screen.getByRole("tab", { name: "属性" }));

    await waitFor(() => expect(h.propertiesGet).toHaveBeenCalledWith("a.md"));
    const title = await screen.findByLabelText("标题");
    fireEvent.change(title, { target: { value: "新标题" } });
    fireEvent.keyDown(title, { key: "Enter" });
    await waitFor(() => expect(h.setPropertyAndSync).toHaveBeenCalledTimes(1));
    expect(h.setPropertyAndSync.mock.calls[0][0]).toMatchObject({
      doc: "a.md",
      key: "title",
      value: "新标题",
    });

    // 单步撤销：toast 动作写回旧值
    const undo = await screen.findByText("撤销");
    fireEvent.click(undo);
    await waitFor(() => expect(h.setPropertyAndSync).toHaveBeenCalledTimes(2));
    expect(h.setPropertyAndSync.mock.calls[1][0]).toMatchObject({
      key: "title",
      value: "样例",
    });
  });

  it("属性写回在途时锁定编辑器，写完后解锁", async () => {
    let release!: (value: { hash: string; key: string; value: unknown }) => void;
    h.setPropertyAndSync.mockImplementationOnce(
      () =>
        new Promise((resolve) => {
          release = resolve;
        }),
    );
    await mountWithDoc();
    fireEvent.keyDown(window, { key: "b", metaKey: true, shiftKey: true });
    await screen.findByRole("tab", { name: "属性" });
    fireEvent.click(screen.getByRole("tab", { name: "属性" }));
    const title = await screen.findByLabelText("标题");
    fireEvent.change(title, { target: { value: "新标题" } });
    fireEvent.keyDown(title, { key: "Enter" });
    await waitFor(() => expect(h.setPropertyAndSync).toHaveBeenCalled());

    const dom = document.querySelector<HTMLElement>(".cm-editor");
    const view = dom ? EditorView.findFromDOM(dom) : null;
    expect(view).toBeTruthy();
    expect(view!.state.readOnly).toBe(true);

    await act(async () => {
      release({ hash: "h1", key: "title", value: "新标题" });
    });
    await waitFor(() => expect(view!.state.readOnly).toBe(false));
  });

  it("写回失败显示错误 toast，面板不关闭", async () => {
    h.setPropertyAndSync.mockRejectedValueOnce({ code: "WRITE_CONFLICT", message: "写入冲突" });
    await mountWithDoc();
    fireEvent.keyDown(window, { key: "b", metaKey: true, shiftKey: true });
    await screen.findByRole("tab", { name: "属性" });
    fireEvent.click(screen.getByRole("tab", { name: "属性" }));
    const title = await screen.findByLabelText("标题");
    fireEvent.change(title, { target: { value: "新" } });
    fireEvent.keyDown(title, { key: "Enter" });
    await waitFor(() => expect(h.setPropertyAndSync).toHaveBeenCalled());
    // 面板仍在（tab 可见），错误 toast 出现
    screen.getByRole("tab", { name: "属性" });
    expect(await screen.findByText(/写入冲突/)).toBeTruthy();
  });
});

describe("S5 rename/move", () => {
  // v0.11.19（ADR-0038）：重命名 / 移动砍出命令面板，入口收敛到文件行 ⋯ 菜单
  it("文件行菜单重命名活动文档：标签路径更新、缓冲重挂", async () => {
    h.renameDoc.mockResolvedValue({
      path: "a2.md",
      partial: false,
      rewritten: ["a.md"],
      failed: [],
    });
    const coordinator = await mountWithDoc();
    openRowMenu("a.md", "重命名…");
    const dialog = await screen.findByLabelText("新文件名");
    expect((dialog as HTMLInputElement).value).toBe("a.md");
    fireEvent.change(dialog, { target: { value: "a2.md" } });
    fireEvent.keyDown(dialog, { key: "Enter" });

    await waitFor(() => expect(h.renameDoc).toHaveBeenCalledWith("a.md", "a2.md"));
    await screen.findByTitle("标签页：a2.md");
    expect(screen.queryByTitle("标签页：a.md")).toBeNull();
    await waitFor(() => expect(h.readDoc).toHaveBeenCalledWith("a2.md"));
    expect(coordinator.disposed).toBe(true);
    expect(h.instances.length).toBeGreaterThanOrEqual(2);
  });

  it("部分失败显示计数与重试入口，重试成功后收敛", async () => {
    h.renameDoc.mockResolvedValue({
      path: "a2.md",
      partial: true,
      rewritten: [],
      failed: ["a2.md"],
    });
    h.rewriteLinks.mockResolvedValue({ rewritten: ["a2.md"], failed: [] });
    await mountWithDoc();
    openRowMenu("a.md", "重命名…");
    const dialog = await screen.findByLabelText("新文件名");
    fireEvent.change(dialog, { target: { value: "a2.md" } });
    fireEvent.keyDown(dialog, { key: "Enter" });

    expect(await screen.findByText(/改链成功 0 篇，失败 1 篇/)).toBeTruthy();
    const retry = await screen.findByText("重试改链");
    fireEvent.click(retry);
    await waitFor(() =>
      expect(h.rewriteLinks).toHaveBeenCalledWith("a.md", "a2.md"),
    );
    expect(await screen.findByText(/改链完成/)).toBeTruthy();
  });
});

describe("Windows 自绘标题栏（ADR-0026）", () => {
  it("平台为 windows 时渲染窗口控制簇、打开文件夹入口并跟踪最大化状态", async () => {
    document.documentElement.dataset.platform = "windows";
    try {
      render(<App />);
      await waitFor(() => expect(h.listCommands).toHaveBeenCalled());
      screen.getByRole("button", { name: "最小化" });
      screen.getByRole("button", { name: "最大化" });
      screen.getByRole("button", { name: "关闭" });
      // 扉页是裸顶栏：打开文件夹入口在扉页，不在顶栏。
      expect(screen.queryByRole("button", { name: "打开文件夹…" })).toBeNull();
      screen.getByRole("button", { name: /打开文件夹/ });
      // 空态提示按平台呈现快捷键：Windows 不应出现 ⌘。
      screen.getByText(/Ctrl\+O/);
      await waitFor(() => expect(h.isMaximized).toHaveBeenCalled());
      expect(h.onResized).toHaveBeenCalled();
      fireEvent.click(screen.getByRole("button", { name: "最小化" }));
      expect(h.minimize).toHaveBeenCalledTimes(1);
      fireEvent.click(screen.getByRole("button", { name: "最大化" }));
      expect(h.toggleMaximize).toHaveBeenCalledTimes(1);
      fireEvent.click(screen.getByRole("button", { name: "关闭" }));
      expect(h.close).toHaveBeenCalledTimes(1);
    } finally {
      delete document.documentElement.dataset.platform;
    }
  });
});

describe("C5 命令分支回归", () => {
  it("命令面板可打开", async () => {
    render(<App />);
    await waitFor(() => expect(h.listCommands).toHaveBeenCalled());
    // 打开命令面板
    fireEvent.keyDown(document.body, { key: "k", metaKey: true });
    await screen.findByTestId("palette-backdrop");
    // 面板应显示过滤输入框
    screen.getByLabelText("命令过滤");
  });

  // v0.11.4：`editor.focusMode` 是 M4 新能力面，此前**零用例**（提交自述「C5 命令分支
  // 回归测试」实际只补了「面板能打开」一条）。断言宿主真的收到内核返回的
  // `{action:"toggleFocusMode"}` 并切换状态——不是只断言 executeCommand 被调用。
  it("命令面板的专注模式：内核返回 toggleFocusMode 后宿主切到专注态", async () => {
    render(<App />);
    await waitFor(() => expect(h.listCommands).toHaveBeenCalled());
    fireEvent.keyDown(document.body, { key: "k", metaKey: true });
    await screen.findByTestId("palette-backdrop");

    fireEvent.click(document.querySelector('[data-command-id="editor.focusMode"]')!);

    await waitFor(() =>
      expect(h.executeCommand).toHaveBeenCalledWith(
        "editor.focusMode",
        null,
        expect.anything(),
      ),
    );
    // 宿主副作用：进入专注模式后状态栏不再渲染。
    await waitFor(() => expect(screen.queryByText("专注模式")).toBeTruthy());
  });
});

describe("B5 A · 大纲偏移下沉（选区不再重渲染 App 外壳）", () => {
  async function mountProfiled() {
    const commits: number[] = [];
    render(
      <Profiler
        id="app-shell"
        onRender={(_id, _phase, actualDuration) => commits.push(actualDuration)}
      >
        <App />
      </Profiler>,
    );
    await waitFor(() => expect(h.listCommands).toHaveBeenCalled());
    fireEvent.keyDown(window, { key: "o", metaKey: true });
    await screen.findByTitle("a.md");
    fireEvent.click(screen.getByTitle("a.md"));
    await waitFor(() => expect(h.instances).toHaveLength(1));
    await waitFor(() => expect(document.querySelector('[data-nav-lock="idle"]')).toBeTruthy());
    const dom = document.querySelector<HTMLElement>(".cm-editor");
    const view = dom ? EditorView.findFromDOM(dom) : null;
    expect(view).toBeTruthy();
    return { commits, view: view! };
  }

  it("面板关闭时，选区变化不触发 App 重渲染", async () => {
    const { commits, view } = await mountProfiled();
    await new Promise((resolve) => setTimeout(resolve, 30));
    commits.length = 0;
    for (const anchor of [1, 2, 3]) {
      view.dispatch({ selection: { anchor } });
      await new Promise((resolve) => setTimeout(resolve, 200));
    }
    expect(commits).toEqual([]);
  });

  it("大纲 tab 打开时高亮随选区更新，但 App 外壳仍不重渲染", async () => {
    h.readDoc.mockResolvedValue({
      ...docContent,
      text: "# 一\n\n正文段落\n\n## 二\n\n更多正文\n",
    });
    h.outline.mockResolvedValue([
      { level: 1, text: "一", block_id: null, address: "#1/¶1", start_utf16: 0 },
      { level: 2, text: "二", block_id: "e2e2e", address: "#2/¶1", start_utf16: 14 },
    ]);
    const { commits, view } = await mountProfiled();
    fireEvent.click(screen.getByRole("button", { name: "展开面板" }));
    fireEvent.click(await screen.findByRole("tab", { name: "大纲" }));
    await screen.findByRole("button", { name: "跳转到 二" });
    // 打开大纲时用当前选区（文首）初始化高亮——此前只在后续选区变化才有值。
    await waitFor(() =>
      expect(screen.getByRole("button", { name: "跳转到 一" }).getAttribute("data-current")).toBe(
        "true",
      ),
    );
    await new Promise((resolve) => setTimeout(resolve, 30));
    commits.length = 0;
    view.dispatch({ selection: { anchor: 14 } });
    await waitFor(() =>
      expect(screen.getByRole("button", { name: "跳转到 二" }).getAttribute("data-current")).toBe(
        "true",
      ),
    );
    // 注：React.Profiler 量的是整棵子树；大纲自身因 store 通知而重渲染是预期的，
    // 故这里只断言高亮行为；「App 外壳不因选区重渲染」由上面面板关闭用例（该子树
    // 此时无任何后代会更新）与 App.tsx 只写 store 不 setState 共同锁定。
    expect(commits.length).toBeLessThanOrEqual(1);
  });
});

describe("B5 E · A69 docRevision：editorText 不再是第二真相", () => {
  it("外部重载文本与旧 prop 等值：仍替换被改脏的缓冲", async () => {
    const coordinator = await mountWithDoc();
    const dom = document.querySelector<HTMLElement>(".cm-editor");
    const view = dom ? EditorView.findFromDOM(dom) : null;
    expect(view).toBeTruthy();
    act(() => {
      view!.dispatch({ changes: { from: 0, insert: "!" } });
    });
    await waitFor(() => expect(coordinator.getLatestText()).toBe("!hello"));
    // 模拟磁盘可被采纳（例如冲突已解决后）：缓冲 != editorText，但磁盘文本 == editorText。
    coordinator.dirty = false;
    h.readDoc.mockResolvedValue({ ...docContent, text: "hello", hash: "h-disk-same" });
    await act(async () => {
      await h.emit("doc.changed", { relPath: "a.md", change: "modified" });
    });
    await waitFor(() => expect(coordinator.getLatestText()).toBe("hello"));
    await waitFor(() => expect(view!.state.doc.toString()).toBe("hello"));
    expect(coordinator.getStatus().baselineHash).toBe("h-disk-same");
  });

  it("视图源码模式编辑后返回表格：说明文字来自读盘的 view_note_model，不是编辑器缓冲", async () => {
    const viewText =
      '---\ntype: view\nname: 文献库\nlayout: table\n---\n# 文献库\n\n```iris\nwhere: type = "source"\nsort: rating desc\ncolumns: [title, rating]\n```\n\n评分 ≥4 的文献。\n';
    h.fileList.mockResolvedValue({
      entries: [{ rel_path: "文献库.md", kind: "md", size: 10 }],
      warnings: [],
    });
    // 模拟磁盘：doc.save 落盘后 readDoc 才返回新文本（v0.12.15 / B6b：`view_note_model`
    // 读盘，不再读编辑器缓冲——returnToView 先 ensureSaved，再由内核重新解析）。
    let diskText = viewText;
    h.readDoc.mockImplementation(async (path: string) =>
      path === "文献库.md"
        ? {
            rel_path: "文献库.md",
            text: diskText,
            hash: "hv",
            mtime_ms: 0,
            original_line_ending: "lf",
          }
        : { ...docContent, rel_path: path },
    );
    h.executeCommand.mockImplementation(async (id: string, params: unknown) => {
      if (id === "doc.save") {
        diskText = (params as { content: string }).content;
        return { hash: "h-save", mtime_ms: 0 };
      }
      return defaultExecute(id);
    });
    h.viewsList.mockResolvedValue([{ path: "文献库.md", name: "文献库", layout: "table" }]);
    h.viewQuery.mockResolvedValue({
      name: "文献库",
      layout: "table",
      group: null,
      columns: ["title", "rating"],
      rows: [{ path: "lit-000.md", fields: { title: "注意力机制", rating: 5 } }],
      errors: [],
      warnings: [],
      truncated: false,
    });
    // v0.12.15 / B6b：说明文字来自只读 IPC `view_note_model`（读盘），不再是外壳解析缓冲。
    // returnToView 先 ensureSaved 再切回 → 第二次读盘拿到编辑后的源码。
    h.viewNoteModel.mockImplementation(async () => noteModelOf((await h.readDoc("文献库.md")).text));

    render(<App />);
    await waitFor(() => expect(h.listCommands).toHaveBeenCalled());
    fireEvent.keyDown(window, { key: "o", metaKey: true });
    fireEvent.click(await screen.findByTitle("文献库（table）"));
    await waitFor(() => expect(h.viewQuery).toHaveBeenCalledWith("文献库.md"));
    await screen.findByRole("table");

    fireEvent.click(screen.getByRole("button", { name: "编辑源码" }));
    expect(await screen.findByText(/正在编辑视图源码/)).toBeTruthy();
    const dom = document.querySelector<HTMLElement>(".cm-editor");
    const view = dom ? EditorView.findFromDOM(dom) : null;
    expect(view).toBeTruthy();
    // onChange 在导航锁未回到 idle 时会被忽略（selectDoc 的 finally 才复位）；等它复位
    // 再编辑，这次编辑才会进协调器 → 落盘 → 返回表格时内核重新解析到新说明。
    await waitFor(() =>
      expect(document.querySelector("[data-nav-lock]")?.getAttribute("data-nav-lock")).toBe("idle"),
    );
    const before = view!.state.doc.toString();
    const from = before.indexOf("评分 ≥4 的文献。");
    expect(from).toBeGreaterThanOrEqual(0);
    act(() => {
      view!.dispatch({
        changes: { from, to: from + "评分 ≥4 的文献。".length, insert: "评分 ≥5 的文献。" },
      });
    });
    await waitFor(() => expect(view!.state.doc.toString()).toContain("评分 ≥5 的文献。"));

    fireEvent.click(screen.getByRole("button", { name: "返回表格" }));
    await screen.findByRole("table");
    // v0.12.15 / B6b：视图说明来自只读 IPC `view_note_model`（读盘）。returnToView 先
    // `ensureSaved` 再切回；编辑经 onChange 进入协调器 → 落盘 → 内核重新解析。
    // 若返回表格仍显示旧说明，说明保存没有先于重读发生。
    expect(h.viewNoteModel).toHaveBeenCalled();
    expect(await screen.findByText("评分 ≥5 的文献。")).toBeTruthy();
    expect(screen.queryByText("评分 ≥4 的文献。")).toBeNull();
    expect(diskText).toContain("评分 ≥5 的文献。");
  });
});

describe("B5 F · A70 异步 attachDoc 的会话复检", () => {
  type Gate<T> = { promise: Promise<T>; resolve: (value: T) => void };
  function gate<T>(): Gate<T> {
    let resolve!: (value: T) => void;
    const promise = new Promise<T>((r) => {
      resolve = r;
    });
    return { promise, resolve };
  }

  it("冻结当前块在途时切到 b.md：a 的迟到结果不切回（A70）", async () => {
    h.fileList.mockResolvedValue({
      entries: [
        { rel_path: "a.md", kind: "md", size: 5 },
        { rel_path: "b.md", kind: "md", size: 4 },
      ],
      warnings: [],
    });
    h.readDoc.mockImplementation(async (path: string) =>
      path === "b.md"
        ? { rel_path: "b.md", text: "beta", hash: "hb", mtime_ms: 0, original_line_ending: "lf" }
        : { ...docContent },
    );
    h.blockAt.mockResolvedValue({
      doc: "a.md",
      address: "#1/¶1",
      block_id: null,
      kind: "paragraph",
      start_byte: 0,
      end_byte: 5,
      start_utf16: 0,
      end_utf16: 5,
      text: "hello",
    });
    const freeze = gate<{ block_id: string }>();
    const original = h.executeCommand.getMockImplementation()!;
    h.executeCommand.mockImplementation(async (id: string, params: unknown, ctx: unknown) => {
      if (id === "block.freeze") return await freeze.promise;
      return original(id, params, ctx);
    });

    const coordinatorA = await mountWithDoc();
    await openPalette();
    fireEvent.click(screen.getByText(/内部命令（\d+）/));
    fireEvent.click(screen.getByText("冻结当前块"));
    await waitFor(() =>
      expect(h.executeCommand.mock.calls.some(([id]) => id === "block.freeze")).toBe(true),
    );

    // 冻结在途 → 用户切到 b.md
    fireEvent.click(await screen.findByTitle("b.md"));
    await waitFor(() => expect(h.instances).toHaveLength(2));
    const coordinatorB = h.instances[1];
    await waitFor(() => expect(coordinatorB.getLatestText()).toBe("beta"));

    await act(async () => {
      freeze.resolve({ block_id: "abc12" });
    });
    await waitFor(() =>
      expect(screen.getByRole("tab", { name: /b\.md/ }).getAttribute("aria-selected")).toBe("true"),
    );
    const dom = document.querySelector<HTMLElement>(".cm-editor");
    const view = dom ? EditorView.findFromDOM(dom) : null;
    expect(view?.state.doc.toString()).toBe("beta");
    expect(coordinatorB.disposed).toBe(false);
    expect(h.instances).toHaveLength(2);
    expect(coordinatorA.disposed).toBe(true);
    // 写操作本身已落盘/有成功提示；只是不碰 UI 活动文档。
    expect(h.executeCommand.mock.calls.some(([id]) => id === "block.freeze")).toBe(true);
  });

  it("属性写回在途时切到 b.md：迟到的 attachDoc 不切回 a（A70）", async () => {
    h.fileList.mockResolvedValue({
      entries: [
        { rel_path: "a.md", kind: "md", size: 5 },
        { rel_path: "b.md", kind: "md", size: 4 },
      ],
      warnings: [],
    });
    h.readDoc.mockImplementation(async (path: string) =>
      path === "b.md"
        ? { rel_path: "b.md", text: "beta", hash: "hb", mtime_ms: 0, original_line_ending: "lf" }
        : { ...docContent },
    );
    let captured: { attachDoc: (path: string, text: string, hash: string) => void } | null = null;
    const write = gate<{ hash: string; key: string; value: unknown }>();
    h.setPropertyAndSync.mockImplementationOnce((opts: { attachDoc: (p: string, t: string, h: string) => void }) => {
      captured = opts;
      return write.promise;
    });

    await mountWithDoc();
    fireEvent.keyDown(window, { key: "b", metaKey: true, shiftKey: true });
    await screen.findByRole("tab", { name: "属性" });
    fireEvent.click(screen.getByRole("tab", { name: "属性" }));
    const title = await screen.findByLabelText("标题");
    fireEvent.change(title, { target: { value: "新标题" } });
    fireEvent.keyDown(title, { key: "Enter" });
    await waitFor(() => expect(h.setPropertyAndSync).toHaveBeenCalled());

    fireEvent.click(await screen.findByTitle("b.md"));
    await waitFor(() => expect(h.instances).toHaveLength(2));
    const coordinatorB = h.instances[1];
    await waitFor(() => expect(coordinatorB.getLatestText()).toBe("beta"));

    await act(async () => {
      // 真实 setPropertyAndSync 在 await 后回调 attachDoc；此时会话已变成 b.md。
      captured!.attachDoc("a.md", "stale text from a", "h-stale");
      write.resolve({ hash: "h-stale", key: "title", value: "新标题" });
    });
    await waitFor(() =>
      expect(screen.getByRole("tab", { name: /b\.md/ }).getAttribute("aria-selected")).toBe("true"),
    );
    const dom = document.querySelector<HTMLElement>(".cm-editor");
    const view = dom ? EditorView.findFromDOM(dom) : null;
    expect(view?.state.doc.toString()).toBe("beta");
    expect(coordinatorB.disposed).toBe(false);
    expect(h.instances).toHaveLength(2);
  });
});

describe("B5 C · 链接派生数据引用稳定", () => {
  it("links.changed 后数据未变：四个链接 facet 的引用全部保持", async () => {
    h.linksForSource.mockResolvedValue([
      {
        source_doc: "a.md",
        source_block: "#1/¶1",
        source_text: "见 [历史快照](missing.md)。",
        target_doc: "missing.md",
        target_block: null,
        kind: "doc",
        raw: "[历史快照](missing.md)",
        snapshot: "历史快照",
        status: "dangling",
      },
    ]);
    h.missingAssets.mockResolvedValue([{ raw: "![](asset.png)", path: "asset.png" }]);
    h.invalidLinks.mockResolvedValue([{ raw: "[逃逸](../out.md)", path: "../out.md" }]);
    h.readDoc.mockResolvedValue({
      ...docContent,
      text: "见 [历史快照](missing.md) 与 ![](asset.png) 与 [逃逸](../out.md)。",
    });
    await mountWithDoc();
    await waitFor(() =>
      expect(document.querySelector(".cm-link-dangling-note")?.textContent).toBe("目标已删除"),
    );
    const dom = document.querySelector<HTMLElement>(".cm-editor");
    const view = dom ? EditorView.findFromDOM(dom) : null;
    expect(view).toBeTruthy();
    const before = {
      views: view!.state.facet(linkViews),
      dangling: view!.state.facet(danglingLinks),
      missing: view!.state.facet(missingAssets),
      invalid: view!.state.facet(invalidLinks),
    };
    await act(async () => {
      await h.emit("links.changed", { relPath: "a.md" });
    });
    await new Promise((resolve) => setTimeout(resolve, 60));
    expect(view!.state.facet(linkViews)).toBe(before.views);
    expect(view!.state.facet(danglingLinks)).toBe(before.dangling);
    expect(view!.state.facet(missingAssets)).toBe(before.missing);
    expect(view!.state.facet(invalidLinks)).toBe(before.invalid);
  });
});

describe("B5 复核 · preserveRaw 在成功轮复位（v0.12.13）", () => {
  it("索引报错后再成功：preserveRaw 从 true 回到 false", async () => {
    // 全部调用先失败：模拟索引瞬时不可用，逃生舱打开（原文可见）。
    h.linksForSource.mockRejectedValue(new Error("index down"));
    await mountWithDoc();
    const dom = document.querySelector<HTMLElement>(".cm-editor");
    const view = dom ? EditorView.findFromDOM(dom) : null;
    expect(view).toBeTruthy();
    await waitFor(() => expect(view!.state.facet(preserveRaw)).toBe(true));

    // 索引恢复：下一轮成功必须撤销逃生舱，否则同一文档被钉在「全部原文」直到切档。
    h.linksForSource.mockResolvedValue([]);
    await act(async () => {
      await h.emit("links.changed", { relPath: "a.md" });
    });
    await waitFor(() => expect(view!.state.facet(preserveRaw)).toBe(false));
  });
});

describe("B6a · A50 链接激活（v0.12.14）", () => {
  const linkRecord = {
    source_doc: "a.md",
    source_block: "#1/¶1",
    source_text: "见 [目标](b.md)。",
    target_doc: "b.md",
    target_block: null,
    kind: "doc",
    raw: "[目标](b.md)",
    snapshot: "目标",
    status: "ok",
  };

  it("⌘+点击内部链接跳到目标文档", async () => {
    h.readDoc.mockResolvedValue({
      ...docContent,
      text: "见 [目标](b.md) 与 <https://e.com/a>。",
    });
    h.linksForSource.mockResolvedValue([linkRecord]);
    await mountWithDoc();
    const el = await waitFor(
      () => {
        const found = [...document.querySelectorAll<HTMLElement>(".cm-link-text")].find(
          (node) => node.textContent === "目标",
        );
        expect(found).toBeTruthy();
        return found!;
      },
      { timeout: 5000 },
    );
    fireEvent.mouseDown(el, { metaKey: true });
    await waitFor(() => expect(h.readDoc).toHaveBeenCalledWith("b.md"), { timeout: 5000 });
  });

  it("⌘+点击自动链接（外部 URL）不跳转", async () => {
    h.readDoc.mockResolvedValue({
      ...docContent,
      text: "见 [目标](b.md) 与 <https://e.com/a>。",
    });
    h.linksForSource.mockResolvedValue([linkRecord]);
    await mountWithDoc();
    const el = await waitFor(
      () => {
        const found = [...document.querySelectorAll<HTMLElement>(".cm-link-text")].find(
          (node) => node.textContent === "https://e.com/a",
        );
        expect(found).toBeTruthy();
        return found!;
      },
      { timeout: 5000 },
    );
    const before = h.readDoc.mock.calls.length;
    fireEvent.mouseDown(el, { metaKey: true });
    await new Promise((resolve) => setTimeout(resolve, 150));
    expect(h.readDoc.mock.calls.length).toBe(before);
  });
});

describe("M6-8G · 状态栏插槽（plugin_admission → plugin_slot_activate）", () => {
  const admissionWithSlot = {
    enabledPluginIds: ["com.example.alpha"],
    admittedPluginIds: ["com.example.alpha"],
    grants: [{ pluginId: "com.example.alpha", capabilities: ["ui:slot"] }],
    renderers: [],
    slots: [
      {
        pluginId: "com.example.alpha",
        contributionId: "com.example.alpha.stat",
        slot: "statusbar",
        label: "字数统计",
        icon: "info",
      },
    ],
  };

  it("准入快照里的状态栏项出现在状态栏，点击调 plugin_slot_activate", async () => {
    h.pluginAdmission.mockResolvedValue(admissionWithSlot);
    await mountWithDoc();
    const button = await screen.findByRole("button", { name: "字数统计" });
    fireEvent.click(button);
    await waitFor(() =>
      expect(h.pluginSlotActivate).toHaveBeenCalledWith({
        pluginId: "com.example.alpha",
        contributionId: "com.example.alpha.stat",
      }),
    );
  });

  it("未授 ui:slot 的插槽不出现（筛选在呈现面，内核另会现场复核）", async () => {
    h.pluginAdmission.mockResolvedValue({
      ...admissionWithSlot,
      grants: [{ pluginId: "com.example.alpha", capabilities: ["fs-read"] }],
    });
    await mountWithDoc();
    await waitFor(() => expect(h.pluginAdmission).toHaveBeenCalled());
    expect(screen.queryByRole("button", { name: "字数统计" })).toBeNull();
  });

  it("激活失败显示错误 toast", async () => {
    h.pluginAdmission.mockResolvedValue(admissionWithSlot);
    h.pluginSlotActivate.mockRejectedValueOnce({ code: "SLOT_ACTIVATE_TIMEOUT", message: "插件超时" });
    await mountWithDoc();
    fireEvent.click(await screen.findByRole("button", { name: "字数统计" }));
    expect(await screen.findByText("插件超时")).toBeTruthy();
  });
});

describe("App 粘贴图片接线（v0.15.0 阶段 3）", () => {
  const PNG_BYTES = [0x89, 0x50, 0x4e, 0x47];

  function pngPasteEvent(): ClipboardEvent {
    const file = new File([new Uint8Array(PNG_BYTES)], "shot.png", { type: "image/png" });
    const data = {
      files: [file],
      items: [{ kind: "file", type: "image/png", getAsFile: () => file }],
      getData: () => "",
    };
    const ev = new Event("paste", { bubbles: true, cancelable: true });
    Object.defineProperty(ev, "clipboardData", { value: data });
    return ev as unknown as ClipboardEvent;
  }

  async function editorView(): Promise<EditorView> {
    const dom = document.querySelector<HTMLElement>(".cm-editor");
    const view = dom ? EditorView.findFromDOM(dom) : null;
    expect(view).toBeTruthy();
    return view!;
  }

  it("剪贴板图片经注入的 saveAsset 落盘后插入标准图片链接", async () => {
    await mountWithDoc();
    const view = await editorView();
    act(() => {
      view.dispatch({ selection: { anchor: view.state.doc.length } });
    });

    view.contentDOM.dispatchEvent(pngPasteEvent());

    await waitFor(() =>
      expect(
        h.executeCommand.mock.calls.some(([id]) => id === "doc.saveAsset"),
      ).toBe(true),
    );
    const call = h.executeCommand.mock.calls.find(([id]) => id === "doc.saveAsset")!;
    expect(call[1]).toEqual({
      doc: "a.md",
      ext: "png",
      data: btoa(String.fromCharCode(...PNG_BYTES)),
    });
    await waitFor(() =>
      expect(view.state.doc.toString()).toBe(
        "hello![图片](assets/1700000000000-abcd1234.png)",
      ),
    );
  });

  it("落盘失败显示错误 toast 且不插入坏链接", async () => {
    h.executeCommand.mockImplementation(async (id: string) => {
      if (id === "doc.saveAsset") throw { code: "IO", message: "磁盘已满" };
      return defaultExecute(id);
    });
    await mountWithDoc();
    const view = await editorView();

    view.contentDOM.dispatchEvent(pngPasteEvent());

    expect(await screen.findByText(/未插入链接/)).toBeTruthy();
    await waitFor(() =>
      expect(
        h.executeCommand.mock.calls.some(([id]) => id === "doc.saveAsset"),
      ).toBe(true),
    );
    expect(view.state.doc.toString()).toBe("hello");
  });
});

describe("首屏扉页与启动自动开库（v0.16.0）", () => {
  function seedRecent(items: Array<{ path: string; name: string; openedAt: number }>) {
    localStorage.setItem("iris.recentVaults", JSON.stringify(items));
  }

  function renderApp() {
    render(<App />);
    return waitFor(() => expect(h.listCommands).toHaveBeenCalled());
  }

  function openVaultCalls() {
    return h.executeCommand.mock.calls.filter(([id]) => id === "app.openVault");
  }

  it("无库时只渲染扉页与裸顶栏，不渲染侧栏/工具列/状态栏，设置入口仍可用", async () => {
    await renderApp();
    expect(document.querySelector("[data-launcher]")).toBeTruthy();
    expect(document.querySelector("#file-sidebar")).toBeNull();
    expect(document.querySelector("[data-chrome-rail]")).toBeNull();
    expect(document.querySelector("[data-chrome-new]")).toBeNull();
    expect(document.querySelector("[data-chrome-settings]")).toBeNull();
    expect(document.querySelector("[data-shell-topbar]")).toBeTruthy();
    expect(screen.queryByRole("tablist")).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "设置" }));
    expect(await screen.findByTestId("settings-panel")).toBeTruthy();
  });

  it("默认开启：启动自动打开最近一条，成功进入工作台且不弹成功 toast", async () => {
    seedRecent([
      { path: "/vaults/latest", name: "Latest", openedAt: 300 },
      { path: "/vaults/older", name: "Older", openedAt: 100 },
    ]);
    await renderApp();
    await waitFor(() => expect(openVaultCalls()).toHaveLength(1));
    expect(openVaultCalls()[0][1]).toEqual({ path: "/vaults/latest" });
    await waitFor(() => expect(document.querySelector("#file-sidebar")).toBeTruthy());
    expect(document.querySelector("[data-launcher]")).toBeNull();
    expect(screen.queryByText(/已打开/)).toBeNull();
  });

  it("自动打开返回 VAULT_NOT_FOUND：停在扉页并给出可操作文案，不泄露路径", async () => {
    seedRecent([{ path: "/vaults/gone", name: "Gone", openedAt: 300 }]);
    h.executeCommand.mockImplementation(async (id: string) => {
      if (id === "app.openVault") {
        throw { code: "VAULT_NOT_FOUND", message: "vault not found: /vaults/gone" };
      }
      return defaultExecute(id);
    });
    await renderApp();
    await waitFor(() => expect(openVaultCalls()).toHaveLength(1));
    const toast = await waitFor(() => {
      const el = document.querySelector<HTMLElement>("[data-toast]");
      expect(el).toBeTruthy();
      return el!;
    });
    expect(toast.textContent).toContain("已不存在或无法访问");
    expect(toast.textContent).toContain("最近打开");
    expect(toast.textContent).not.toContain("/vaults/gone");
    expect(screen.queryByText(/当前库保持不变/)).toBeNull();
    expect(document.querySelector("[data-launcher]")).toBeTruthy();
  });

  it("无库自动打开被取消时静默停在扉页，不出现「当前库保持不变」", async () => {
    seedRecent([{ path: "/vaults/latest", name: "Latest", openedAt: 300 }]);
    h.executeCommand.mockImplementation(async (id: string) => {
      if (id === "app.openVault") throw { code: "CANCELLED", message: "cancelled" };
      return defaultExecute(id);
    });
    await renderApp();
    await waitFor(() => expect(openVaultCalls()).toHaveLength(1));
    await waitFor(() =>
      expect(document.querySelector('[data-nav-lock="idle"]')).toBeTruthy(),
    );
    expect(document.querySelector("[data-toast]")).toBeNull();
    expect(screen.queryByText(/当前库保持不变/)).toBeNull();
    expect(document.querySelector("[data-launcher]")).toBeTruthy();
  });

  it("自动打开失败后锁复位，可再次点击「打开文件夹」", async () => {
    seedRecent([{ path: "/vaults/gone", name: "Gone", openedAt: 300 }]);
    h.open.mockResolvedValue("/vaults/new");
    h.executeCommand.mockImplementation(async (id: string, params?: Record<string, unknown>) => {
      if (id === "app.openVault" && params?.path === "/vaults/gone") {
        throw { code: "VAULT_NOT_FOUND", message: "not found" };
      }
      return defaultExecute(id);
    });
    await renderApp();
    await waitFor(() => expect(openVaultCalls()).toHaveLength(1));
    await waitFor(() =>
      expect(document.querySelector('[data-nav-lock="idle"]')).toBeTruthy(),
    );
    fireEvent.click(screen.getByRole("button", { name: /打开文件夹/ }));
    await waitFor(() => expect(openVaultCalls()).toHaveLength(2));
    expect(h.open).toHaveBeenCalledWith({ directory: true });
    expect(openVaultCalls()[1][1]).toEqual({ path: "/vaults/new" });
    await waitFor(() => expect(document.querySelector("#file-sidebar")).toBeTruthy());
  });

  it("设置中关闭自动开库后持久化，下一次挂载停在扉页且不自动开库", async () => {
    seedRecent([{ path: "/vaults/latest", name: "Latest", openedAt: 300 }]);
    await renderApp();
    await waitFor(() => expect(document.querySelector("#file-sidebar")).toBeTruthy());

    fireEvent.click(screen.getByRole("button", { name: "设置" }));
    const dialog = await screen.findByTestId("settings-panel");
    fireEvent.click(within(dialog).getByRole("button", { name: "文件与库" }));
    const toggle = within(dialog).getByRole("switch", {
      name: "启动时自动打开上次的库",
    });
    expect(toggle.getAttribute("aria-checked")).toBe("true");
    fireEvent.click(toggle);
    await waitFor(() =>
      expect(localStorage.getItem("iris.autoOpenLastVault")).toBe("false"),
    );

    cleanup();
    h.listCommands.mockClear();
    h.executeCommand.mockClear();
    render(<App />);
    await waitFor(() => expect(h.listCommands).toHaveBeenCalled());
    await act(async () => {
      await Promise.resolve();
      await Promise.resolve();
    });
    expect(openVaultCalls()).toHaveLength(0);
    expect(document.querySelector("[data-launcher]")).toBeTruthy();
    expect(document.querySelector("#file-sidebar")).toBeNull();
  });

  it("偏好关闭时即使有最近库也不自动开库", async () => {
    localStorage.setItem("iris.autoOpenLastVault", "false");
    seedRecent([{ path: "/vaults/latest", name: "Latest", openedAt: 300 }]);
    await renderApp();
    await act(async () => {
      await Promise.resolve();
      await Promise.resolve();
    });
    expect(openVaultCalls()).toHaveLength(0);
    expect(document.querySelector("[data-launcher]")).toBeTruthy();
    screen.getByText("Latest");
  });
});

describe("设置「文件与库」页签（v0.16.2）", () => {
  const RECENT = [
    { path: "/Users/demo/Documents/研究笔记", name: "研究笔记", openedAt: 300 },
    { path: "/Users/demo/Documents/长文草稿", name: "长文草稿", openedAt: 100 },
  ];

  function seedRecent(items: Array<{ path: string; name: string; openedAt: number }>) {
    localStorage.setItem("iris.recentVaults", JSON.stringify(items));
  }

  function openFilesTab(dialog: HTMLElement) {
    fireEvent.click(within(dialog).getByRole("button", { name: "文件与库" }));
  }

  it("清空全部（确认后）使扉页最近列表为空并落盘", async () => {
    localStorage.setItem("iris.autoOpenLastVault", "false");
    seedRecent(RECENT);
    h.confirm.mockResolvedValue(true);
    render(<App />);
    await waitFor(() => expect(h.listCommands).toHaveBeenCalled());
    expect(document.querySelectorAll("[data-launcher-recent]").length).toBe(2);

    fireEvent.click(screen.getByRole("button", { name: "设置" }));
    const dialog = await screen.findByTestId("settings-panel");
    openFilesTab(dialog);
    fireEvent.click(within(dialog).getByRole("button", { name: "清空全部" }));
    await waitFor(() =>
      expect(localStorage.getItem("iris.recentVaults")).toBe("[]"),
    );
    expect(document.querySelectorAll("[data-launcher-recent]").length).toBe(0);
    expect(h.confirm).toHaveBeenCalledWith(
      expect.stringContaining("清空最近打开列表"),
      expect.objectContaining({ title: "Iris", okLabel: "清空" }),
    );
  });

  it("清空全部取消时最近列表保持不变", async () => {
    localStorage.setItem("iris.autoOpenLastVault", "false");
    seedRecent(RECENT);
    h.confirm.mockResolvedValue(false);
    render(<App />);
    await waitFor(() => expect(h.listCommands).toHaveBeenCalled());
    fireEvent.click(screen.getByRole("button", { name: "设置" }));
    const dialog = await screen.findByTestId("settings-panel");
    openFilesTab(dialog);
    fireEvent.click(within(dialog).getByRole("button", { name: "清空全部" }));
    await waitFor(() => expect(h.confirm).toHaveBeenCalled());
    expect(
      JSON.parse(localStorage.getItem("iris.recentVaults") ?? "[]") as unknown[],
    ).toHaveLength(2);
  });

  it("清空全部以确认后的当前存储为准（确认期间新增的最近库一并清除）", async () => {
    localStorage.setItem("iris.autoOpenLastVault", "false");
    seedRecent(RECENT);
    let resolveConfirm: (value: boolean) => void = () => {};
    h.confirm.mockImplementation(
      () =>
        new Promise<boolean>((resolve) => {
          resolveConfirm = resolve;
        }),
    );
    render(<App />);
    await waitFor(() => expect(h.listCommands).toHaveBeenCalled());
    fireEvent.click(screen.getByRole("button", { name: "设置" }));
    const dialog = await screen.findByTestId("settings-panel");
    openFilesTab(dialog);
    fireEvent.click(within(dialog).getByRole("button", { name: "清空全部" }));
    await waitFor(() => expect(h.confirm).toHaveBeenCalled());
    // 确认期间模拟另一条最近库写入（如启动自动开库的 rememberVault）。
    seedRecent([
      ...RECENT,
      { path: "/vaults/auto", name: "Auto", openedAt: 500 },
    ]);
    await act(async () => {
      resolveConfirm(true);
    });
    await waitFor(() =>
      expect(localStorage.getItem("iris.recentVaults")).toBe("[]"),
    );
    expect(document.querySelectorAll("[data-launcher-recent]").length).toBe(0);
  });

  it("恢复默认布局宽度后 iris.sidebarWidth / iris.panelWidth 写回默认值", async () => {
    localStorage.setItem("iris.sidebarWidth", "400");
    localStorage.setItem("iris.panelWidth", "380");
    seedRecent([{ path: "/vaults/latest", name: "Latest", openedAt: 300 }]);
    render(<App />);
    await waitFor(() => expect(document.querySelector("#file-sidebar")).toBeTruthy());
    fireEvent.click(screen.getByRole("button", { name: "设置" }));
    const dialog = await screen.findByTestId("settings-panel");
    openFilesTab(dialog);
    expect(within(dialog).getByTestId("sidebar-width-value").textContent).toBe(
      "400 px",
    );
    expect(within(dialog).getByTestId("panel-width-value").textContent).toBe(
      "380 px",
    );
    fireEvent.click(within(dialog).getByRole("button", { name: "恢复默认" }));
    await waitFor(() => {
      expect(localStorage.getItem("iris.sidebarWidth")).toBe("272");
      expect(localStorage.getItem("iris.panelWidth")).toBe("264");
    });
    expect(within(dialog).getByTestId("sidebar-width-value").textContent).toBe(
      "272 px",
    );
    expect(within(dialog).getByTestId("panel-width-value").textContent).toBe(
      "264 px",
    );
  });
});

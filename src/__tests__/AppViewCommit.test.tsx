/**
 * App 级集成测试（v0.4.1）：**只 mock 传输层**（`@tauri-apps/api/core` 的 invoke、
 * event、window、dialog、appMenu），`src/ipc/commands.ts` 与 App 全部走真实实现。
 *
 * 为什么需要它：v0.4.0 的 `App.test.tsx` 把 `../ipc/commands` 整体 mock 掉，
 * 因此「视图单元格提交后 attachDoc 把视图切走」这一 P0 在 55 个集成测试下全绿。
 * 本文件覆盖真实 IPC 接缝：单元格提交后必须仍停留在视图，且不得开新标签。
 */
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";

const h = vi.hoisted(() => ({
  invoke: vi.fn(),
  listen: vi.fn(),
  open: vi.fn(),
  confirm: vi.fn(),
  close: vi.fn(),
  onCloseRequested: vi.fn(),
  installAppMenu: vi.fn(async () => undefined),
  eventHandlers: new Map<string, (payload: unknown) => void>(),
}));

// v0.12.18 B7a：`src/ipc/commands.ts` 现在也从 core 取 `convertFileSrc`（toAssetSrc 封装），
// 只 mock `invoke` 会让命名导入失败。
vi.mock("@tauri-apps/api/core", () => ({
  invoke: h.invoke,
  convertFileSrc: (p: string) => `asset://localhost/${p}`,
}));
vi.mock("@tauri-apps/api/event", () => ({
  listen: (name: string, handler: (e: { payload: unknown }) => void) => {
    h.eventHandlers.set(name, (payload) => handler({ payload }));
    return Promise.resolve(() => h.eventHandlers.delete(name));
  },
}));
vi.mock("@tauri-apps/api/window", () => ({
  getCurrentWindow: () => ({
    close: h.close,
    // Tauri 的 onCloseRequested 返回 Promise<UnlistenFn>；返回 undefined 会让
    // App 的清理函数 `unlisten.then(...)` 抛错。
    onCloseRequested: (handler: unknown) => {
      h.onCloseRequested(handler);
      return Promise.resolve(() => {});
    },
    // Windows 自绘标题栏（ADR-0026）
    minimize: () => Promise.resolve(),
    toggleMaximize: () => Promise.resolve(),
    isMaximized: () => Promise.resolve(false),
    onResized: () => Promise.resolve(() => {}),
  }),
}));
vi.mock("@tauri-apps/plugin-dialog", () => ({
  open: h.open,
  confirm: h.confirm,
}));
vi.mock("../shell/appMenu", () => ({ installAppMenu: h.installAppMenu }));

import App from "../App";

const VAULT = "/tmp/iris-app-view-commit";

const VIEW_PATH = "文献库.md";
const ROW_PATH = "lit-000.md";

const VIEW_TEXT = [
  "---",
  "type: view",
  "name: 文献库",
  "layout: table",
  "folder: library/",
  "---",
  "```iris",
  'where: type = "source"',
  "columns: [title, rating]",
  "```",
  "",
].join("\n");

const ROW_TEXT = [
  "---",
  "type: source",
  "title: 注意力机制",
  "rating: 5",
  "---",
  "正文。",
  "",
].join("\n");

const DOCS: Record<string, string> = {
  [VIEW_PATH]: VIEW_TEXT,
  [ROW_PATH]: ROW_TEXT,
};

const TYPES = {
  dialect: 1,
  types: {
    source: {
      properties: {
        title: { type: "text", label: "标题" },
        rating: { type: "number", label: "评分" },
      },
      property_order: ["title", "rating"],
    },
  },
  warnings: [],
};

const VIEW_QUERY = {
  name: "文献库",
  layout: "table" as const,
  group: null,
  folder: "library/",
  row_type: "source",
  columns: ["title", "rating"],
  rows: [
    {
      path: ROW_PATH,
      fields: { title: "注意力机制", rating: 5, type: "source" },
    },
  ],
  errors: [],
  warnings: [],
  truncated: false,
};

/** 记录 property.set 的调用参数，供断言「写的是行笔记、且未触发导航」。 */
let propertySetCalls: Array<Record<string, unknown>> = [];

function router(name: string, args: Record<string, unknown>): unknown {
  switch (name) {
    case "command_list":
      return [
        {
          id: "app.openVault",
          title: "打开文件夹",
          description: "",
          visibility: "internal",
          milestone: "M0",
          shortcut: null,
          when: null,
          params: [],
          cancelable: false, long_running: false,
        },
        {
          id: "view.addRow",
          title: "新建行",
          description: "",
          visibility: "public",
          milestone: "M2 S5",
          shortcut: null,
          when: null,
          params: [{ name: "viewPath", type_name: "string", required: true }],
          cancelable: false, long_running: false,
        },
      ];
    case "command_execute": {
      const request = args.request as { id: string; params: Record<string, unknown> };
      if (request.id === "app.openVault") {
        return {
          ok: true,
          value: {
            root: VAULT,
            name: "iris-app-view-commit",
            docs: [{ rel_path: VIEW_PATH, title: "文献库" }, { rel_path: ROW_PATH, title: "注意力机制" }],
            warnings: [],
          },
        };
      }
      if (request.id === "app.about") {
        return { ok: true, value: { name: "Iris", version: "0.4.1", build: "test", platform: "macOS" } };
      }
      if (request.id === "property.set") {
        propertySetCalls.push(request.params);
        return { ok: true, value: { hash: "h-after", key: request.params.key, value: request.params.value } };
      }
      if (request.id === "view.addRow") {
        return { ok: true, value: { rel_path: "library/未命名-1.md", hash: "h-row", visible: true } };
      }
      return { ok: true, value: {} };
    }
    case "doc_read": {
      const rel = args.relPath as string;
      const text = DOCS[rel] ?? "";
      return { text, hash: `hash-${rel}`, mtime_ms: 1 };
    }
    case "doc_list":
      return [
        { rel_path: VIEW_PATH, title: "文献库" },
        { rel_path: ROW_PATH, title: "注意力机制" },
      ];
    case "file_list":
      return {
        entries: [
          { rel_path: VIEW_PATH, kind: "md", size: 1, mtime_ms: 1, tags: [] },
          { rel_path: ROW_PATH, kind: "md", size: 1, mtime_ms: 1, tags: [] },
        ],
        folders: ["library"],
        warnings: [],
      };
    case "views_list":
      return [{ path: VIEW_PATH, name: "文献库", layout: "table" }];
    case "view_query":
      return VIEW_QUERY;
    case "view_state_get":
      return { version: 1, views: {} };
    case "types_get":
      return TYPES;
    case "index_status":
      return {
        state: "ready",
        done: 0,
        total: 0,
        docs: 2,
        blocks: 2,
        parse_errors: 0,
        verified_docs: 0,
        verify_partial: false,
      };
    case "index_errors":
      return [];
    case "plugin_admission":
      return {
        enabledPluginIds: [],
        admittedPluginIds: [],
        grants: [],
        renderers: [],
        slots: [],
      };
    case "plugin_slot_activate":
      return null;
    case "properties_get":
      return { doc: ROW_PATH, type: "source", properties: [], warnings: [] };
    case "test_config":
      return { hook: false };
    case "test_marker":
      return null;
    default:
      return null;
  }
}

beforeEach(() => {
  propertySetCalls = [];
  h.eventHandlers.clear();
  h.invoke.mockReset();
  h.invoke.mockImplementation(async (name: string, args: Record<string, unknown>) =>
    router(name, args ?? {}),
  );
  h.open.mockReset();
  h.open.mockResolvedValue(VAULT);
  h.confirm.mockReset();
  h.confirm.mockResolvedValue(true);
  h.close.mockReset();
  h.onCloseRequested.mockReset();
});

afterEach(() => {
  cleanup();
});

/** 打开 vault 并进入视图笔记。 */
async function mountOnView(): Promise<void> {
  render(<App />);
  await waitFor(() => expect(h.invoke).toHaveBeenCalled());
  fireEvent.keyDown(window, { key: "o", metaKey: true });
  // 视图收纳在侧栏「数据库」分区，标题为 `名称（layout）`
  const entry = await screen.findByTitle("文献库（table）", {}, { timeout: 3000 });
  fireEvent.click(entry);
  await screen.findByRole("table", {}, { timeout: 3000 });
}

describe("App 视图写回（真实 IPC 接缝）", () => {
  it("单元格提交后仍停留在视图，不开新标签、不切到行笔记", async () => {
    await mountOnView();

    // 点 rating 单元格 → 进编辑
    fireEvent.click(screen.getByText("5"));
    const input = await screen.findByRole("spinbutton");
    fireEvent.change(input, { target: { value: "3" } });
    fireEvent.blur(input);

    await waitFor(() => expect(propertySetCalls.length).toBe(1));
    expect(propertySetCalls[0]).toMatchObject({
      doc: ROW_PATH,
      key: "rating",
      value: 3,
    });

    // P0 回归断言：仍渲染视图表格，没有编辑器、没有行笔记标签。
    await waitFor(() => expect(screen.queryByRole("table")).not.toBeNull());
    expect(document.querySelector(".cm-editor")).toBeNull();
    // 只应有视图一个标签；行笔记不得被打开成标签（P0 回归断言）
    const tabPaths = Array.from(document.querySelectorAll("[data-tab-path]")).map((el) =>
      el.getAttribute("data-tab-path"),
    );
    expect(tabPaths).toEqual([VIEW_PATH]);
  });

  it("写回后提供单步撤销提示（spec §3.3）", async () => {
    await mountOnView();
    fireEvent.click(screen.getByText("5"));
    const input = await screen.findByRole("spinbutton");
    fireEvent.change(input, { target: { value: "4" } });
    fireEvent.blur(input);

    const undo = await screen.findByRole("button", { name: "撤销" }, { timeout: 3000 });
    fireEvent.click(undo);
    await waitFor(() => expect(propertySetCalls.length).toBe(2));
    // 撤销写回的是写前值
    expect(propertySetCalls[1]).toMatchObject({ doc: ROW_PATH, key: "rating", value: 5 });
  });
});

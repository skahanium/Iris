import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import {
  SettingsPanel,
  buildSettingsSearchItems,
  type IndexTaskState,
} from "../SettingsPanel";
import { DEFAULT_APPEARANCE } from "../appearance";
import { shortcutLabel } from "../shortcutLabel";
import type { CommandDescriptor } from "../../ipc/bindings/CommandDescriptor";
import type { IndexStatus } from "../../ipc/bindings/IndexStatus";
import type { PluginListEntry } from "../../ipc/bindings/PluginListEntry";
import type { TypesSnapshot } from "../../ipc/bindings/TypesSnapshot";

afterEach(cleanup);

function renderPanel(overrides: Partial<Parameters<typeof SettingsPanel>[0]> = {}) {
  const props = {
    open: true,
    prefs: DEFAULT_APPEARANCE,
    version: "0.4.0",
    build: "debug",
    platform: "macos-aarch64",
    error: null as string | null,
    onChange: vi.fn(),
    onClose: vi.fn(),
    onMarker: vi.fn(),
    ...overrides,
  };
  render(<SettingsPanel {...props} />);
  return props;
}

describe("SettingsPanel", () => {
  it("外观五项可达：主题色块、字号滑杆、栏宽滑杆、章节编号开关", async () => {
    const props = renderPanel();
    const dialog = screen.getByTestId("settings-panel");
    within(dialog).getByRole("heading", { name: "外观" });
    within(dialog).getByRole("button", { name: "浅色" });
    within(dialog).getByRole("button", { name: "深色" });
    expect(within(dialog).getByTestId("font-size-value").textContent).toBe(
      "17 px",
    );
    expect(within(dialog).getByTestId("content-width-value").textContent).toBe(
      "68 字",
    );
    // v0.8.0：第五项章节编号开关（默认关）
    const numbering = within(dialog).getByRole("switch", { name: "章节编号" });
    expect(numbering.getAttribute("aria-checked")).toBe("false");
    // v0.9.0：不再把「某项暂不可调」写进界面（未完成的功能不开空位）
    expect(within(dialog).queryByText(/暂不可调/)).toBeNull();
    expect(within(dialog).queryByText(/M4/)).toBeNull();
    within(dialog).getByRole("slider", { name: "正文字号" });
    within(dialog).getByRole("slider", { name: "正文栏宽" });
    await waitFor(() => {
      const marker = props.onMarker as ReturnType<typeof vi.fn>;
      const call = marker.mock.calls.find(
        (c: unknown[]) => c[0] === "settings_geometry",
      );
      expect(call).toBeDefined();
      const data = call![1] as {
        tab: string;
        viewport: { w: number; h: number };
        panel: { x: number; y: number; w: number; h: number } | null;
        controls: { key: string }[];
      };
      expect(data.tab).toBe("appearance");
      expect(data.viewport.w).toBeGreaterThan(0);
      expect(data.panel).not.toBeNull();
      // C7 修复：断言 controls 非空（此前 expect.any(Array) 匹配空数组，断言空转）
      expect(data.controls.length).toBeGreaterThan(0);
    });
  });

  it("切换页签后几何 marker 以新 tab 再次触发", async () => {
    const props = renderPanel();
    fireEvent.click(screen.getByRole("button", { name: "文件与库" }));
    await waitFor(() => {
      const marker = props.onMarker as ReturnType<typeof vi.fn>;
      const calls = marker.mock.calls.filter(
        (c: unknown[]) => c[0] === "settings_geometry",
      );
      expect(
        calls.some((c: unknown[]) => (c[1] as { tab: string }).tab === "files"),
      ).toBe(true);
    });
  });

  it("外观页只按 主题 / 正文排版 两组（启动已迁入「文件与库」）", () => {
    renderPanel();
    const dialog = screen.getByTestId("settings-panel");
    const groups = Array.from(
      dialog.querySelectorAll<HTMLElement>("[data-settings-group]"),
    );
    expect(groups.map((el) => el.dataset.settingsGroup)).toEqual([
      "theme",
      "typography",
    ]);
    within(groups[0]).getByText("主题");
    within(groups[1]).getByText("正文排版");
    expect(
      dialog.querySelector('[data-settings-group="startup"]'),
    ).toBeNull();
  });

  it("正文排版六项在同一分组，按字号、栏宽、字体、强调色、段首缩进、章节编号排列", () => {
    renderPanel();
    const dialog = screen.getByTestId("settings-panel");
    const typography = dialog.querySelector<HTMLElement>(
      '[data-settings-group="typography"]',
    );
    expect(typography).not.toBeNull();
    const keys = Array.from(
      typography!.querySelectorAll<HTMLElement>("[data-settings-control]"),
    ).map((el) => el.dataset.settingsControl);
    expect(keys).toEqual([
      "font-size",
      "content-width",
      "font-prose",
      "accent-color",
      "accent-color-reset",
      "paragraph-indent",
      "heading-numbering",
    ]);
    // 启动开关已迁出外观页
    expect(
      dialog.querySelector('[data-settings-control="auto-open-last-vault"]'),
    ).toBeNull();
  });

  it("既有 data-settings-control 键保持不变，并新增 settings-search", () => {
    renderPanel();
    const dialog = screen.getByTestId("settings-panel");
    const keys = Array.from(
      dialog.querySelectorAll<HTMLElement>("[data-settings-control]"),
    )
      .map((el) => el.dataset.settingsControl)
      .sort();
    expect(keys).toEqual([
      "accent-color",
      "accent-color-reset",
      "content-width",
      "font-prose",
      "font-size",
      "heading-numbering",
      "nav-about",
      "nav-appearance",
      "nav-commands",
      "nav-files",
      "nav-index",
      "nav-plugins",
      "paragraph-indent",
      "settings-search",
      "theme-dark",
      "theme-light",
      "theme-system",
    ]);
  });

  it("改主题/字号/栏宽只提交补丁", () => {
    const props = renderPanel();
    fireEvent.click(screen.getByRole("button", { name: "深色" }));
    expect(props.onChange).toHaveBeenLastCalledWith({ theme: "dark" });
    fireEvent.change(screen.getByRole("slider", { name: "正文字号" }), {
      target: { value: "18" },
    });
    expect(props.onChange).toHaveBeenLastCalledWith({ fontSize: 18 });
    fireEvent.change(screen.getByRole("slider", { name: "正文栏宽" }), {
      target: { value: "70" },
    });
    expect(props.onChange).toHaveBeenLastCalledWith({ contentWidth: 70 });
    fireEvent.click(screen.getByRole("switch", { name: "章节编号" }));
    expect(props.onChange).toHaveBeenLastCalledWith({ headingNumbering: true });
    expect(props.onMarker).toHaveBeenCalledWith("settings_heading_numbering", {
      headingNumbering: true,
    });
  });

  it("强调色「恢复默认」清空自定义值并回落默认", () => {
    const props = renderPanel({
      prefs: { ...DEFAULT_APPEARANCE, accentColor: "#123456" },
    });
    const reset = screen.getByRole("button", {
      name: "恢复默认强调色",
    }) as HTMLButtonElement;
    expect(reset.disabled).toBe(false);
    fireEvent.click(reset);
    expect(props.onChange).toHaveBeenLastCalledWith({ accentColor: "" });
    expect(props.onMarker).toHaveBeenCalledWith("settings_accent_color", {
      accentColor: "",
    });
  });

  it("强调色未自定义时「恢复默认」禁用（不留点了没反应的死控件）", () => {
    renderPanel();
    expect(
      (
        screen.getByRole("button", {
          name: "恢复默认强调色",
        }) as HTMLButtonElement
      ).disabled,
    ).toBe(true);
  });

  it("滑杆取值范围由契约常量约束", () => {
    renderPanel();
    const font = screen.getByRole("slider", { name: "正文字号" });
    const width = screen.getByRole("slider", { name: "正文栏宽" });
    expect(font.getAttribute("min")).toBe("15");
    expect(font.getAttribute("max")).toBe("21");
    expect(width.getAttribute("min")).toBe("48");
    expect(width.getAttribute("max")).toBe("96");
  });

  it("关于与诊断：版本/构建 + 四类只读诊断信息", () => {
    const plugins: PluginListEntry[] = [
      {
        pluginId: "com.example.a",
        enabled: true,
        admitted: true,
        declared: [],
        granted: [],
        effective: [],
        refusal: null,
      },
      {
        pluginId: "com.example.b",
        enabled: true,
        admitted: false,
        declared: [],
        granted: [],
        effective: [],
        refusal: "manifest 缺失",
      },
    ];
    renderPanel({
      hasVault: true,
      vaultName: "研究笔记",
      vaultDocCount: 7,
      pluginsLoaded: true,
      plugins,
      safeMode: { active: false, nextLaunch: true },
      uiPrefCount: 5,
    });
    fireEvent.click(screen.getByRole("button", { name: "关于与诊断" }));
    screen.getByRole("heading", { name: "关于与诊断" });
    expect(screen.getByTestId("about-version").textContent).toBe("0.4.0");
    expect(screen.getByTestId("about-build").textContent).toBe(
      "debug · macos-aarch64",
    );
    expect(screen.getByTestId("about-vault").textContent).toBe(
      "研究笔记 · 7 篇文档",
    );
    expect(screen.getByTestId("about-plugins").textContent).toBe(
      "已发现 2 个 · 已准入 1 个",
    );
    expect(screen.getByTestId("about-safe-mode").textContent).toBe(
      "未启用 · 下次启动仍启用",
    );
    expect(screen.getByTestId("about-ui-prefs").textContent).toBe("5 项");
    // 应用与诊断信息只读：没有输入、滑杆或开关；清除动作是唯一显式按钮。
    expect(screen.queryByRole("slider")).toBeNull();
    expect(screen.queryByRole("textbox")).toBeNull();
    expect(screen.queryByRole("switch")).toBeNull();
    expect(screen.queryByRole("button", { name: "深色" })).toBeNull();
  });

  it("关于与诊断：无库显示未打开库；读取中 / 失败 / 不可读都有显式文案", () => {
    renderPanel({
      hasVault: false,
      pluginsLoaded: false,
      safeMode: null,
      uiPrefCount: null,
    });
    fireEvent.click(screen.getByRole("button", { name: "关于与诊断" }));
    expect(screen.getByTestId("about-vault").textContent).toBe("未打开库");
    expect(screen.getByTestId("about-plugins").textContent).toBe("未打开库");
    expect(screen.getByTestId("about-safe-mode").textContent).toBe("正在读取…");
    expect(screen.getByTestId("about-ui-prefs").textContent).toBe("无法读取");
    expect(
      (
        screen.getByRole("button", {
          name: "清除界面偏好并重载",
        }) as HTMLButtonElement
      ).disabled,
    ).toBe(true);
    cleanup();

    renderPanel({
      hasVault: true,
      pluginsLoaded: false,
      safeMode: { active: true, nextLaunch: false },
      uiPrefCount: 0,
    });
    fireEvent.click(screen.getByRole("button", { name: "关于与诊断" }));
    expect(screen.getByTestId("about-plugins").textContent).toBe("正在读取…");
    expect(screen.getByTestId("about-safe-mode").textContent).toBe(
      "生效中 · 下次启动正常",
    );
    expect(screen.getByTestId("about-ui-prefs").textContent).toBe("0 项");
    cleanup();

    renderPanel({
      hasVault: true,
      pluginsLoaded: true,
      pluginsError: "读取插件列表失败",
    });
    fireEvent.click(screen.getByRole("button", { name: "关于与诊断" }));
    expect(screen.getByTestId("about-plugins").textContent).toBe("读取失败");
  });

  it("清除界面偏好按钮只调注入回调（确认、冲刷保存与重载在 App）", () => {
    const onClearUiPrefs = vi.fn();
    renderPanel({ hasVault: true, onClearUiPrefs });
    fireEvent.click(screen.getByRole("button", { name: "关于与诊断" }));
    const button = screen.getByRole("button", { name: "清除界面偏好并重载" });
    expect(button.getAttribute("data-settings-control")).toBe("clear-ui-prefs");
    fireEvent.click(button);
    expect(onClearUiPrefs).toHaveBeenCalledTimes(1);
    screen.getByText(/不修改库与文档/);
  });

  it("偏好错误以 alert 显示", () => {
    renderPanel({ error: "设置未能保存，已恢复默认设置" });
    expect(screen.getByRole("alert").textContent).toContain("设置未能保存");
  });

  it("Esc 关闭浮层", () => {
    const props = renderPanel();
    fireEvent.keyDown(document, { key: "Escape" });
    expect(props.onClose).toHaveBeenCalledTimes(1);
  });
});

// —— v0.16.2：「文件与库」页签（布局 / 最近打开 / 启动）——
const RECENT = [
  {
    path: "/Users/demo/Documents/研究笔记",
    name: "研究笔记",
    openedAt: new Date(2026, 0, 1, 8, 30).getTime(),
  },
  {
    path: "/Users/demo/Documents/长文草稿",
    name: "长文草稿",
    openedAt: new Date(2025, 11, 31, 18, 0).getTime(),
  },
];

describe("SettingsPanel 文件与库页签（v0.16.2）", () => {
  function openFilesTab(overrides: Partial<Parameters<typeof SettingsPanel>[0]> = {}) {
    const props = renderPanel(overrides);
    fireEvent.click(screen.getByRole("button", { name: "文件与库" }));
    return props;
  }

  it("无库：布局段整段不渲染，最近空态与启动开关仍在，没有死控件", () => {
    openFilesTab({ hasVault: false, recentVaults: [] });
    const dialog = screen.getByTestId("settings-panel");
    expect(dialog.querySelector('[data-settings-group="layout"]')).toBeNull();
    expect(dialog.querySelector('[data-settings-control="layout-reset"]')).toBeNull();
    within(dialog).getByText("还没有最近打开的库。打开库后会出现在这里。");
    expect(dialog.querySelector('[data-settings-control="recent-clear-all"]')).toBeNull();
    expect(dialog.querySelector('[data-settings-control="auto-open-last-vault"]')).not.toBeNull();
  });

  it("有库无最近：四组顺序为 布局 / 最近打开 / 启动 / 类型注册表，宽度只读且恢复默认走注入回调", () => {
    const onResetLayout = vi.fn();
    openFilesTab({
      hasVault: true,
      sidebarWidth: 320,
      panelWidth: 300,
      recentVaults: [],
      onResetLayout,
    });
    const dialog = screen.getByTestId("settings-panel");
    const groups = Array.from(
      dialog.querySelectorAll<HTMLElement>("[data-settings-group]"),
    );
    expect(groups.map((el) => el.dataset.settingsGroup)).toEqual([
      "layout",
      "recent",
      "startup",
      "type-registry",
    ]);
    expect(within(dialog).getByTestId("sidebar-width-value").textContent).toBe(
      "320 px",
    );
    expect(within(dialog).getByTestId("panel-width-value").textContent).toBe(
      "300 px",
    );
    const reset = dialog.querySelector<HTMLButtonElement>(
      '[data-settings-control="layout-reset"]',
    );
    expect(reset).not.toBeNull();
    fireEvent.click(reset!);
    expect(onResetLayout).toHaveBeenCalledTimes(1);
    within(dialog).getByText("还没有最近打开的库。打开库后会出现在这里。");
    expect(dialog.querySelector('[data-settings-control="recent-clear-all"]')).toBeNull();
  });

  it("有库有最近：名称 + 相对时间且不显示路径；逐条移除走注入回调", () => {
    const now = new Date(2026, 0, 1, 9, 30).getTime();
    const spy = vi.spyOn(Date, "now").mockReturnValue(now);
    try {
      const onRemoveRecent = vi.fn();
      openFilesTab({ hasVault: true, recentVaults: RECENT, onRemoveRecent });
      const dialog = screen.getByTestId("settings-panel");
      within(dialog).getByText("研究笔记");
      within(dialog).getByText("长文草稿");
      within(dialog).getByText("今天");
      within(dialog).getByText("昨天");
      expect(dialog.textContent).not.toContain("/Users/demo/Documents");
      const remove0 = dialog.querySelector<HTMLButtonElement>(
        '[data-settings-control="recent-remove-0"]',
      );
      const remove1 = dialog.querySelector<HTMLButtonElement>(
        '[data-settings-control="recent-remove-1"]',
      );
      expect(remove0).not.toBeNull();
      expect(remove1).not.toBeNull();
      fireEvent.click(remove0!);
      expect(onRemoveRecent).toHaveBeenLastCalledWith(RECENT[0].path);
      fireEvent.click(remove1!);
      expect(onRemoveRecent).toHaveBeenLastCalledWith(RECENT[1].path);
    } finally {
      spy.mockRestore();
    }
  });

  it("清空确认：清空全部只调注入回调（确认弹窗在 App，面板不自弹）", () => {
    const onClearRecent = vi.fn();
    openFilesTab({ hasVault: true, recentVaults: RECENT, onClearRecent });
    const dialog = screen.getByTestId("settings-panel");
    const clear = dialog.querySelector<HTMLButtonElement>(
      '[data-settings-control="recent-clear-all"]',
    );
    expect(clear).not.toBeNull();
    fireEvent.click(clear!);
    expect(onClearRecent).toHaveBeenCalledTimes(1);
  });

  it("启动分组：自动打开上次的库默认开启，切换提交回调与 marker", () => {
    const onAutoOpenLastVaultChange = vi.fn();
    const props = openFilesTab({ onAutoOpenLastVaultChange });
    const dialog = screen.getByTestId("settings-panel");
    within(dialog).getByText("启动");
    const toggle = within(dialog).getByRole("switch", {
      name: "启动时自动打开上次的库",
    });
    expect(toggle.getAttribute("aria-checked")).toBe("true");
    expect(toggle.getAttribute("data-settings-control")).toBe("auto-open-last-vault");
    fireEvent.click(toggle);
    expect(onAutoOpenLastVaultChange).toHaveBeenCalledWith(false);
    expect(props.onMarker).toHaveBeenCalledWith("settings_auto_open_last_vault", {
      value: false,
    });
  });

  it("启动自动开库偏好关闭时开关呈关闭态", () => {
    openFilesTab({ autoOpenLastVault: false });
    const toggle = screen.getByRole("switch", { name: "启动时自动打开上次的库" });
    expect(toggle.getAttribute("aria-checked")).toBe("false");
  });
});

// —— v0.16.7：「文件与库」页签新增类型注册表只读分组 ——
describe("SettingsPanel 类型注册表（v0.16.7）", () => {
  function openFilesTab(overrides: Partial<Parameters<typeof SettingsPanel>[0]> = {}) {
    const props = renderPanel(overrides);
    fireEvent.click(screen.getByRole("button", { name: "文件与库" }));
    return props;
  }

  it("成功态：dialect、类型与属性按 property_order、label 回退、options 与 warnings", () => {
    const snapshot: TypesSnapshot = {
      dialect: 1,
      types: {
        source: {
          properties: {
            title: { type: "text", label: "标题" },
            year: { type: "number" },
            status: {
              type: "select",
              label: "状态",
              options: ["已读", "在读", "待读"],
            },
          },
          // 故意与对象键序（title / year / status）不同：页面必须按 property_order 渲染。
          property_order: ["status", "year", "title"],
        },
      },
      warnings: ["警告一", "警告二"],
    };
    openFilesTab({ hasVault: true, types: snapshot, typesLoaded: true });
    const group = document.querySelector<HTMLElement>(
      '[data-settings-group="type-registry"]',
    )!;
    within(group).getByText("类型注册表");
    expect(within(group).getByTestId("types-dialect").textContent).toBe("1");

    const type = group.querySelector<HTMLElement>(
      '[data-settings-type="source"]',
    )!;
    within(type).getByText("source");
    const rows = Array.from(
      type.querySelectorAll<HTMLElement>("[data-settings-type-prop]"),
    );
    expect(rows.map((el) => el.dataset.settingsTypeProp)).toEqual([
      "status",
      "year",
      "title",
    ]);
    within(rows[0]).getByText("状态");
    within(rows[0]).getByText("status");
    within(rows[0]).getByText("select");
    within(rows[0]).getByText("可选：已读、在读、待读");
    // year 无 label：回退键名，且不重复渲染第二个键名。
    within(rows[1]).getByText("year");
    expect(within(rows[1]).queryByText("year", { selector: "code" })).toBeNull();
    within(rows[1]).getByText("number");
    within(rows[2]).getByText("标题");
    within(rows[2]).getByText("title");
    within(rows[2]).getByText("text");

    const warnings = within(group).getByTestId("types-warnings");
    within(warnings).getByText("警告一");
    within(warnings).getByText("警告二");
    // 只读：不出现任何可操作控件。
    expect(group.querySelectorAll("[data-settings-control]")).toHaveLength(0);
    expect(within(group).queryAllByRole("button")).toHaveLength(0);
    expect(within(group).queryAllByRole("textbox")).toHaveLength(0);
  });

  it("空注册表：dialect 未声明 + 「此库没有类型注册表」说明；不渲染类型与警告区", () => {
    openFilesTab({
      hasVault: true,
      types: { dialect: null, types: {}, warnings: [] },
      typesLoaded: true,
    });
    const group = document.querySelector<HTMLElement>(
      '[data-settings-group="type-registry"]',
    )!;
    expect(within(group).getByTestId("types-dialect").textContent).toBe("未声明");
    expect(within(group).getByTestId("types-empty").textContent).toBe(
      "此库没有类型注册表：iris.yaml 缺失或未声明 types。",
    );
    expect(group.querySelector("[data-settings-type]")).toBeNull();
    expect(within(group).queryByTestId("types-warnings")).toBeNull();
  });

  it("读取中显示正在读取；无库整段不渲染", () => {
    openFilesTab({ hasVault: true, typesLoaded: false });
    let group = document.querySelector<HTMLElement>(
      '[data-settings-group="type-registry"]',
    )!;
    expect(within(group).getByTestId("types-loading").textContent).toBe(
      "正在读取类型注册表…",
    );
    expect(within(group).queryByTestId("types-dialect")).toBeNull();
    cleanup();

    openFilesTab({ hasVault: false, typesLoaded: true });
    group = document.querySelector<HTMLElement>(
      '[data-settings-group="type-registry"]',
    )!;
    expect(group).toBeNull();
  });

  it("失败态：malformed 与普通读取失败分开文案，都不伪装成空注册表", () => {
    openFilesTab({ hasVault: true, typesLoaded: true, typesMalformed: true });
    let group = document.querySelector<HTMLElement>(
      '[data-settings-group="type-registry"]',
    )!;
    const alert = within(group).getByRole("alert");
    expect(alert.textContent).toContain("iris.yaml 无法解析");
    expect(alert.textContent).toContain("类型注册表不可用");
    expect(within(group).queryByTestId("types-empty")).toBeNull();
    expect(group.querySelector("[data-settings-type]")).toBeNull();
    cleanup();

    openFilesTab({
      hasVault: true,
      typesLoaded: true,
      typesError: "IPC 超时",
    });
    group = document.querySelector<HTMLElement>(
      '[data-settings-group="type-registry"]',
    )!;
    expect(within(group).getByRole("alert").textContent).toBe(
      "无法读取类型注册表：IPC 超时",
    );
    expect(within(group).queryByTestId("types-empty")).toBeNull();
  });
});

// —— v0.16.3：「索引与维护」页签（状态 / 维护 / 解析错误）——
const READY_INDEX: IndexStatus = {
  state: "ready",
  done: 0,
  total: 0,
  docs: 42,
  blocks: 0,
  parse_errors: 0,
  verified_docs: 0,
  verify_partial: false,
};

describe("SettingsPanel 索引与维护页签（v0.16.3）", () => {
  function openIndexTab(overrides: Partial<Parameters<typeof SettingsPanel>[0]> = {}) {
    const props = renderPanel(overrides);
    fireEvent.click(screen.getByRole("button", { name: "索引与维护" }));
    return props;
  }

  it("无库：整段不渲染，只留一句提示，没有死控件", () => {
    openIndexTab({ hasVault: false });
    const dialog = screen.getByTestId("settings-panel");
    within(dialog).getByText("打开 vault 后可查看索引状态。");
    expect(dialog.querySelector('[data-settings-group="index-status"]')).toBeNull();
    expect(dialog.querySelector('[data-settings-control="index-rebuild"]')).toBeNull();
    expect(dialog.querySelector('[data-settings-control="index-verify"]')).toBeNull();
    expect(dialog.querySelector('[data-settings-group="parse-errors"]')).toBeNull();
  });

  it("有库：状态与已索引文档数只读展示，两个入口只调注入回调", () => {
    const onStartIndexTask = vi.fn();
    openIndexTab({
      hasVault: true,
      indexInfo: READY_INDEX,
      parseErrors: [],
      onStartIndexTask,
    });
    const dialog = screen.getByTestId("settings-panel");
    expect(within(dialog).getByTestId("index-state-value").textContent).toBe(
      "索引完成",
    );
    expect(within(dialog).getByTestId("index-docs-value").textContent).toBe(
      "42 篇",
    );
    const rebuild = dialog.querySelector<HTMLButtonElement>(
      '[data-settings-control="index-rebuild"]',
    );
    const verify = dialog.querySelector<HTMLButtonElement>(
      '[data-settings-control="index-verify"]',
    );
    expect(rebuild).not.toBeNull();
    expect(verify).not.toBeNull();
    expect(rebuild!.disabled).toBe(false);
    expect(verify!.disabled).toBe(false);
    fireEvent.click(rebuild!);
    expect(onStartIndexTask).toHaveBeenLastCalledWith("index.rebuild");
    fireEvent.click(verify!);
    expect(onStartIndexTask).toHaveBeenLastCalledWith("index.verify");
    expect(dialog.querySelector('[data-settings-group="parse-errors"]')).toBeNull();
  });

  it("索引中 / 不可用（带原因）/ 读取中三态文案", () => {
    openIndexTab({
      hasVault: true,
      indexInfo: { ...READY_INDEX, state: "indexing", done: 3, total: 10 },
    });
    expect(screen.getByTestId("index-state-value").textContent).toBe("索引中 3/10");
    cleanup();

    openIndexTab({
      hasVault: true,
      indexInfo: {
        ...READY_INDEX,
        state: "unavailable",
        reason: "索引目录不可写",
      },
    });
    expect(screen.getByTestId("index-state-value").textContent).toBe("索引不可用");
    screen.getByText("原因：索引目录不可写");
    cleanup();

    openIndexTab({ hasVault: true, indexInfo: null });
    expect(screen.getByTestId("index-state-value").textContent).toBe(
      "正在读取索引状态…",
    );
    expect(screen.getByTestId("index-docs-value").textContent).toBe("—");
  });

  it("longTask 存在时显示进度与取消，两个入口同时置灰禁用", () => {
    const onCancelIndexTask = vi.fn();
    const onStartIndexTask = vi.fn();
    openIndexTab({
      hasVault: true,
      indexInfo: READY_INDEX,
      longTask: {
        id: "index.rebuild",
        label: "全量重建索引",
        runId: "r1",
        done: 3,
        total: 10,
        cancelling: false,
      },
      onStartIndexTask,
      onCancelIndexTask,
    });
    const dialog = screen.getByTestId("settings-panel");
    expect(
      dialog.querySelector<HTMLButtonElement>('[data-settings-control="index-rebuild"]')!
        .disabled,
    ).toBe(true);
    expect(
      dialog.querySelector<HTMLButtonElement>('[data-settings-control="index-verify"]')!
        .disabled,
    ).toBe(true);
    within(dialog).getByText("进度 3/10 · 关闭设置面板不会中止任务");
    const cancel = dialog.querySelector<HTMLButtonElement>(
      '[data-settings-control="index-task-cancel"]',
    );
    expect(cancel).not.toBeNull();
    expect(cancel!.disabled).toBe(false);
    fireEvent.click(cancel!);
    expect(onCancelIndexTask).toHaveBeenCalledTimes(1);
    expect(onStartIndexTask).not.toHaveBeenCalled();
  });

  it("取消中：取消按钮禁用并显示「正在取消…」；无进度时显示「正在准备…」", () => {
    openIndexTab({
      hasVault: true,
      indexInfo: READY_INDEX,
      longTask: {
        id: "index.verify",
        label: "全量校验索引与文件一致",
        runId: "r2",
        done: 0,
        total: 0,
        cancelling: true,
      },
    });
    const dialog = screen.getByTestId("settings-panel");
    const cancel = dialog.querySelector<HTMLButtonElement>(
      '[data-settings-control="index-task-cancel"]',
    );
    expect(cancel!.disabled).toBe(true);
    expect(cancel!.textContent).toBe("正在取消…");
    within(dialog).getByText("正在准备… · 关闭设置面板不会中止任务");
  });

  it("解析错误按清单渲染路径与信息；0 条整段不渲染", () => {
    openIndexTab({
      hasVault: true,
      indexInfo: READY_INDEX,
      parseErrors: [
        { path: "a.md", message: "frontmatter 无法解析" },
        { path: "b.md", message: "坏块" },
      ],
    });
    const dialog = screen.getByTestId("settings-panel");
    const group = dialog.querySelector<HTMLElement>(
      '[data-settings-group="parse-errors"]',
    );
    expect(group).not.toBeNull();
    expect(
      within(group!).getByTestId("parse-error-count").textContent,
    ).toBe("2 条");
    within(group!).getByText("a.md");
    within(group!).getByText("frontmatter 无法解析");
    within(group!).getByText("b.md");
    within(group!).getByText("坏块");
    cleanup();

    openIndexTab({ hasVault: true, indexInfo: READY_INDEX, parseErrors: [] });
    expect(
      document.querySelector('[data-settings-group="parse-errors"]'),
    ).toBeNull();
  });
});

// —— v0.16.5：「命令与快捷键」只读页签（宿主命令按命名空间分组）——
function command(
  overrides: Partial<CommandDescriptor> & Pick<CommandDescriptor, "id">,
): CommandDescriptor {
  return {
    title: overrides.id,
    description: "",
    visibility: "public",
    origin: "host",
    milestone: "里程碑-M0",
    shortcut: null,
    when: null,
    params: [],
    cancelable: false,
    long_running: false,
    ...overrides,
  };
}

const HOST_COMMANDS: CommandDescriptor[] = [
  command({
    id: "app.openVault",
    title: "打开文件夹…",
    description: "选择一个文件夹作为库",
    visibility: "internal",
    shortcut: "Cmd+O",
  }),
  command({ id: "app.about", title: "关于 Iris", description: "版本与构建信息" }),
  command({
    id: "doc.create",
    title: "新建文档",
    description: "新建一篇文档",
    shortcut: "Cmd+N",
  }),
  command({
    id: "doc.save",
    title: "保存",
    description: "保存当前文档",
    visibility: "internal",
    shortcut: "Cmd+S",
  }),
  command({
    id: "index.rebuild",
    title: "重建索引",
    description: "重新扫描全库",
    visibility: "internal",
  }),
  command({
    id: "com.example.chart.decorate",
    title: "插件命令",
    description: "不应出现",
    origin: "plugin",
  }),
];

describe("SettingsPanel 命令与快捷键页签（v0.16.5）", () => {
  function openCommandsTab(commands: CommandDescriptor[] | null) {
    renderPanel({ commands });
    fireEvent.click(screen.getByRole("button", { name: "命令与快捷键" }));
    return screen.getByTestId("settings-commands-tab");
  }

  it("按命名空间分组并显示标题 / 说明 / 等宽 ID；插件命令与 milestone 不出现", () => {
    const tab = openCommandsTab(HOST_COMMANDS);
    expect(
      screen
        .getByRole("button", { name: "命令与快捷键" })
        .getAttribute("aria-current"),
    ).toBe("page");
    const groups = Array.from(
      tab.querySelectorAll<HTMLElement>("[data-settings-group]"),
    ).map((el) => el.dataset.settingsGroup);
    expect(groups).toEqual(["commands-app", "commands-doc", "commands-__internal"]);

    const app = tab.querySelector<HTMLElement>(
      '[data-settings-group="commands-app"]',
    )!;
    within(app).getByText("应用");
    within(app).getByText("打开文件夹…");
    within(app).getByText("选择一个文件夹作为库");
    const id = within(app).getByText("app.openVault");
    expect(id.tagName).toBe("CODE");

    const doc = tab.querySelector<HTMLElement>(
      '[data-settings-group="commands-doc"]',
    )!;
    within(doc).getByText("新建文档");
    within(doc).getByText("新建一篇文档");

    const internal = tab.querySelector<HTMLElement>(
      '[data-settings-group="commands-__internal"]',
    )!;
    within(internal).getByText("内部");
    within(internal).getByText("保存");
    within(internal).getByText("doc.save");
    within(internal).getByText("重建索引");
    within(internal).getByText("index.rebuild");

    expect(tab.textContent).not.toContain("插件命令");
    expect(tab.textContent).not.toContain("com.example.chart.decorate");
    expect(tab.textContent).not.toContain("里程碑-M0");

    within(tab).getByText(/清单按当前上下文过滤/);
    within(tab).getByText(/本页只读，不执行命令、不修改快捷键/);
    within(tab).getByText(/插件贡献的命令不在此列/);
    within(tab).getByText(/命令面板（⌘K）等宿主界面快捷键不在命令注册表内/);
  });

  it("有 shortcut 时渲染 kbd 且文本等于 shortcutLabel()；无 shortcut 不出现空 chip", () => {
    const tab = openCommandsTab(HOST_COMMANDS);
    const kbds = Array.from(tab.querySelectorAll("kbd")).map(
      (el) => el.textContent,
    );
    expect(kbds).toEqual([
      shortcutLabel("Cmd+O"),
      shortcutLabel("Cmd+N"),
      shortcutLabel("Cmd+S"),
    ]);
    expect(kbds.every((text) => Boolean(text))).toBe(true);
    const noShortcut = tab.querySelector<HTMLElement>(
      '[data-settings-command-id="app.about"]',
    )!;
    expect(noShortcut.querySelector("kbd")).toBeNull();
    expect(noShortcut.querySelector('[data-settings-control]')).toBeNull();
  });

  it("页面只读：不含任何可执行按钮或链接", () => {
    const tab = openCommandsTab(HOST_COMMANDS);
    expect(within(tab).queryAllByRole("button")).toHaveLength(0);
    expect(within(tab).queryAllByRole("link")).toHaveLength(0);
  });

  it("尚未读取时显示正在读取；空清单给显式空态，顶部说明仍在", () => {
    renderPanel();
    fireEvent.click(screen.getByRole("button", { name: "命令与快捷键" }));
    let tab = screen.getByTestId("settings-commands-tab");
    within(tab).getByText("正在读取命令清单…");
    within(tab).getByText(/清单按当前上下文过滤/);
    cleanup();

    tab = openCommandsTab([]);
    within(tab).getByText("当前上下文中没有可列出的宿主命令。");
    within(tab).getByText(/本页只读，不执行命令、不修改快捷键/);
  });
});

// —— M6-8H：插件页签（宿主管理面，`docs/plugins.md` §5 的入口）——
const ADMITTED: PluginListEntry = {
  pluginId: "com.example.chart",
  enabled: true,
  admitted: true,
  declared: ["editor:decorate", "fs-read"],
  granted: ["editor:decorate"],
  effective: ["editor:decorate"],
  refusal: null,
};

const REFUSED: PluginListEntry = {
  pluginId: "com.example.broken",
  enabled: false,
  admitted: false,
  declared: [],
  granted: [],
  effective: [],
  refusal: "manifest 缺失",
};

describe("SettingsPanel 插件页签（M6-8H）", () => {
  it("列出插件：状态、启停开关与逐项授权 / 撤销；未准入只给原因", () => {
    const props = renderPanel({
      hasVault: true,
      pluginsLoaded: true,
      plugins: [ADMITTED, REFUSED],
      safeMode: { active: false, nextLaunch: false },
      onSetPluginEnabled: vi.fn(),
      onGrantPlugin: vi.fn(),
      onRevokePlugin: vi.fn(),
    });
    fireEvent.click(screen.getByRole("button", { name: "插件" }));
    const dialog = screen.getByTestId("settings-panel");
    expect(within(dialog).getByText("com.example.chart")).toBeTruthy();
    expect(within(dialog).getByText("已启用 · 已准入")).toBeTruthy();
    expect(within(dialog).getByText(/未准入：manifest 缺失/)).toBeTruthy();
    // 未准入插件不给任何操作入口。
    expect(
      within(dialog).queryByRole("switch", { name: "启用 com.example.broken" }),
    ).toBeNull();

    const toggle = within(dialog).getByRole("switch", { name: "启用 com.example.chart" });
    expect(toggle.getAttribute("aria-checked")).toBe("true");
    fireEvent.click(toggle);
    expect(props.onSetPluginEnabled).toHaveBeenCalledWith("com.example.chart", false);

    // 逐项：已授权给「撤销」，未授权给「授权」。
    fireEvent.click(within(dialog).getByRole("button", { name: "撤销" }));
    expect(props.onRevokePlugin).toHaveBeenCalledWith("com.example.chart", "editor:decorate");
    fireEvent.click(within(dialog).getByRole("button", { name: "授权" }));
    expect(props.onGrantPlugin).toHaveBeenCalledWith("com.example.chart", "fs-read");
  });

  it("已授权但插件停用时标「未生效」（effective = manifest ∩ grant ∩ enabled）", () => {
    renderPanel({
      hasVault: true,
      pluginsLoaded: true,
      plugins: [{ ...ADMITTED, enabled: false, effective: [] }],
      safeMode: { active: false, nextLaunch: false },
    });
    fireEvent.click(screen.getByRole("button", { name: "插件" }));
    expect(screen.getByText("已授权 · 未生效（插件已停用）")).toBeTruthy();
    expect(screen.getByText("已停用 · 已准入")).toBeTruthy();
  });

  it("拆分后插件页与安全模式的既有 data-settings-control 键不丢", () => {
    renderPanel({
      hasVault: true,
      pluginsLoaded: true,
      plugins: [ADMITTED],
      safeMode: { active: false, nextLaunch: false },
    });
    fireEvent.click(screen.getByRole("button", { name: "插件" }));
    const dialog = screen.getByTestId("settings-panel");
    const keys = Array.from(
      dialog.querySelectorAll<HTMLElement>("[data-settings-control]"),
    ).map((el) => el.dataset.settingsControl);
    expect(keys).toEqual(
      expect.arrayContaining([
        "plugin-refresh",
        "plugin-enabled-com.example.chart",
        "plugin-revoke-com.example.chart-editor:decorate",
        "plugin-grant-com.example.chart-fs-read",
        "safe-mode-next-launch",
        "safe-mode-unload-all",
      ]),
    );
  });

  it("安全模式：横幅、挂起开关与卸载入口", () => {
    const props = renderPanel({
      hasVault: true,
      pluginsLoaded: true,
      plugins: [],
      safeMode: { active: true, nextLaunch: true },
      onSetNextSafeMode: vi.fn(),
      onUnloadAllPlugins: vi.fn(),
    });
    fireEvent.click(screen.getByRole("button", { name: "插件" }));
    const dialog = screen.getByTestId("settings-panel");
    expect(within(dialog).getByRole("status").textContent).toContain("当前处于安全模式");
    const next = within(dialog).getByRole("switch", { name: "下次以安全模式启动" });
    expect(next.getAttribute("aria-checked")).toBe("true");
    fireEvent.click(next);
    expect(props.onSetNextSafeMode).toHaveBeenCalledWith(false);
    fireEvent.click(within(dialog).getByRole("button", { name: "立即卸载全部" }));
    expect(props.onUnloadAllPlugins).toHaveBeenCalledTimes(1);
  });

  it("未开库 / 空列表 / 读取失败各有显式文案（不静默）", () => {
    renderPanel({ hasVault: false, pluginsLoaded: true });
    fireEvent.click(screen.getByRole("button", { name: "插件" }));
    expect(screen.getByText("打开 vault 后可管理插件。")).toBeTruthy();
    expect(screen.queryByRole("button", { name: "重新读取插件列表" })).toBeNull();

    cleanup();
    renderPanel({ hasVault: true, pluginsLoaded: true, plugins: [] });
    fireEvent.click(screen.getByRole("button", { name: "插件" }));
    screen.getByText(/此 vault 没有插件。/);
    screen.getByText(/plugins\/<id>\/ 目录（清单为 manifest\.json）/);
    screen.getByText(/启用状态在 vault 根 iris\.yaml 的 plugins\.enabled/);
    screen.getByText(/零插件时 Iris 完整可用，本页不提供安装与卸载/);
    screen.getByRole("button", { name: "重新读取插件列表" });

    cleanup();
    renderPanel({ hasVault: true, pluginsLoaded: true, pluginsError: "读取失败" });
    fireEvent.click(screen.getByRole("button", { name: "插件" }));
    expect(screen.getByRole("alert").textContent).toContain("读取失败");
    // 读取失败时不再同时声称「此 vault 没有插件」。
    expect(screen.queryByText(/此 vault 没有插件。/)).toBeNull();
  });

  it("空态指引与「重新读取插件列表」：按钮只调注入回调", () => {
    const onRefreshPlugins = vi.fn();
    renderPanel({
      hasVault: true,
      pluginsLoaded: true,
      plugins: [],
      onRefreshPlugins,
    });
    fireEvent.click(screen.getByRole("button", { name: "插件" }));
    screen.getByText(/插件放在 vault 的 plugins\/<id>\/ 目录/);
    const button = screen.getByRole("button", { name: "重新读取插件列表" });
    expect(button.getAttribute("data-settings-control")).toBe("plugin-refresh");
    fireEvent.click(button);
    expect(onRefreshPlugins).toHaveBeenCalledTimes(1);
  });
});

// —— v0.16.8：设置内搜索 ——
describe("SettingsPanel 设置内搜索（v0.16.8）", () => {
  const originalScrollIntoView = Element.prototype.scrollIntoView;
  const scrollIntoView = vi.fn();

  beforeEach(() => {
    Element.prototype.scrollIntoView = scrollIntoView;
  });

  afterEach(() => {
    scrollIntoView.mockReset();
    if (originalScrollIntoView === undefined) {
      delete (Element.prototype as { scrollIntoView?: unknown }).scrollIntoView;
    } else {
      Element.prototype.scrollIntoView = originalScrollIntoView;
    }
  });

  function searchFor(value: string) {
    const input = screen.getByRole("searchbox", { name: "搜索设置" });
    fireEvent.change(input, { target: { value } });
    return input;
  }

  it("搜索框在 nav 底部（type=search，键 settings-search）；空查询不渲染结果并显示当前页签", () => {
    renderPanel();
    const input = screen.getByRole("searchbox", { name: "搜索设置" });
    expect(input.getAttribute("type")).toBe("search");
    expect(input.getAttribute("data-settings-control")).toBe("settings-search");
    expect(input.getAttribute("placeholder")).toBe("搜索设置");
    const nav = input.closest("nav");
    expect(nav).not.toBeNull();
    expect(nav!.lastElementChild?.contains(input)).toBe(true);
    expect(screen.queryByTestId("settings-search-results")).toBeNull();
    within(screen.getByTestId("settings-panel")).getByRole("heading", {
      name: "外观",
    });
  });

  it("输入关键字出现匹配结果（标题与说明、大小写不敏感），不渲染当前页签且不改任何控件值", () => {
    const props = renderPanel();
    const input = searchFor("字号");
    expect((input as HTMLInputElement).value).toBe("字号");
    const results = screen.getByTestId("settings-search-results");
    within(results).getByRole("heading", { name: "搜索结果" });
    const buttons = Array.from(
      results.querySelectorAll<HTMLElement>("[data-settings-search-result]"),
    );
    expect(buttons.map((el) => el.dataset.settingsSearchResult)).toEqual([
      "font-size",
    ]);
    within(results).getByText("正文字号");
    within(results).getByText("外观");
    within(results).getByText("调整正文字号；长文阅读建议 17–19 px。");
    // 非空查询时结果替代当前页签内容。
    expect(screen.queryByRole("heading", { name: "外观" })).toBeNull();
    expect(props.onChange).not.toHaveBeenCalled();
    expect(props.prefs).toEqual(DEFAULT_APPEARANCE);

    // 仅空白按空查询处理：回到当前页签，不渲染结果。
    fireEvent.change(input, { target: { value: "   " } });
    expect(screen.queryByTestId("settings-search-results")).toBeNull();
    screen.getByRole("heading", { name: "外观" });

    // 去首尾空白 + 大小写不敏感：小写 h1 命中说明里的 H1–H3。
    searchFor("  h1 ");
    expect(
      screen
        .getByTestId("settings-search-results")
        .querySelector('[data-settings-search-result="heading-numbering"]'),
    ).not.toBeNull();
    expect(props.onChange).not.toHaveBeenCalled();
  });

  it("无匹配时给出明确空态", () => {
    const props = renderPanel();
    searchFor("不存在的设置项");
    expect(screen.getByTestId("settings-search-empty").textContent).toContain(
      "没有匹配的设置项",
    );
    expect(
      document.querySelectorAll("[data-settings-search-result]"),
    ).toHaveLength(0);
    expect(props.onChange).not.toHaveBeenCalled();
  });

  it("点击「字号」结果：切到外观页、滚动并聚焦字号滑杆一次，清空查询且不改值", async () => {
    const props = renderPanel({ prefs: { ...DEFAULT_APPEARANCE } });
    fireEvent.click(screen.getByRole("button", { name: "文件与库" }));
    within(screen.getByTestId("settings-panel")).getByRole("heading", {
      name: "文件与库",
    });
    searchFor("字号");
    const result = screen
      .getByTestId("settings-search-results")
      .querySelector<HTMLElement>(
        '[data-settings-search-result="font-size"]',
      );
    expect(result).not.toBeNull();
    fireEvent.click(result!);
    await waitFor(() =>
      expect(screen.getByRole("slider", { name: "正文字号" })).toBeTruthy(),
    );
    const slider = screen.getByRole("slider", { name: "正文字号" });
    expect(
      (screen.getByRole("searchbox", { name: "搜索设置" }) as HTMLInputElement)
        .value,
    ).toBe("");
    expect(screen.queryByTestId("settings-search-results")).toBeNull();
    expect(
      screen.getByRole("button", { name: "外观" }).getAttribute("aria-current"),
    ).toBe("page");
    expect((slider as HTMLInputElement).value).toBe("17");
    expect(scrollIntoView).toHaveBeenCalledWith({ block: "center" });
    expect(
      scrollIntoView.mock.instances[scrollIntoView.mock.instances.length - 1],
    ).toBe(slider);
    expect(document.activeElement).toBe(slider);
    expect(props.onChange).not.toHaveBeenCalled();
  });

  it("搜「索引」：页签入口排在结果首位，点击切到索引页签并聚焦页签入口", async () => {
    const props = renderPanel();
    searchFor("索引");
    const results = screen.getByTestId("settings-search-results");
    const buttons = Array.from(
      results.querySelectorAll<HTMLElement>("[data-settings-search-result]"),
    );
    expect(buttons[0]?.dataset.settingsSearchResult).toBe("nav-index");
    fireEvent.click(buttons[0]!);
    await waitFor(() =>
      within(screen.getByTestId("settings-panel")).getByRole("heading", {
        name: "索引与维护",
      }),
    );
    const navIndex = document.querySelector<HTMLElement>(
      '[data-settings-control="nav-index"]',
    )!;
    expect(navIndex.getAttribute("aria-current")).toBe("page");
    expect(scrollIntoView).toHaveBeenCalledWith({ block: "center" });
    expect(
      scrollIntoView.mock.instances[scrollIntoView.mock.instances.length - 1],
    ).toBe(navIndex);
    expect(document.activeElement).toBe(navIndex);
    expect(
      (screen.getByRole("searchbox", { name: "搜索设置" }) as HTMLInputElement)
        .value,
    ).toBe("");
    expect(props.onChange).not.toHaveBeenCalled();
  });

  it("查询非空时 Esc 只清空查询（焦点不在搜索框也生效），空查询再 Esc 才关闭", () => {
    const props = renderPanel();
    searchFor("字号");
    expect(screen.getByTestId("settings-search-results")).toBeTruthy();
    fireEvent.keyDown(document, { key: "Escape" });
    expect(
      (screen.getByRole("searchbox", { name: "搜索设置" }) as HTMLInputElement)
        .value,
    ).toBe("");
    expect(screen.queryByTestId("settings-search-results")).toBeNull();
    expect(props.onClose).not.toHaveBeenCalled();

    searchFor("索引");
    fireEvent.keyDown(screen.getByRole("button", { name: "外观" }), {
      key: "Escape",
    });
    expect(
      (screen.getByRole("searchbox", { name: "搜索设置" }) as HTMLInputElement)
        .value,
    ).toBe("");
    expect(screen.queryByTestId("settings-search-results")).toBeNull();
    expect(props.onClose).not.toHaveBeenCalled();

    fireEvent.keyDown(document, { key: "Escape" });
    expect(props.onClose).toHaveBeenCalledTimes(1);
  });

  it("可搜索项清单覆盖全部既有 data-settings-control 键（含动态项），并覆盖六页签入口", () => {
    const richRecent = [
      { path: "/vault/一", name: "研究笔记", openedAt: Date.now() - 1000 },
      { path: "/vault/二", name: "长文草稿", openedAt: Date.now() - 2000 },
    ];
    const richPlugins: PluginListEntry[] = [
      ADMITTED,
      {
        pluginId: "com.example.off",
        enabled: false,
        admitted: true,
        declared: ["fs-write", "network"],
        granted: ["fs-write"],
        effective: [],
        refusal: null,
      },
      REFUSED,
    ];
    const richTask: IndexTaskState = {
      id: "index.rebuild",
      label: "重建索引",
      runId: "run-1",
      done: 1,
      total: 3,
      cancelling: false,
    };
    const options = {
      hasVault: true,
      recentVaults: richRecent,
      longTask: richTask,
      plugins: richPlugins,
      pluginsLoaded: true,
      pluginsError: null,
    };
    renderPanel(options);

    const labels = {
      appearance: "外观",
      files: "文件与库",
      index: "索引与维护",
      commands: "命令与快捷键",
      plugins: "插件",
      about: "关于与诊断",
    } as const;
    const keysByTab: Record<string, Set<string>> = {};
    for (const tab of Object.keys(labels) as (keyof typeof labels)[]) {
      fireEvent.click(screen.getByRole("button", { name: labels[tab] }));
      const keys = new Set(
        Array.from(
          document.querySelectorAll<HTMLElement>("[data-settings-control]"),
        ).map((el) => el.dataset.settingsControl ?? ""),
      );
      // 搜索框在每一页签都渲染，且不是被索引项。
      expect(keys.has("settings-search")).toBe(true);
      keysByTab[tab] = keys;
    }

    const rendered = new Set<string>();
    for (const keys of Object.values(keysByTab)) {
      for (const key of keys) if (key !== "settings-search") rendered.add(key);
    }
    const items = buildSettingsSearchItems(options);
    const itemKeys = items.map((item) => item.controlKey);
    // 每项一键、无重复；集合与全部既有控件键完全一致（不是单向前缀匹配）。
    expect(new Set(itemKeys).size).toBe(itemKeys.length);
    expect(new Set(itemKeys)).toEqual(rendered);
    // 每一项的控件键在它声明的页签里确实存在。
    for (const item of items) {
      expect(keysByTab[item.tab]?.has(item.controlKey)).toBe(true);
    }
    // 六页签入口齐全；settings-search 自身不进入索引。
    expect(
      items
        .filter((item) => item.controlKey.startsWith("nav-"))
        .map((item) => item.controlKey),
    ).toEqual([
      "nav-appearance",
      "nav-files",
      "nav-index",
      "nav-commands",
      "nav-plugins",
      "nav-about",
    ]);
    expect(itemKeys).not.toContain("settings-search");
  });
});

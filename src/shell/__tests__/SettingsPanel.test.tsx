import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { SettingsPanel } from "../SettingsPanel";
import { DEFAULT_APPEARANCE } from "../appearance";
import type { PluginListEntry } from "../../ipc/bindings/PluginListEntry";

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
      "paragraph-indent",
      "heading-numbering",
    ]);
    // 启动开关已迁出外观页
    expect(
      dialog.querySelector('[data-settings-control="auto-open-last-vault"]'),
    ).toBeNull();
  });

  it("既有 data-settings-control 键保持不变", () => {
    renderPanel();
    const dialog = screen.getByTestId("settings-panel");
    const keys = Array.from(
      dialog.querySelectorAll<HTMLElement>("[data-settings-control]"),
    )
      .map((el) => el.dataset.settingsControl)
      .sort();
    expect(keys).toEqual([
      "accent-color",
      "content-width",
      "font-prose",
      "font-size",
      "heading-numbering",
      "nav-about",
      "nav-appearance",
      "nav-files",
      "nav-plugins",
      "paragraph-indent",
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

  it("滑杆取值范围由契约常量约束", () => {
    renderPanel();
    const font = screen.getByRole("slider", { name: "正文字号" });
    const width = screen.getByRole("slider", { name: "正文栏宽" });
    expect(font.getAttribute("min")).toBe("15");
    expect(font.getAttribute("max")).toBe("21");
    expect(width.getAttribute("min")).toBe("48");
    expect(width.getAttribute("max")).toBe("96");
  });

  it("关于页展示版本/构建，且只读", () => {
    renderPanel();
    fireEvent.click(screen.getByRole("button", { name: "关于" }));
    expect(screen.getByTestId("about-version").textContent).toBe("0.4.0");
    expect(screen.getByTestId("about-build").textContent).toBe(
      "debug · macos-aarch64",
    );
    // 关于页不出现可编辑控件（四项里只有只读信息）。
    expect(screen.queryByRole("button", { name: "深色" })).toBeNull();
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

  it("有库无最近：三组顺序为 布局 / 最近打开 / 启动，宽度只读且恢复默认走注入回调", () => {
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

    cleanup();
    renderPanel({ hasVault: true, pluginsLoaded: true, plugins: [] });
    fireEvent.click(screen.getByRole("button", { name: "插件" }));
    expect(screen.getByText("此 vault 没有插件。")).toBeTruthy();

    cleanup();
    renderPanel({ hasVault: true, pluginsLoaded: true, pluginsError: "读取失败" });
    fireEvent.click(screen.getByRole("button", { name: "插件" }));
    expect(screen.getByRole("alert").textContent).toContain("读取失败");
  });
});

import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { SettingsPanel } from "../SettingsPanel";
import { DEFAULT_APPEARANCE } from "../appearance";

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
    expect(within(dialog).getByRole("heading", { name: "外观" })).toBeTruthy();
    expect(within(dialog).getByRole("button", { name: "浅色" })).toBeTruthy();
    expect(within(dialog).getByRole("button", { name: "深色" })).toBeTruthy();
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
    expect(within(dialog).getByRole("slider", { name: "正文字号" })).toBeTruthy();
    expect(within(dialog).getByRole("slider", { name: "正文栏宽" })).toBeTruthy();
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

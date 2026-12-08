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
  it("外观五项可达：主题、字号、栏宽、章节编号与未交付项说明", async () => {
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
    // 路线图措辞（「将在 M4 提供」）此前直接发到用户界面；改为产品说明。
    expect(within(dialog).getByText(/暂不可调/)).toBeTruthy();
    expect(within(dialog).queryByText(/M4/)).toBeNull();
    await waitFor(() =>
      expect(props.onMarker).toHaveBeenCalledWith("settings_geometry", {
        tab: "appearance",
        viewport: expect.any(Object),
        panel: expect.any(Object),
        controls: expect.any(Array),
      }),
    );
  });

  it("改主题/字号/栏宽只提交补丁", () => {
    const props = renderPanel();
    fireEvent.click(screen.getByRole("button", { name: "深色" }));
    expect(props.onChange).toHaveBeenLastCalledWith({ theme: "dark" });
    fireEvent.click(screen.getByRole("button", { name: "增大正文字号" }));
    expect(props.onChange).toHaveBeenLastCalledWith({ fontSize: 18 });
    fireEvent.click(screen.getByRole("button", { name: "增大正文栏宽" }));
    expect(props.onChange).toHaveBeenLastCalledWith({ contentWidth: 69 });
    fireEvent.click(screen.getByRole("switch", { name: "章节编号" }));
    expect(props.onChange).toHaveBeenLastCalledWith({ headingNumbering: true });
    expect(props.onMarker).toHaveBeenCalledWith("settings_heading_numbering", {
      headingNumbering: true,
    });
  });

  it("到边界后按钮禁用，不再提交", () => {
    const props = renderPanel({
      prefs: { theme: "light", fontSize: 21, contentWidth: 96, headingNumbering: false },
    });
    const plusFont = screen.getByRole("button", { name: "增大正文字号" });
    const plusWidth = screen.getByRole("button", { name: "增大正文栏宽" });
    expect((plusFont as HTMLButtonElement).disabled).toBe(true);
    expect((plusWidth as HTMLButtonElement).disabled).toBe(true);
    fireEvent.click(plusFont);
    fireEvent.click(plusWidth);
    expect(props.onChange).not.toHaveBeenCalled();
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

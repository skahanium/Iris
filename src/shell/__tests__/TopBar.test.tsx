import { cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { TopBar, type TopBarProps } from "../TopBar";

const tabs = [
  { relPath: "a.md", title: "笔记 A" },
  { relPath: "sub/b.md", title: "笔记 B" },
];

function renderBar(overrides: Partial<TopBarProps> = {}) {
  const props: TopBarProps = {
    tabs,
    active: "a.md",
    dirty: true,
    hasVault: true,
    sidebarCollapsed: false,
    panelOpen: false,
    onActivate: vi.fn(),
    onClose: vi.fn(),
    onCreate: vi.fn(),
    onToggleSidebar: vi.fn(),
    onTogglePanel: vi.fn(),
    ...overrides,
  };
  render(<TopBar {...props} />);
  return props;
}

afterEach(cleanup);

describe("TopBar", () => {
  it("同一 tablist 显示打开文档，活动项用 aria-selected 标记", () => {
    renderBar();
    const list = screen.getByRole("tablist", { name: "打开的文档" });
    const a = within(list).getByRole("tab", { name: "笔记 A（a.md），未保存" });
    const b = within(list).getByRole("tab", { name: "笔记 B（sub/b.md）" });
    expect(a.getAttribute("aria-selected")).toBe("true");
    expect(b.getAttribute("aria-selected")).toBe("false");
    expect(a.getAttribute("data-dirty")).toBe("true");
    expect(b.getAttribute("data-dirty")).toBeNull();
    expect(within(list).getAllByRole("tab")).toHaveLength(2);
  });

  it("点击 tab 只激活；关闭按钮是 tab 的兄弟且不激活", () => {
    const props = renderBar();
    fireEvent.click(screen.getByRole("tab", { name: "笔记 B（sub/b.md）" }));
    expect(props.onActivate).toHaveBeenCalledWith("sub/b.md");
    const close = screen.getByRole("button", { name: "关闭 sub/b.md" });
    expect(close.closest('[role="tab"]')).toBeNull();
    fireEvent.click(close);
    expect(props.onClose).toHaveBeenCalledWith("sub/b.md");
    expect(props.onActivate).toHaveBeenCalledTimes(1);
  });

  it("+、侧栏开关和面板开关走各自回调", () => {
    const props = renderBar();
    fireEvent.click(screen.getByRole("button", { name: "新建笔记" }));
    expect(props.onCreate).toHaveBeenCalledTimes(1);
    fireEvent.click(screen.getByRole("button", { name: "收起侧栏" }));
    expect(props.onToggleSidebar).toHaveBeenCalledTimes(1);
    fireEvent.click(screen.getByRole("button", { name: "展开面板" }));
    expect(props.onTogglePanel).toHaveBeenCalledTimes(1);
  });

  it("无 vault 禁用新建；侧栏收起后文案与 aria 状态同步", () => {
    renderBar({ hasVault: false, sidebarCollapsed: true, panelOpen: true });
    expect(screen.getByRole("button", { name: "新建笔记" }).hasAttribute("disabled")).toBe(true);
    const expand = screen.getByRole("button", { name: "展开侧栏" });
    expect(expand.getAttribute("aria-expanded")).toBe("false");
    expect(screen.getByRole("button", { name: "收起面板" }).getAttribute("aria-expanded")).toBe("true");
  });

  it("窄屏面板不可用时保留按钮但禁用", () => {
    renderBar({ panelAvailable: false, panelOpen: false });
    const panel = screen.getByRole("button", { name: "展开面板" });
    expect(panel.hasAttribute("disabled")).toBe(true);
    expect(panel.getAttribute("aria-expanded")).toBe("false");
  });

  it("方向键与 Home/End 切换标签", () => {
    const props = renderBar();
    const a = screen.getByRole("tab", { name: "笔记 A（a.md），未保存" });
    a.focus();
    fireEvent.keyDown(a, { key: "ArrowRight" });
    expect(props.onActivate).toHaveBeenCalledWith("sub/b.md");
    fireEvent.keyDown(a, { key: "End" });
    expect(props.onActivate).toHaveBeenCalledWith("sub/b.md");
    fireEvent.keyDown(a, { key: "Home" });
    expect(props.onActivate).toHaveBeenCalledWith("a.md");
  });

  it("空 tab 仍保留 tablist 与新建入口", () => {
    renderBar({ tabs: [], active: null, dirty: false });
    expect(screen.getByRole("tablist", { name: "打开的文档" }).children).toHaveLength(0);
    screen.getByRole("button", { name: "新建笔记" });
  });

  it("chromeOnly 只渲染裸顶栏：没有工作台按钮，Windows 三键仍可用", () => {
    const c = {
      maximized: false,
      onMinimize: vi.fn(),
      onToggleMaximize: vi.fn(),
      onClose: vi.fn(),
    };
    renderBar({
      chromeOnly: true,
      platform: "windows",
      windowControls: c,
      onOpenVault: vi.fn(),
    });
    expect(document.querySelector("[data-shell-topbar]")).toBeTruthy();
    expect(screen.queryByRole("button", { name: "展开侧栏" })).toBeNull();
    expect(screen.queryByRole("button", { name: "收起侧栏" })).toBeNull();
    expect(screen.queryByRole("button", { name: "新建笔记" })).toBeNull();
    expect(screen.queryByRole("button", { name: "打开文件夹…" })).toBeNull();
    expect(screen.queryByRole("button", { name: "展开面板" })).toBeNull();
    expect(screen.queryByRole("tablist")).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "最小化" }));
    fireEvent.click(screen.getByRole("button", { name: "最大化" }));
    fireEvent.click(screen.getByRole("button", { name: "关闭" }));
    expect(c.onMinimize).toHaveBeenCalledTimes(1);
    expect(c.onToggleMaximize).toHaveBeenCalledTimes(1);
    expect(c.onClose).toHaveBeenCalledTimes(1);
  });
});

describe("TopBar · Windows 自绘标题栏（ADR-0026）", () => {
  const controls = () => ({
    maximized: false,
    onMinimize: vi.fn(),
    onToggleMaximize: vi.fn(),
    onClose: vi.fn(),
  });

  it("渲染窗口控制簇与打开文件夹入口，各自走回调", () => {
    const c = controls();
    const onOpenVault = vi.fn();
    renderBar({ platform: "windows", windowControls: c, onOpenVault });
    fireEvent.click(screen.getByRole("button", { name: "最小化" }));
    expect(c.onMinimize).toHaveBeenCalledTimes(1);
    fireEvent.click(screen.getByRole("button", { name: "最大化" }));
    expect(c.onToggleMaximize).toHaveBeenCalledTimes(1);
    fireEvent.click(screen.getByRole("button", { name: "关闭" }));
    expect(c.onClose).toHaveBeenCalledTimes(1);
    fireEvent.click(screen.getByRole("button", { name: "打开文件夹…" }));
    expect(onOpenVault).toHaveBeenCalledTimes(1);
  });

  it("最大化态把按钮可访问名换成还原", () => {
    const c = { ...controls(), maximized: true };
    renderBar({ platform: "windows", windowControls: c });
    screen.getByRole("button", { name: "还原" });
    expect(screen.queryByRole("button", { name: "最大化" })).toBeNull();
  });

  it("缺省（macOS）不渲染窗口控制与打开文件夹入口", () => {
    renderBar();
    expect(screen.queryByRole("button", { name: "最小化" })).toBeNull();
    expect(screen.queryByRole("button", { name: "最大化" })).toBeNull();
    expect(screen.queryByRole("button", { name: "关闭" })).toBeNull();
    expect(screen.queryByRole("button", { name: "打开文件夹…" })).toBeNull();
  });
});

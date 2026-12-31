import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { Launcher, type LauncherProps } from "../Launcher";
import type { RecentVault } from "../recentVaults";

const NOW = new Date(2026, 11, 30, 12, 0, 0).getTime();
const RECENT: RecentVault[] = [
  { path: "/vaults/alpha", name: "Alpha", openedAt: NOW },
  { path: "/vaults/beta", name: "Beta", openedAt: NOW - 86400000 },
];

function renderLauncher(overrides: Partial<LauncherProps> = {}) {
  const props: LauncherProps = {
    recentVaults: RECENT,
    version: "0.16.0",
    onOpenVault: vi.fn(),
    onOpenRecent: vi.fn(),
    onRemoveRecent: vi.fn(),
    onOpenSettings: vi.fn(),
    ...overrides,
  };
  const result = render(<Launcher {...props} />);
  return { ...props, ...result };
}

afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

describe("Launcher", () => {
  it("渲染唯一 h1、定位两句与版本，打开/设置走各自回调", () => {
    vi.useFakeTimers();
    vi.setSystemTime(NOW);
    const props = renderLauncher();
    const main = screen.getByRole("main");
    expect(main.hasAttribute("data-launcher")).toBe(true);
    expect(screen.getAllByRole("heading", { level: 1 })).toHaveLength(1);
    expect(screen.getByRole("heading", { level: 1 }).textContent).toBe("Iris");
    screen.getByText("本地优先的 Markdown 笔记库。");
    screen.getByText("文件始终留在本地，不会上传。");
    screen.getByText("版本 0.16.0");
    fireEvent.click(screen.getByRole("button", { name: /打开文件夹/ }));
    expect(props.onOpenVault).toHaveBeenCalledTimes(1);
    fireEvent.click(screen.getByRole("button", { name: "设置" }));
    expect(props.onOpenSettings).toHaveBeenCalledTimes(1);
  });

  it("版本为空或 — 时不渲染版本段", () => {
    renderLauncher({ version: "—" });
    expect(screen.queryByText(/版本/)).toBeNull();
    cleanup();
    renderLauncher({ version: "" });
    expect(screen.queryByText(/版本/)).toBeNull();
  });

  it("最近打开按入参顺序显示名称与相对时间，任何位置都不出现路径", () => {
    vi.useFakeTimers();
    vi.setSystemTime(NOW);
    renderLauncher();
    const rows = document.querySelectorAll("[data-launcher-recent]");
    expect(rows).toHaveLength(2);
    expect(rows[0].textContent).toContain("Alpha");
    expect(rows[0].textContent).toContain("今天");
    expect(rows[1].textContent).toContain("Beta");
    expect(rows[1].textContent).toContain("昨天");
    expect(document.body.textContent).not.toContain("/vaults/alpha");
    expect(document.body.textContent).not.toContain("/vaults/beta");
    for (const el of document.querySelectorAll("[title], [aria-label]")) {
      expect(el.getAttribute("title") ?? "").not.toContain("/vaults/");
      expect(el.getAttribute("aria-label") ?? "").not.toContain("/vaults/");
    }
  });

  it("同名不同路径的库按路径区分，点击各行传各自路径", () => {
    const props = renderLauncher({
      recentVaults: [
        { path: "/vaults/one/Notes", name: "Notes", openedAt: NOW },
        { path: "/vaults/two/Notes", name: "Notes", openedAt: NOW - 1000 },
      ],
    });
    const buttons = screen.getAllByRole("button", { name: "Notes" });
    expect(buttons).toHaveLength(2);
    fireEvent.click(buttons[0]);
    fireEvent.click(buttons[1]);
    expect(props.onOpenRecent).toHaveBeenNthCalledWith(1, "/vaults/one/Notes");
    expect(props.onOpenRecent).toHaveBeenNthCalledWith(2, "/vaults/two/Notes");
  });

  it("0 条最近库时不渲染索引，显示空文件夹提示", () => {
    renderLauncher({ recentVaults: [] });
    expect(document.querySelectorAll("[data-launcher-recent]")).toHaveLength(0);
    expect(screen.queryByRole("heading", { name: "最近打开" })).toBeNull();
    screen.getByText("也可以直接新建一个空文件夹。打开过的库会出现在这里。");
  });

  it("⋯ 菜单：打开后焦点在移除项，选择触发移除并关闭", () => {
    const props = renderLauncher();
    fireEvent.click(screen.getByRole("button", { name: "Alpha 的更多操作" }));
    const menu = screen.getByRole("menu");
    expect(menu).toBeTruthy();
    const remove = screen.getByRole("menuitem", { name: "从列表移除" });
    expect(document.activeElement).toBe(remove);
    fireEvent.click(remove);
    expect(props.onRemoveRecent).toHaveBeenCalledWith("/vaults/alpha");
    expect(screen.queryByRole("menu")).toBeNull();
  });

  it("⋯ 菜单：Esc 关闭并把焦点还给触发按钮；点外部关闭", () => {
    renderLauncher();
    const trigger = screen.getByRole("button", { name: "Alpha 的更多操作" });
    fireEvent.click(trigger);
    screen.getByRole("menu");
    fireEvent.keyDown(document, { key: "Escape" });
    expect(screen.queryByRole("menu")).toBeNull();
    expect(document.activeElement).toBe(trigger);

    fireEvent.click(trigger);
    screen.getByRole("menu");
    fireEvent.pointerDown(document.body);
    expect(screen.queryByRole("menu")).toBeNull();
  });
});

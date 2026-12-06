// 主壳顶部栏：同一行承载侧栏开关、文档标签与右侧面板开关。
// 标签只切换文档路径；保存/读盘由 App 负责。

import { useEffect, useRef } from "react";
import type { DocTab } from "./tabs";
import { Button } from "./components/Button";
import {
  CloseIcon,
  PanelLeftIcon,
  PlusIcon,
} from "./icons";
import styles from "./TopBar.module.css";

export interface TopBarProps {
  tabs: DocTab[];
  active: string | null;
  dirty: boolean;
  hasVault: boolean;
  sidebarCollapsed: boolean;
  panelOpen: boolean;
  /** 窄屏时右栏不可用：保留按钮但禁用，避免“打开却看不见”。 */
  panelAvailable?: boolean;
  onActivate: (relPath: string) => void;
  onClose: (relPath: string) => void;
  onCreate: () => void;
  onToggleSidebar: () => void;
  onTogglePanel: () => void;
}

export function TopBar({
  tabs,
  active,
  dirty,
  hasVault,
  sidebarCollapsed,
  panelOpen,
  panelAvailable = true,
  onActivate,
  onClose,
  onCreate,
  onToggleSidebar,
  onTogglePanel,
}: TopBarProps) {
  const tabRefs = useRef(new Map<string, HTMLButtonElement>());
  const listRef = useRef<HTMLDivElement>(null);

  // 标签多时，活动项必须自动滚入视野；jsdom 没有 scrollIntoView，做能力检查。
  useEffect(() => {
    if (!active) return;
    const el = tabRefs.current.get(active);
    if (el && typeof el.scrollIntoView === "function") {
      el.scrollIntoView({ block: "nearest", inline: "nearest" });
    }
  }, [active, tabs.length]);

  const moveFocus = (from: string, delta: number | "home" | "end") => {
    if (tabs.length === 0) return;
    const index = tabs.findIndex((tab) => tab.relPath === from);
    const current = index < 0 ? 0 : index;
    const nextIndex =
      delta === "home"
        ? 0
        : delta === "end"
          ? tabs.length - 1
          : (current + delta + tabs.length) % tabs.length;
    const next = tabs[nextIndex];
    if (!next) return;
    onActivate(next.relPath);
    requestAnimationFrame(() => {
      tabRefs.current.get(next.relPath)?.focus();
    });
  };

  return (
    <div
      className={styles.bar}
      data-shell-topbar
      data-window-chrome
      data-tauri-drag-region="deep"
    >
      <Button size="icon"
        type="button"
        className={styles.iconButton}
        onClick={onToggleSidebar}
        aria-label={sidebarCollapsed ? "展开侧栏" : "收起侧栏"}
        aria-expanded={!sidebarCollapsed}
        aria-controls="file-sidebar"
        title={sidebarCollapsed ? "展开侧栏" : "收起侧栏"}
        data-chrome-sidebar-toggle
      >
        <PanelLeftIcon />
      </Button>

      <div
        ref={listRef}
        className={styles.tabs}
        role="tablist"
        aria-label="打开的文档"
        data-chrome-tablist
      >
        {tabs.map((tab, index) => {
          const isActive = tab.relPath === active;
          const tabDirty = isActive && dirty;
          const label = `${tab.title}（${tab.relPath}）${
            tabDirty ? "，未保存" : ""
          }`;
          return (
            <div
              key={tab.relPath}
              className={styles.tabShell}
              data-active={isActive ? "true" : undefined}
              data-chrome-tab-shell
              role="presentation"
            >
              <button
                ref={(el) => {
                  if (el) tabRefs.current.set(tab.relPath, el);
                  else tabRefs.current.delete(tab.relPath);
                }}
                type="button"
                role="tab"
                aria-selected={isActive}
                aria-label={label}
                tabIndex={isActive || (active === null && index === 0) ? 0 : -1}
                title={`标签页：${tab.relPath}`}
                data-tab-path={tab.relPath}
                data-dirty={tabDirty ? "true" : undefined}
                data-chrome-tab
                className={styles.tab}
                onClick={() => onActivate(tab.relPath)}
                onKeyDown={(event) => {
                  if (event.key === "ArrowLeft") {
                    event.preventDefault();
                    moveFocus(tab.relPath, -1);
                  } else if (event.key === "ArrowRight") {
                    event.preventDefault();
                    moveFocus(tab.relPath, 1);
                  } else if (event.key === "Home") {
                    event.preventDefault();
                    moveFocus(tab.relPath, "home");
                  } else if (event.key === "End") {
                    event.preventDefault();
                    moveFocus(tab.relPath, "end");
                  }
                }}
              >
                <span className={styles.tabTitle}>{tab.title}</span>
                <span className={styles.dirtySlot} aria-hidden="true">
                  {tabDirty && <span className={styles.dirtyDot} />}
                </span>
              </button>
              <Button size="icon"
                type="button"
                className={styles.close}
                aria-label={`关闭 ${tab.relPath}`}
                title={`关闭 ${tab.relPath}`}
                onClick={(event) => {
                  event.stopPropagation();
                  onClose(tab.relPath);
                }}
              >
                <CloseIcon size={12} />
              </Button>
            </div>
          );
        })}
      </div>

      <Button size="icon"
        type="button"
        className={styles.iconButton}
        onClick={onCreate}
        disabled={!hasVault}
        aria-label="新建笔记"
        title={hasVault ? "新建笔记" : "先打开一个文件夹"}
        data-chrome-new
      >
        <PlusIcon />
      </Button>

      <span className={styles.spacer} />

      <button
        type="button"
        className={styles.panelButton}
        onClick={onTogglePanel}
        disabled={!panelAvailable}
        aria-expanded={panelAvailable ? panelOpen : false}
        aria-controls="right-panel"
        title={
          !panelAvailable
            ? "窗口过窄，右侧面板不可用"
            : panelOpen
              ? "收起面板"
              : "面板"
        }
        data-chrome-panel
      >
        {panelOpen && panelAvailable ? "收起面板" : "面板"}
      </button>
    </div>
  );
}

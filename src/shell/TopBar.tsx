// 主壳顶部栏：同一行承载侧栏开关、文档标签与右侧面板开关。
// 标签只切换文档路径；保存/读盘由 App 负责。

import { useEffect, useRef } from "react";
import type { DocTab } from "./tabs";
import type { Platform } from "./platform";
import { Button } from "./components/Button";
import {
  CloseIcon,
  DownloadIcon,
  FolderIcon,
  MaximizeIcon,
  MinimizeIcon,
  PanelLeftIcon,
  PanelRightIcon,
  PlusIcon,
  RestoreIcon,
  SearchIcon,
} from "./icons";
import styles from "./TopBar.module.css";
import { UI_COPY } from "./copy";

/** Windows 自绘标题栏（ADR-0026）的窗口控制；由 App 传入，TopBar 不直接触碰窗口 API。 */
export interface WindowControls {
  maximized: boolean;
  onMinimize: () => void;
  onToggleMaximize: () => void;
  onClose: () => void;
}

export interface TopBarProps {
  tabs: DocTab[];
  active: string | null;
  dirty: boolean;
  hasVault: boolean;
  sidebarCollapsed: boolean;
  panelOpen: boolean;
  /** 窄屏时右栏不可用：保留按钮但禁用，避免“打开却看不见”。 */
  panelAvailable?: boolean;
  /** 平台判据（ADR-0026）：只用于 data-platform 与窗口控制簇的渲染条件。 */
  platform?: Platform;
  /** Windows 自绘标题栏的窗口控制；缺省即 macOS 形态（无窗口控制、无打开文件夹入口）。 */
  windowControls?: WindowControls;
  /** Windows 无原生菜单栏时的「打开文件夹…」入口。 */
  onOpenVault?: () => void;
  onActivate: (relPath: string) => void;
  onClose: (relPath: string) => void;
  onCreate: () => void;
  onToggleSidebar: () => void;
  onTogglePanel: () => void;
  /** 命令面板入口（⌘K）。功能早已存在，v0.9.0 起在顶栏给出可见入口。 */
  onOpenPalette?: () => void;
  /** ⌘K 的平台化提示键（macOS ⌘ / Windows Ctrl）。 */
  paletteHint?: string;
  /** 全文检索（v0.10.2：能力早已存在，此前只有 ⌘⇧F 与命令面板，无可见入口）。 */
  onSearch?: () => void;
  /** 导出当前文档（v0.10.2：此前只有 ⌘K 与文件行悬浮菜单）。 */
  onExport?: () => void;
  /** 是否有活动文档可导出（无则禁用并给 tooltip）。 */
  canExport?: boolean;
}

export function TopBar({
  tabs,
  active,
  dirty,
  hasVault,
  sidebarCollapsed,
  panelOpen,
  panelAvailable = true,
  platform = "macos",
  windowControls,
  onOpenVault,
  onActivate,
  onClose,
  onCreate,
  onToggleSidebar,
  onTogglePanel,
  onOpenPalette,
  paletteHint = "⌘K",
  onSearch,
  onExport,
  canExport = false,
}: TopBarProps) {
  const tabRefs = useRef(new Map<string, HTMLButtonElement>());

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
      data-platform={platform}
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

      {onOpenVault && (
        <Button size="icon"
          type="button"
          className={styles.iconButton}
          onClick={onOpenVault}
          aria-label="打开文件夹…"
          title="打开文件夹…（Ctrl+O）"
          data-chrome-open-vault
        >
          <FolderIcon />
        </Button>
      )}

      <div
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
        title={hasVault ? "新建笔记" : UI_COPY.needVault}
        data-chrome-new
      >
        <PlusIcon />
      </Button>

      <span className={styles.spacer} />

      {onSearch && (
        <Button size="icon"
          type="button"
          className={styles.iconButton}
          onClick={onSearch}
          aria-label="全文检索"
          title="全文检索（⌘⇧F）"
          data-chrome-search
        >
          <SearchIcon size={16} />
        </Button>
      )}

      {onExport && (
        <Button size="icon"
          type="button"
          className={styles.iconButton}
          onClick={onExport}
          disabled={!canExport}
          aria-label="导出当前文档"
          title={canExport ? "导出当前文档" : "先打开一篇文档"}
          data-chrome-export
        >
          <DownloadIcon size={16} />
        </Button>
      )}

      {onOpenPalette && (
        <button
          type="button"
          className={styles.cmdPill}
          onClick={onOpenPalette}
          aria-label={`搜索或执行命令（${paletteHint}）`}
          title={`搜索或执行命令（${paletteHint}）`}
          data-chrome-palette
        >
          <SearchIcon size={14} />
          <span>搜索或执行命令</span>
          <kbd>{paletteHint}</kbd>
        </button>
      )}

      <Button
        size="icon"
        type="button"
        className={styles.iconButton}
        onClick={onTogglePanel}
        // v0.9.0 S9：无文档且面板已收起时禁用——此前按钮可点，点了只弹一句
        // 「先打开一篇文档」的 toast，是个「看起来能用其实没反应」的控件。
        // 面板已开时保持可用（否则关掉最后一个标签后收不起来）。
        disabled={!panelAvailable || (active === null && !panelOpen)}
        aria-expanded={panelAvailable ? panelOpen : false}
        aria-controls="right-panel"
        aria-label={panelOpen ? "收起面板" : "展开面板"}
        title={
          !panelAvailable
            ? "窗口过窄，右侧面板不可用"
            : active === null && !panelOpen
              ? UI_COPY.needDoc
              : panelOpen
                ? "收起面板"
                : "展开面板"
        }
        data-chrome-panel
      >
        <PanelRightIcon size={17} />
      </Button>

      {windowControls && (
        <div className={styles.windowControls} data-chrome-window-controls>
          <Button size="icon"
            type="button"
            className={styles.captionButton}
            onClick={windowControls.onMinimize}
            aria-label="最小化"
            title="最小化"
            data-chrome-minimize
          >
            <MinimizeIcon />
          </Button>
          <Button size="icon"
            type="button"
            className={styles.captionButton}
            onClick={windowControls.onToggleMaximize}
            aria-label={windowControls.maximized ? "还原" : "最大化"}
            title={windowControls.maximized ? "还原" : "最大化"}
            data-chrome-maximize
          >
            {windowControls.maximized ? <RestoreIcon /> : <MaximizeIcon />}
          </Button>
          <Button size="icon"
            type="button"
            className={`${styles.captionButton} ${styles.captionClose}`}
            onClick={windowControls.onClose}
            aria-label="关闭"
            title="关闭"
            data-chrome-close
          >
            <CloseIcon />
          </Button>
        </div>
      )}
    </div>
  );
}

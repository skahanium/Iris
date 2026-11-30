// 主壳顶部栏：同一行承载侧栏开关、文档标签与右侧面板开关。
// 标签只切换文档路径；保存/读盘由 App 负责。

import type { DocTab } from "./tabs";
import styles from "./TopBar.module.css";

export interface TopBarProps {
  tabs: DocTab[];
  active: string | null;
  dirty: boolean;
  hasVault: boolean;
  sidebarCollapsed: boolean;
  panelOpen: boolean;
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
  onActivate,
  onClose,
  onCreate,
  onToggleSidebar,
  onTogglePanel,
}: TopBarProps) {
  return (
    <div
      className={styles.bar}
      data-shell-topbar
      data-window-chrome
      data-tauri-drag-region="deep"
    >
      <button
        type="button"
        className={styles.iconButton}
        onClick={onToggleSidebar}
        aria-label={sidebarCollapsed ? "展开侧栏" : "收起侧栏"}
        aria-expanded={!sidebarCollapsed}
        aria-controls="file-sidebar"
        title={sidebarCollapsed ? "展开侧栏" : "收起侧栏"}
      >
        {sidebarCollapsed ? "»" : "«"}
      </button>

      <div className={styles.tabs} role="tablist" aria-label="打开的文档">
        {tabs.map((tab) => {
          const isActive = tab.relPath === active;
          return (
            <div
              key={tab.relPath}
              className={styles.tabShell}
              data-active={isActive ? "true" : undefined}
            >
              <button
                type="button"
                role="tab"
                aria-selected={isActive}
                aria-label={tab.relPath}
                title={`标签页：${tab.relPath}`}
                data-tab-path={tab.relPath}
                data-dirty={isActive && dirty ? "true" : undefined}
                className={styles.tab}
                onClick={() => onActivate(tab.relPath)}
              >
                <span className={styles.tabTitle}>{tab.title}</span>
                <span className={styles.dirtyDot} aria-hidden="true" />
              </button>
              <button
                type="button"
                className={styles.close}
                aria-label={`关闭 ${tab.relPath}`}
                title={`关闭 ${tab.relPath}`}
                onClick={(event) => {
                  event.stopPropagation();
                  onClose(tab.relPath);
                }}
              >
                ×
              </button>
            </div>
          );
        })}
      </div>

      <button
        type="button"
        className={styles.iconButton}
        onClick={onCreate}
        disabled={!hasVault}
        aria-label="新建标签页"
        title={hasVault ? "新建笔记" : "先打开一个文件夹"}
      >
        +
      </button>

      <span className={styles.spacer} />

      <button
        type="button"
        className={styles.panelButton}
        onClick={onTogglePanel}
        aria-expanded={panelOpen}
        aria-controls="right-panel"
        title={panelOpen ? "收起面板" : "面板"}
      >
        {panelOpen ? "收起面板" : "面板"}
      </button>
    </div>
  );
}

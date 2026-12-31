// 设置 · 文件与库页签（v0.16.2）。
// 三组：布局（当前宽度只读展示 + 恢复默认，仅打开库时渲染）、最近打开（名称 +
// 相对时间，不显示路径；逐条移除 / 清空全部）、启动（自动打开上次的库开关）。
// 纯展示 + 回调：状态与动作由 App 注入，本组件不 invoke、不读 localStorage；
// 「清空全部」的确认弹窗在 App 侧（dialogConfirm），面板只把点击交出去。

import type { SettingsPanelProps } from "../SettingsPanel";
import { recentLabel, type RecentVault } from "../recentVaults";
import { pageSearchItem, type SettingsSearchItem } from "./search";
import styles from "../SettingsPanel.module.css";

type SettingsFilesVaultProps = Pick<
  SettingsPanelProps,
  | "hasVault"
  | "sidebarWidth"
  | "panelWidth"
  | "onResetLayout"
  | "recentVaults"
  | "onRemoveRecent"
  | "onClearRecent"
  | "autoOpenLastVault"
  | "onAutoOpenLastVaultChange"
  | "onMarker"
>;

/** 文件与库的可搜索项（含页签入口）；动态项与下方渲染条件一致。 */
export function filesVaultSearchItems({
  hasVault = false,
  recentVaults = [],
}: {
  hasVault?: boolean;
  recentVaults?: readonly RecentVault[];
} = {}): SettingsSearchItem[] {
  const tab = "files" as const;
  const items: SettingsSearchItem[] = [
    pageSearchItem(tab, "布局、最近打开、启动与类型注册表。"),
  ];
  if (hasVault) {
    items.push({
      id: "layout-reset",
      title: "恢复默认布局",
      description:
        "侧栏 272 px、右栏 264 px；不改文件树与视图分区的其他偏好。",
      tab,
      controlKey: "layout-reset",
    });
  }
  recentVaults.forEach((item, index) => {
    items.push({
      id: `recent-remove-${index}`,
      title: `从最近打开移除 ${item.name}`,
      description: "只从最近打开列表移除这个库，不删除文件夹或笔记。",
      tab,
      controlKey: `recent-remove-${index}`,
    });
  });
  if (recentVaults.length > 0) {
    items.push({
      id: "recent-clear-all",
      title: "清空全部",
      description: "清空最近打开列表，不删除文件夹或笔记；操作前会确认。",
      tab,
      controlKey: "recent-clear-all",
    });
  }
  items.push({
    id: "auto-open-last-vault",
    title: "启动时自动打开上次的库",
    description: "关闭后，每次启动都停在扉页。",
    tab,
    controlKey: "auto-open-last-vault",
  });
  return items;
}

export function SettingsFilesVault({
  hasVault = false,
  sidebarWidth = 272,
  panelWidth = 264,
  onResetLayout,
  recentVaults = [],
  onRemoveRecent,
  onClearRecent,
  autoOpenLastVault = true,
  onAutoOpenLastVaultChange,
  onMarker,
}: SettingsFilesVaultProps) {
  const setAutoOpenLastVault = (on: boolean) => {
    if (on === autoOpenLastVault) return;
    onAutoOpenLastVaultChange?.(on);
    onMarker?.("settings_auto_open_last_vault", { value: on });
  };

  return (
    <>
      <h3 className={styles.heading}>文件与库</h3>

      {hasVault && (
        <div className={styles.group} data-settings-group="layout">
          <div className={styles.groupHead}>布局</div>
          <div className={styles.field}>
            <div className={styles.fieldCopy}>
              <div className={styles.label}>侧栏宽度</div>
              <div className={styles.hint}>拖动侧栏边缘调整。</div>
            </div>
            <output
              className={styles.value}
              data-testid="sidebar-width-value"
              aria-label="侧栏宽度"
            >
              {sidebarWidth} px
            </output>
          </div>
          <div className={styles.field}>
            <div className={styles.fieldCopy}>
              <div className={styles.label}>右栏宽度</div>
              <div className={styles.hint}>拖动右栏边缘调整。</div>
            </div>
            <output
              className={styles.value}
              data-testid="panel-width-value"
              aria-label="右栏宽度"
            >
              {panelWidth} px
            </output>
          </div>
          <div className={styles.field}>
            <div className={styles.fieldCopy}>
              <div className={styles.label}>恢复默认布局</div>
              <div className={styles.hint}>
                侧栏 272 px、右栏 264 px；不改文件树与视图分区的其他偏好。
              </div>
            </div>
            <button
              type="button"
              className={styles.action}
              data-settings-control="layout-reset"
              onClick={() => onResetLayout?.()}
            >
              恢复默认
            </button>
          </div>
        </div>
      )}

      <div className={styles.group} data-settings-group="recent">
        <div className={styles.groupHead}>最近打开</div>
        {recentVaults.length === 0 ? (
          <p className={styles.hint}>还没有最近打开的库。打开库后会出现在这里。</p>
        ) : (
          <>
            <ul className={styles.recentList}>
              {recentVaults.map((item, index) => (
                <li key={item.path} className={styles.recentRow} data-settings-recent>
                  <span className={styles.recentName}>{item.name}</span>
                  <span className={styles.recentTime}>{recentLabel(item.openedAt)}</span>
                  <button
                    type="button"
                    className={styles.action}
                    aria-label={`从最近打开移除 ${item.name}`}
                    data-settings-control={`recent-remove-${index}`}
                    onClick={() => onRemoveRecent?.(item.path)}
                  >
                    移除
                  </button>
                </li>
              ))}
            </ul>
            <div className={styles.field}>
              <div className={styles.fieldCopy}>
                <div className={styles.label}>清空全部</div>
                <div className={styles.hint}>只清空这份列表，不会删除文件夹或笔记。</div>
              </div>
              <button
                type="button"
                className={styles.action}
                data-settings-control="recent-clear-all"
                onClick={() => onClearRecent?.()}
              >
                清空全部
              </button>
            </div>
          </>
        )}
      </div>

      <div className={styles.group} data-settings-group="startup">
        <div className={styles.groupHead}>启动</div>
        <div className={styles.field}>
          <div className={styles.fieldCopy}>
            <div className={styles.label}>启动时自动打开上次的库</div>
            <div className={styles.hint}>关闭后，每次启动都停在扉页。</div>
          </div>
          <button
            type="button"
            role="switch"
            aria-checked={autoOpenLastVault}
            aria-label="启动时自动打开上次的库"
            className={styles.switch}
            data-settings-control="auto-open-last-vault"
            onClick={() => setAutoOpenLastVault(!autoOpenLastVault)}
          >
            <span className={styles.switchTrack} aria-hidden="true">
              <span className={styles.switchKnob} />
            </span>
          </button>
        </div>
      </div>
    </>
  );
}

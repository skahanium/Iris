// 设置 · 关于与诊断页签（v0.16.1 拆分；v0.16.6 扩为「关于与诊断」）。
// 应用信息（名称 / 版本 / 构建·平台）只读；诊断四类只读：本库（库名 + 文档数）、
// 插件（已发现 / 已准入）、安全模式（当前与下次启动）、本机界面偏好项数。
// 「清除界面偏好并重载」只把动作交给 App（确认 → 冲刷保存 → 清 iris.* → 重载）；
// 本组件不读写 localStorage、不 invoke。

import type { SettingsPanelProps } from "../SettingsPanel";
import { pageSearchItem, type SettingsSearchItem } from "./search";
import styles from "../SettingsPanel.module.css";

type SettingsAboutProps = Pick<
  SettingsPanelProps,
  | "version"
  | "build"
  | "platform"
  | "hasVault"
  | "vaultName"
  | "vaultDocCount"
  | "plugins"
  | "pluginsLoaded"
  | "pluginsError"
  | "safeMode"
  | "uiPrefCount"
  | "onClearUiPrefs"
>;

/** 关于与诊断的可搜索项（含页签入口）；只清除动作一个控件。 */
export function aboutSearchItems(): SettingsSearchItem[] {
  return [
    pageSearchItem("about", "应用与诊断信息。"),
    {
      id: "clear-ui-prefs",
      title: "清除界面偏好并重载",
      description:
        "清除外观、最近库、启动开关、布局宽度、文件树与视图分区偏好；不修改库与文档；确认后先保存当前文档再整页重载。",
      tab: "about",
      controlKey: "clear-ui-prefs",
    },
  ];
}

export function SettingsAbout({
  version,
  build,
  platform,
  hasVault = false,
  vaultName = null,
  vaultDocCount = 0,
  plugins = [],
  pluginsLoaded = false,
  pluginsError = null,
  safeMode = null,
  uiPrefCount = null,
  onClearUiPrefs,
}: SettingsAboutProps) {
  const vaultText = hasVault
    ? `${vaultName || "—"} · ${vaultDocCount} 篇文档`
    : "未打开库";
  const pluginText = !hasVault
    ? "未打开库"
    : !pluginsLoaded
      ? "正在读取…"
      : pluginsError
        ? "读取失败"
        : `已发现 ${plugins.length} 个 · 已准入 ${plugins.filter((plugin) => plugin.admitted).length} 个`;
  const safeModeText =
    safeMode === null
      ? "正在读取…"
      : `${safeMode.active ? "生效中" : "未启用"} · ${safeMode.nextLaunch ? "下次启动仍启用" : "下次启动正常"}`;
  const prefsText = uiPrefCount === null ? "无法读取" : `${uiPrefCount} 项`;

  return (
    <>
      <h3 className={styles.heading}>关于与诊断</h3>

      <div className={styles.group} data-settings-group="about-app">
        <div className={styles.groupHead}>应用</div>
        <dl className={styles.about}>
          <div className={styles.aboutRow}>
            <dt>名称</dt>
            <dd>Iris</dd>
          </div>
          <div className={styles.aboutRow}>
            <dt>版本</dt>
            <dd data-testid="about-version">{version || "—"}</dd>
          </div>
          <div className={styles.aboutRow}>
            <dt>构建</dt>
            <dd data-testid="about-build">
              {build || "—"}
              {platform ? ` · ${platform}` : ""}
            </dd>
          </div>
        </dl>
      </div>

      <div className={styles.group} data-settings-group="about-diagnostics">
        <div className={styles.groupHead}>诊断</div>
        <dl className={styles.about}>
          <div className={styles.aboutRow}>
            <dt>本库</dt>
            <dd data-testid="about-vault">{vaultText}</dd>
          </div>
          <div className={styles.aboutRow}>
            <dt>插件</dt>
            <dd data-testid="about-plugins">{pluginText}</dd>
          </div>
          <div className={styles.aboutRow}>
            <dt>安全模式</dt>
            <dd data-testid="about-safe-mode">{safeModeText}</dd>
          </div>
          <div className={styles.aboutRow}>
            <dt>界面偏好</dt>
            <dd data-testid="about-ui-prefs">{prefsText}</dd>
          </div>
        </dl>
      </div>

      <div className={styles.group} data-settings-group="about-clear">
        <div className={styles.groupHead}>清除界面偏好</div>
        <div className={styles.field}>
          <div className={styles.fieldCopy}>
            <div className={styles.label}>回到初始状态</div>
            <div className={styles.hint}>
              {"清除外观、最近库、启动开关、布局宽度、文件树与视图分区偏好；不修改库与文档。清除后界面重载，回到默认外观与扉页。"}
            </div>
          </div>
          <button
            type="button"
            className={styles.action}
            data-settings-control="clear-ui-prefs"
            disabled={!onClearUiPrefs}
            onClick={() => onClearUiPrefs?.()}
          >
            清除界面偏好并重载
          </button>
        </div>
      </div>

      <p className={styles.note}>
        文件是唯一真相，索引是可丢弃缓存。设置只保存在本机应用偏好中，不写入 vault。
      </p>
    </>
  );
}

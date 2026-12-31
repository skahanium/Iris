// 设置 · 插件页签（M6-8H，v0.16.1 拆分）。
// 宿主管理面的入口（`docs/plugins.md` §5）：启停 / 逐项授权与撤销 / 安全模式。
// 数据与动作由 App 注入，这里不 invoke、不自建准入结论。

import type { Capability } from "../../ipc/bindings/Capability";
import type { PluginListEntry } from "../../ipc/bindings/PluginListEntry";
import type { SettingsPanelProps } from "../SettingsPanel";
import { pageSearchItem, type SettingsSearchItem } from "./search";
import styles from "../SettingsPanel.module.css";

/** 能力 wire 名 → 用户可读标签（wire 名仍作等宽副行，便于与 manifest / 授权文件对账）。 */
const CAPABILITY_LABELS: Record<Capability, string> = {
  "fs-read": "读取文件",
  "fs-write": "写入文件",
  network: "访问网络",
  "ui:slot": "状态栏插槽",
  "editor:decorate": "围栏渲染",
  "secure-storage": "密钥存储",
};

type SettingsPluginsProps = Pick<
  SettingsPanelProps,
  | "plugins"
  | "pluginsLoaded"
  | "pluginsError"
  | "hasVault"
  | "safeMode"
  | "onSetPluginEnabled"
  | "onGrantPlugin"
  | "onRevokePlugin"
  | "onSetNextSafeMode"
  | "onUnloadAllPlugins"
  | "onRefreshPlugins"
>;

/** 插件页的可搜索项（含页签入口）；插件项与下方渲染条件、授权状态保持一致。 */
export function pluginSearchItems({
  hasVault = false,
  plugins = [],
  pluginsLoaded = false,
  pluginsError = null,
}: {
  hasVault?: boolean;
  plugins?: PluginListEntry[];
  pluginsLoaded?: boolean;
  pluginsError?: string | null;
} = {}): SettingsSearchItem[] {
  const tab = "plugins" as const;
  const items: SettingsSearchItem[] = [
    pageSearchItem(tab, "插件管理与安全模式。"),
  ];
  if (hasVault) {
    items.push({
      id: "plugin-refresh",
      title: "重新读取插件列表",
      description: "重新读取插件目录与启用状态；不安装、不卸载。",
      tab,
      controlKey: "plugin-refresh",
    });
  }
  if (hasVault && pluginsLoaded && !pluginsError) {
    for (const plugin of plugins) {
      if (!plugin.admitted) continue;
      items.push({
        id: `plugin-enabled-${plugin.pluginId}`,
        title: `启用 ${plugin.pluginId}`,
        description: plugin.enabled
          ? "当前已启用；点击停用。只影响该插件是否加载。"
          : "当前已停用；点击启用。只影响该插件是否加载。",
        tab,
        controlKey: `plugin-enabled-${plugin.pluginId}`,
      });
      for (const capability of plugin.declared) {
        const granted = plugin.granted.includes(capability);
        const effective = plugin.effective.includes(capability);
        const label = CAPABILITY_LABELS[capability] ?? capability;
        const key = `plugin-${granted ? "revoke" : "grant"}-${plugin.pluginId}-${capability}`;
        items.push({
          id: key,
          title: `${label} · ${plugin.pluginId}`,
          description: `能力 ${capability}；当前${
            granted
              ? effective
                ? "已授权且生效（点击撤销）"
                : "已授权但未生效（插件已停用，点击撤销）"
              : "未授权（点击授权）"
          }。`,
          tab,
          controlKey: key,
        });
      }
    }
  }
  items.push(
    {
      id: "safe-mode-next-launch",
      title: "下次以安全模式启动",
      description: "下次启动不加载任何插件；不改写启用状态。",
      tab,
      controlKey: "safe-mode-next-launch",
    },
    {
      id: "safe-mode-unload-all",
      title: "立即卸载全部插件",
      description:
        "停用全部插件并清空本库的插件密钥；启用状态与授权不变，本次会话不再加载插件。",
      tab,
      controlKey: "safe-mode-unload-all",
    },
  );
  return items;
}

export function SettingsPlugins({
  plugins = [],
  pluginsLoaded = false,
  pluginsError = null,
  hasVault = false,
  safeMode = null,
  onSetPluginEnabled,
  onGrantPlugin,
  onRevokePlugin,
  onSetNextSafeMode,
  onUnloadAllPlugins,
  onRefreshPlugins,
}: SettingsPluginsProps) {
  return (
    <>
      <div className={styles.tabHead}>
        <h3 className={styles.heading}>插件</h3>
        {hasVault && (
          <button
            type="button"
            className={styles.action}
            data-settings-control="plugin-refresh"
            disabled={!onRefreshPlugins}
            onClick={() => onRefreshPlugins?.()}
          >
            重新读取插件列表
          </button>
        )}
      </div>

      {safeMode?.active && (
        <p className={styles.banner} role="status">
          当前处于安全模式：插件不加载、不执行、不贡献。
          {safeMode.nextLaunch ? "已设置下次启动仍以安全模式启动。" : ""}
        </p>
      )}

      {pluginsError && (
        <p className={styles.error} role="alert">
          {pluginsError}
        </p>
      )}

      {!hasVault ? (
        <p className={styles.note}>打开 vault 后可管理插件。</p>
      ) : !pluginsLoaded ? (
        <p className={styles.note}>正在读取插件列表…</p>
      ) : pluginsError ? null : plugins.length === 0 ? (
        <p className={styles.note} data-testid="plugins-empty">
          {"此 vault 没有插件。插件放在 vault 的 plugins/<id>/ 目录（清单为 manifest.json），启用状态在 vault 根 iris.yaml 的 plugins.enabled；零插件时 Iris 完整可用，本页不提供安装与卸载。"}
        </p>
      ) : (
        <div className={styles.group}>
          <div className={styles.groupHead}>已发现的插件</div>
          {plugins.map((plugin) => (
            <div
              key={plugin.pluginId}
              className={styles.plugin}
              data-plugin-id={plugin.pluginId}
            >
              <div className={styles.pluginHead}>
                <div className={styles.fieldCopy}>
                  <div className={styles.pluginId}>{plugin.pluginId}</div>
                  <div className={styles.hint}>
                    {plugin.admitted
                      ? plugin.enabled
                        ? "已启用 · 已准入"
                        : "已停用 · 已准入"
                      : `未准入：${plugin.refusal ?? "manifest 无效"}`}
                  </div>
                </div>
                {plugin.admitted && (
                  <button
                    type="button"
                    role="switch"
                    aria-checked={plugin.enabled}
                    aria-label={`启用 ${plugin.pluginId}`}
                    className={styles.switch}
                    data-settings-control={`plugin-enabled-${plugin.pluginId}`}
                    onClick={() => onSetPluginEnabled?.(plugin.pluginId, !plugin.enabled)}
                  >
                    <span className={styles.switchTrack} aria-hidden="true">
                      <span className={styles.switchKnob} />
                    </span>
                  </button>
                )}
              </div>
              {plugin.admitted && plugin.declared.length > 0 && (
                <ul className={styles.capList}>
                  {plugin.declared.map((capability) => {
                    const granted = plugin.granted.includes(capability);
                    const effective = plugin.effective.includes(capability);
                    return (
                      <li key={capability} className={styles.capRow}>
                        <span className={styles.capLabel}>
                          {CAPABILITY_LABELS[capability] ?? capability}
                          <span className={styles.capWire}>{capability}</span>
                        </span>
                        <span className={styles.capState}>
                          {granted
                            ? effective
                              ? "已授权 · 生效"
                              : "已授权 · 未生效（插件已停用）"
                            : "未授权"}
                        </span>
                        <button
                          type="button"
                          className={styles.action}
                          data-settings-control={`plugin-${
                            granted ? "revoke" : "grant"
                          }-${plugin.pluginId}-${capability}`}
                          onClick={() =>
                            granted
                              ? onRevokePlugin?.(plugin.pluginId, capability)
                              : onGrantPlugin?.(plugin.pluginId, capability)
                          }
                        >
                          {granted ? "撤销" : "授权"}
                        </button>
                      </li>
                    );
                  })}
                </ul>
              )}
            </div>
          ))}
        </div>
      )}

      <div className={styles.group}>
        <div className={styles.groupHead}>安全模式</div>
        <div className={styles.field}>
          <div className={styles.fieldCopy}>
            <div className={styles.label}>下次以安全模式启动</div>
            <div className={styles.hint}>下次启动不加载任何插件；不改写启用状态。</div>
          </div>
          <button
            type="button"
            role="switch"
            aria-checked={safeMode?.nextLaunch ?? false}
            aria-label="下次以安全模式启动"
            className={styles.switch}
            data-settings-control="safe-mode-next-launch"
            onClick={() => onSetNextSafeMode?.(!(safeMode?.nextLaunch ?? false))}
          >
            <span className={styles.switchTrack} aria-hidden="true">
              <span className={styles.switchKnob} />
            </span>
          </button>
        </div>
        <div className={styles.field}>
          <div className={styles.fieldCopy}>
            <div className={styles.label}>立即卸载全部</div>
            <div className={styles.hint}>
              停用全部插件并清空本库的插件密钥；启用状态与授权不变，本次会话不再加载插件。
            </div>
          </div>
          <button
            type="button"
            className={styles.action}
            data-settings-control="safe-mode-unload-all"
            onClick={() => onUnloadAllPlugins?.()}
          >
            立即卸载全部
          </button>
        </div>
      </div>

      <p className={styles.note}>
        插件是可选能力：零插件时 Iris 完整可用。启用不等于授权，能力逐项授权、随时可撤销。
      </p>
    </>
  );
}

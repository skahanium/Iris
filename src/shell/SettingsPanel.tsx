// 设置面板薄壳（M2 S1，spec §3.5 / 设计屏 6；v0.16.1 拆为薄壳 + 页签组件）。
// 只保留 Modal、nav、页签切换、几何 marker 与 props 汇总；外观 / 文件与库 /
// 索引与维护 / 命令与快捷键 / 插件 / 关于与诊断六页签分别在 settings/ 下的组件里。
// 面板仍是薄壳：数据与动作都由 App 注入，这里不 invoke、不自建准入结论。浮层语言
// 复用共享 Modal：半透明墨色遮罩、焦点陷阱、Esc 关闭。

import { useEffect, useId, useRef, useState } from "react";
import { Modal } from "./Modal";
import type { Appearance } from "./appearance";
import type { RecentVault } from "./recentVaults";
import type { ParseErrorItem } from "./StatusBar";
import type { Capability } from "../ipc/bindings/Capability";
import type { CommandDescriptor } from "../ipc/bindings/CommandDescriptor";
import type { IndexStatus } from "../ipc/bindings/IndexStatus";
import type { PluginListEntry } from "../ipc/bindings/PluginListEntry";
import type { PluginSafeModeState } from "../ipc/bindings/PluginSafeModeState";
import type { TypesSnapshot } from "../ipc/bindings/TypesSnapshot";
import { SettingsAbout } from "./settings/SettingsAbout";
import { SettingsAppearance } from "./settings/SettingsAppearance";
import { SettingsCommands } from "./settings/SettingsCommands";
import { SettingsFilesVault } from "./settings/SettingsFilesVault";
import { SettingsIndex } from "./settings/SettingsIndex";
import { SettingsPlugins } from "./settings/SettingsPlugins";
import { SettingsTypeRegistry } from "./settings/SettingsTypeRegistry";
import styles from "./SettingsPanel.module.css";

export type IndexTaskId = "index.rebuild" | "index.verify";

/** 索引长任务状态（App 持有；顶部进度条与设置页共用同一份）。 */
export interface IndexTaskState {
  id: IndexTaskId;
  label: string;
  runId: string;
  done: number;
  total: number;
  cancelling: boolean;
}

export interface SettingsPanelProps {
  open: boolean;
  prefs: Appearance;
  version: string;
  build: string;
  platform: string;
  /** 偏好读取/写入失败的提示；null 表示正常。 */
  error: string | null;
  onChange: (patch: Partial<Appearance>) => void;
  /** 启动时自动打开上次的库（应用级偏好，默认开启）。 */
  autoOpenLastVault?: boolean;
  onAutoOpenLastVaultChange?: (value: boolean) => void;
  /** 文件与库页签：侧栏 / 右栏当前宽度（只读展示）与布局动作。 */
  sidebarWidth?: number;
  panelWidth?: number;
  onResetLayout?: () => void;
  /** 最近打开的库（只读展示名称与相对时间，不显示路径）。 */
  recentVaults?: readonly RecentVault[];
  onRemoveRecent?: (path: string) => void;
  onClearRecent?: () => void;
  /** 文件与库 · 类型注册表：只读快照与加载态（App 注入；面板不 invoke）。 */
  types?: TypesSnapshot | null;
  typesError?: string | null;
  typesLoaded?: boolean;
  typesMalformed?: boolean;
  /** 索引与维护页签：索引状态、解析错误与索引长任务（数据与动作都由 App 注入）。 */
  indexInfo?: IndexStatus | null;
  parseErrors?: readonly ParseErrorItem[];
  longTask?: IndexTaskState | null;
  /** 先走与命令面板同一套确认，再启动长任务。 */
  onStartIndexTask?: (id: IndexTaskId) => void;
  onCancelIndexTask?: () => void;
  /** 命令与快捷键页签：原始 command_list 清单（null 表示尚未读取）。 */
  commands?: readonly CommandDescriptor[] | null;
  /** 关于与诊断页签：本库信息与界面偏好项数（App 注入；面板不直接读 localStorage）。 */
  vaultName?: string | null;
  vaultDocCount?: number;
  uiPrefCount?: number | null;
  onClearUiPrefs?: () => void;
  onClose: () => void;
  onMarker?: (step: string, data?: unknown) => void;
  /** M6-8H：插件管理（宿主管理面）。缺省视为未开库、无插件。 */
  plugins?: PluginListEntry[];
  /** 列表是否已拉取过（未拉取时显示读取中，而不是「没有插件」）。 */
  pluginsLoaded?: boolean;
  pluginsError?: string | null;
  hasVault?: boolean;
  /** 安全模式状态；null 表示尚未拉到（入口仍可用，按「未挂起」呈现）。 */
  safeMode?: PluginSafeModeState | null;
  onSetPluginEnabled?: (pluginId: string, enabled: boolean) => void;
  onGrantPlugin?: (pluginId: string, capability: Capability) => void;
  onRevokePlugin?: (pluginId: string, capability: Capability) => void;
  onSetNextSafeMode?: (enabled: boolean) => void;
  onUnloadAllPlugins?: () => void;
  onRefreshPlugins?: () => void;
}

type Tab = "appearance" | "files" | "index" | "commands" | "plugins" | "about";

export function SettingsPanel({
  open,
  prefs,
  version,
  build,
  platform,
  error,
  onChange,
  autoOpenLastVault = true,
  onAutoOpenLastVaultChange,
  sidebarWidth = 272,
  panelWidth = 264,
  onResetLayout,
  recentVaults = [],
  onRemoveRecent,
  onClearRecent,
  types = null,
  typesError = null,
  typesLoaded = false,
  typesMalformed = false,
  indexInfo = null,
  parseErrors = [],
  longTask = null,
  onStartIndexTask,
  onCancelIndexTask,
  commands = null,
  vaultName = null,
  vaultDocCount = 0,
  uiPrefCount = null,
  onClearUiPrefs,
  onClose,
  onMarker,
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
}: SettingsPanelProps) {
  const [tab, setTab] = useState<Tab>("appearance");
  const titleId = useId();
  const markerRef = useRef(onMarker);
  markerRef.current = onMarker;

  // E1 仅：输出控件视口矩形，验收脚本不依赖 Tab 顺序。
  useEffect(() => {
    if (!open || !markerRef.current) return;
    let tries = 0;
    const rect = (el: Element) => {
      const r = el.getBoundingClientRect();
      return { x: r.x, y: r.y, w: r.width, h: r.height };
    };
    const measure = () => {
      const controls = Array.from(
        document.querySelectorAll<HTMLElement>("[data-settings-control]"),
      ).map((el) => ({
        key: el.dataset.settingsControl ?? "",
        ...rect(el),
      }));
      const panelEl = document.querySelector<HTMLElement>("[data-modal]");
      const panel = panelEl ? rect(panelEl) : null;
      if (controls.length === 0 && tries < 10) {
        tries += 1;
        requestAnimationFrame(measure);
        return;
      }
      void markerRef.current?.("settings_geometry", {
        tab,
        viewport: { w: window.innerWidth, h: window.innerHeight },
        panel,
        controls,
      });
    };
    const frame = requestAnimationFrame(measure);
    // 浮层有 160ms 进入动画；动画结束再量一次，避免 E1 点到缩放中的坐标。
    const settled = setTimeout(measure, 240);
    return () => {
      cancelAnimationFrame(frame);
      clearTimeout(settled);
    };
  }, [open, tab]);

  return (
    <Modal
      open={open}
      onClose={onClose}
      labelledBy={titleId}
      className={styles.panel}
      testId="settings-panel"
    >
      <div className={styles.layout}>
        <nav className={styles.nav} aria-label="设置分类">
          <h2 id={titleId} className={styles.title}>
            设置
          </h2>
          <button
            type="button"
            className={styles.navItem}
            aria-current={tab === "appearance" ? "page" : undefined}
            data-settings-control="nav-appearance"
            onClick={() => setTab("appearance")}
          >
            外观
          </button>
          <button
            type="button"
            className={styles.navItem}
            aria-current={tab === "files" ? "page" : undefined}
            data-settings-control="nav-files"
            onClick={() => setTab("files")}
          >
            文件与库
          </button>
          <button
            type="button"
            className={styles.navItem}
            aria-current={tab === "index" ? "page" : undefined}
            data-settings-control="nav-index"
            onClick={() => setTab("index")}
          >
            索引与维护
          </button>
          <button
            type="button"
            className={styles.navItem}
            aria-current={tab === "commands" ? "page" : undefined}
            data-settings-control="nav-commands"
            onClick={() => setTab("commands")}
          >
            命令与快捷键
          </button>
          <button
            type="button"
            className={styles.navItem}
            aria-current={tab === "plugins" ? "page" : undefined}
            data-settings-control="nav-plugins"
            onClick={() => setTab("plugins")}
          >
            插件
          </button>
          <button
            type="button"
            className={styles.navItem}
            aria-current={tab === "about" ? "page" : undefined}
            data-settings-control="nav-about"
            onClick={() => setTab("about")}
          >
            关于与诊断
          </button>
        </nav>

        <section className={styles.body} aria-labelledby={titleId}>
          {error && (
            <p className={styles.error} role="alert">
              {error}
            </p>
          )}

          {tab === "appearance" ? (
            <SettingsAppearance
              prefs={prefs}
              onChange={onChange}
              onMarker={onMarker}
            />
          ) : tab === "files" ? (
            <>
              <SettingsFilesVault
                hasVault={hasVault}
                sidebarWidth={sidebarWidth}
                panelWidth={panelWidth}
                onResetLayout={onResetLayout}
                recentVaults={recentVaults}
                onRemoveRecent={onRemoveRecent}
                onClearRecent={onClearRecent}
                autoOpenLastVault={autoOpenLastVault}
                onAutoOpenLastVaultChange={onAutoOpenLastVaultChange}
                onMarker={onMarker}
              />
              <SettingsTypeRegistry
                hasVault={hasVault}
                types={types}
                typesError={typesError}
                typesLoaded={typesLoaded}
                typesMalformed={typesMalformed}
              />
            </>
          ) : tab === "index" ? (
            <SettingsIndex
              hasVault={hasVault}
              indexInfo={indexInfo}
              parseErrors={parseErrors}
              longTask={longTask}
              onStartIndexTask={onStartIndexTask}
              onCancelIndexTask={onCancelIndexTask}
            />
          ) : tab === "commands" ? (
            <SettingsCommands commands={commands} />
          ) : tab === "plugins" ? (
            <SettingsPlugins
              plugins={plugins}
              pluginsLoaded={pluginsLoaded}
              pluginsError={pluginsError}
              hasVault={hasVault}
              safeMode={safeMode}
              onSetPluginEnabled={onSetPluginEnabled}
              onGrantPlugin={onGrantPlugin}
              onRevokePlugin={onRevokePlugin}
              onSetNextSafeMode={onSetNextSafeMode}
              onUnloadAllPlugins={onUnloadAllPlugins}
              onRefreshPlugins={onRefreshPlugins}
            />
          ) : (
            <SettingsAbout
              version={version}
              build={build}
              platform={platform}
              hasVault={hasVault}
              vaultName={vaultName}
              vaultDocCount={vaultDocCount}
              plugins={plugins}
              pluginsLoaded={pluginsLoaded}
              pluginsError={pluginsError}
              safeMode={safeMode}
              uiPrefCount={uiPrefCount}
              onClearUiPrefs={onClearUiPrefs}
            />
          )}
        </section>
      </div>
    </Modal>
  );
}

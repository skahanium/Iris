// 设置面板薄壳（M2 S1，spec §3.5 / 设计屏 6；v0.16.1 拆为薄壳 + 页签组件）。
// 只保留 Modal、nav、页签切换、几何 marker 与 props 汇总；外观 / 文件与库 /
// 索引与维护 / 命令与快捷键 / 插件 / 关于与诊断六页签分别在 settings/ 下的组件里。
// 面板仍是薄壳：数据与动作都由 App 注入，这里不 invoke、不自建准入结论。浮层语言
// 复用共享 Modal：半透明墨色遮罩、焦点陷阱、Esc 关闭。
// v0.16.8：nav 底部加搜索框；可搜索项由各页签组件导出、这里汇总。查询非空时
// `.body` 展示结果，Esc 先清空查询（由本面板接管，Modal 的 Esc 关闭让位）。

import { useEffect, useId, useMemo, useRef, useState } from "react";
import { Modal } from "./Modal";
import { SearchIcon } from "./icons";
import type { Appearance } from "./appearance";
import type { RecentVault } from "./recentVaults";
import type { ParseErrorItem } from "./StatusBar";
import { imeGraceActive } from "../shared/ime";
import type { Capability } from "../ipc/bindings/Capability";
import type { CommandDescriptor } from "../ipc/bindings/CommandDescriptor";
import type { IndexStatus } from "../ipc/bindings/IndexStatus";
import type { PluginListEntry } from "../ipc/bindings/PluginListEntry";
import type { PluginSafeModeState } from "../ipc/bindings/PluginSafeModeState";
import type { TypesSnapshot } from "../ipc/bindings/TypesSnapshot";
import { SettingsAbout, aboutSearchItems } from "./settings/SettingsAbout";
import {
  SettingsAppearance,
  appearanceSearchItems,
} from "./settings/SettingsAppearance";
import {
  SettingsCommands,
  commandsSearchItems,
} from "./settings/SettingsCommands";
import {
  SettingsFilesVault,
  filesVaultSearchItems,
} from "./settings/SettingsFilesVault";
import { SettingsIndex, indexSearchItems } from "./settings/SettingsIndex";
import { SettingsPlugins, pluginSearchItems } from "./settings/SettingsPlugins";
import { SettingsTypeRegistry } from "./settings/SettingsTypeRegistry";
import {
  SETTINGS_TAB_LABELS,
  matchSettingsItems,
  type SettingsSearchItem,
  type SettingsTab,
} from "./settings/search";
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

type Tab = SettingsTab;

export interface SettingsSearchIndexOptions {
  hasVault?: boolean;
  recentVaults?: readonly RecentVault[];
  longTask?: IndexTaskState | null;
  plugins?: PluginListEntry[];
  pluginsLoaded?: boolean;
  pluginsError?: string | null;
}

/**
 * 汇总六页签组件导出的可搜索项，顺序固定为页签顺序
 *（外观 → 文件与库 → 索引与维护 → 命令与快捷键 → 插件 → 关于与诊断）。
 */
export function buildSettingsSearchItems({
  hasVault = false,
  recentVaults = [],
  longTask = null,
  plugins = [],
  pluginsLoaded = false,
  pluginsError = null,
}: SettingsSearchIndexOptions = {}): SettingsSearchItem[] {
  return [
    ...appearanceSearchItems(),
    ...filesVaultSearchItems({ hasVault, recentVaults }),
    ...indexSearchItems({ hasVault, longTask }),
    ...commandsSearchItems(),
    ...pluginSearchItems({ hasVault, plugins, pluginsLoaded, pluginsError }),
    ...aboutSearchItems(),
  ];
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
  const [query, setQuery] = useState("");
  const titleId = useId();
  const markerRef = useRef(onMarker);
  markerRef.current = onMarker;
  const closeRef = useRef(onClose);
  closeRef.current = onClose;
  const pendingTargetRef = useRef<string | null>(null);
  const searching = query.trim() !== "";

  const searchItems = useMemo(
    () =>
      buildSettingsSearchItems({
        hasVault,
        recentVaults,
        longTask,
        plugins,
        pluginsLoaded,
        pluginsError,
      }),
    [hasVault, recentVaults, longTask, plugins, pluginsLoaded, pluginsError],
  );
  const results = matchSettingsItems(searchItems, query);

  // 关闭后清空搜索：再次打开回到当前页签，而不是残留上一次结果。
  useEffect(() => {
    if (!open) {
      setQuery("");
      pendingTargetRef.current = null;
    }
  }, [open]);

  // Esc 语义（v0.16.8）：查询非空只清空查询；查询为空（含仅空白）才关闭面板。
  // Modal 的 Esc 关闭由 dismissOnEsc={false} 让出，这里统一接管（含焦点不在搜索框时）。
  useEffect(() => {
    if (!open) return;
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key !== "Escape") return;
      if (event.isComposing || imeGraceActive()) return;
      event.preventDefault();
      event.stopPropagation();
      if (query.trim() !== "") {
        setQuery("");
        return;
      }
      closeRef.current?.();
    };
    document.addEventListener("keydown", onKeyDown, true);
    return () => document.removeEventListener("keydown", onKeyDown, true);
  }, [open, query]);

  // 结果点击：内容渲染完成后定位到对应控件一次（滚动入视口 + 可聚焦时聚焦）。
  useEffect(() => {
    if (!open) return;
    const target = pendingTargetRef.current;
    if (!target) return;
    const el = Array.from(
      document.querySelectorAll<HTMLElement>("[data-settings-control]"),
    ).find((node) => node.dataset.settingsControl === target);
    pendingTargetRef.current = null;
    if (!el) return;
    el.scrollIntoView?.({ block: "center" });
    el.focus({ preventScroll: true });
  }, [open, tab, query]);

  const selectTab = (next: Tab) => {
    pendingTargetRef.current = null;
    setTab(next);
    setQuery("");
  };

  const jumpTo = (item: SettingsSearchItem) => {
    pendingTargetRef.current = item.controlKey;
    setTab(item.tab);
    setQuery("");
  };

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
      dismissOnEsc={false}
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
            onClick={() => selectTab("appearance")}
          >
            外观
          </button>
          <button
            type="button"
            className={styles.navItem}
            aria-current={tab === "files" ? "page" : undefined}
            data-settings-control="nav-files"
            onClick={() => selectTab("files")}
          >
            文件与库
          </button>
          <button
            type="button"
            className={styles.navItem}
            aria-current={tab === "index" ? "page" : undefined}
            data-settings-control="nav-index"
            onClick={() => selectTab("index")}
          >
            索引与维护
          </button>
          <button
            type="button"
            className={styles.navItem}
            aria-current={tab === "commands" ? "page" : undefined}
            data-settings-control="nav-commands"
            onClick={() => selectTab("commands")}
          >
            命令与快捷键
          </button>
          <button
            type="button"
            className={styles.navItem}
            aria-current={tab === "plugins" ? "page" : undefined}
            data-settings-control="nav-plugins"
            onClick={() => selectTab("plugins")}
          >
            插件
          </button>
          <button
            type="button"
            className={styles.navItem}
            aria-current={tab === "about" ? "page" : undefined}
            data-settings-control="nav-about"
            onClick={() => selectTab("about")}
          >
            关于与诊断
          </button>
          <div className={styles.searchBox}>
            <SearchIcon size={14} className={styles.searchIcon} />
            <input
              type="search"
              className={styles.searchInput}
              value={query}
              onChange={(event) => setQuery(event.target.value)}
              placeholder="搜索设置"
              aria-label="搜索设置"
              data-settings-control="settings-search"
              autoComplete="off"
              spellCheck={false}
            />
          </div>
        </nav>

        <section className={styles.body} aria-labelledby={titleId}>
          {error && (
            <p className={styles.error} role="alert">
              {error}
            </p>
          )}

          {searching ? (
            <div data-testid="settings-search-results">
              <h3 className={styles.heading}>搜索结果</h3>
              {results.length === 0 ? (
                <p
                  className={styles.note}
                  data-testid="settings-search-empty"
                  role="status"
                >
                  没有匹配的设置项。试试更短的关键词，例如「字号」「索引」或「插件」。
                </p>
              ) : (
                <ul className={styles.searchResultList}>
                  {results.map((item) => (
                    <li key={item.id}>
                      <button
                        type="button"
                        className={styles.searchResult}
                        data-settings-search-result={item.controlKey}
                        onClick={() => jumpTo(item)}
                      >
                        <span className={styles.searchResultHead}>
                          <span className={styles.searchResultTitle}>
                            {item.title}
                          </span>
                          <span className={styles.searchResultTab}>
                            {SETTINGS_TAB_LABELS[item.tab]}
                          </span>
                        </span>
                        <span className={styles.searchResultDesc}>
                          {item.description}
                        </span>
                      </button>
                    </li>
                  ))}
                </ul>
              )}
            </div>
          ) : tab === "appearance" ? (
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

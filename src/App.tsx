import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import type { CSSProperties } from "react";
import { open, confirm as dialogConfirm } from "@tauri-apps/plugin-dialog";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { CommandPalette } from "./shell/CommandPalette";
import { UnifiedSearch } from "./shell/UnifiedSearch";
import { SettingsPanel, type IndexTaskState } from "./shell/SettingsPanel";
import { ViewPane } from "./shell/ViewPane";
import {
  applyAppearance,
  DEFAULT_APPEARANCE,
  loadAppearance,
  saveAppearance,
  withAppearancePatch,
  type Appearance,
} from "./shell/appearance";
import { PathDialog } from "./shell/PathDialog";
import { registerBundledFonts } from "./shell/bundledFonts";
import { EditorRail } from "./shell/EditorRail";
import { ExportDialog } from "./shell/ExportDialog";
import { StatusBar } from "./shell/StatusBar";
import { TopBar } from "./shell/TopBar";
import { installAppMenu } from "./shell/appMenu";
import { usePlatform } from "./shell/platform";
import { hintKey } from "./shell/shortcutLabel";
import {
  addTab,
  closeTab as closeTabState,
  remapTab,
  tabTitle,
  type DocTab,
} from "./shell/tabs";
import { imeGraceActive } from "./shared/ime";
import { UI_COPY } from "./shell/copy";
import { BacklinksPanel, type PanelTab } from "./shell/BacklinksPanel";
import { createOutlineOffsetStore, type OutlineOffsetStore } from "./shell/outlineOffset";
import { createDanglingScheduler, type DanglingScheduler } from "./shell/danglingRefresh";
import { sameLinkViewMap, sameStringMap, sameStringSet } from "./shell/linkRefs";
import { ScopedErrorBoundary } from "./shell/ScopedErrorBoundary";
import {
  COMPACT_MAX,
  CONTENT_MIN,
  NARROW_MAX,
  PANEL_MAX,
  PANEL_MIN,
  SIDEBAR_MAX,
  SIDEBAR_MIN,
} from "./shell/breakpoints";
import { AlertIcon } from "./shell/icons";
import { forgetVault, loadRecentVaults, rememberVault } from "./shell/recentVaults";
import { Launcher } from "./shell/Launcher";
import { PropertiesPanel } from "./shell/PropertiesPanel";
import { usePropertiesPanel } from "./shell/usePropertiesPanel";
import type { PropValue } from "./shell/properties";
import { buildCommandContext } from "./shell/commandContext";
import { paletteCommands } from "./shell/commandPaletteModel";
import {
  openLinkCompletion,
  sanitizeTransientWikilinks,
  type LinkCompletionDeps,
} from "./editor/linkCompletion";
import { FileTree } from "./shell/FileTree";
import { Resizer } from "./shell/Resizer";
import { motionMs } from "./shell/motion";
import { useMediaQuery } from "./shell/useMediaQuery";
import { useDocSession, type DocSession } from "./shell/useDocumentSession";
import { useDocumentState } from "./shell/useDocumentState";
import { usePanelState } from "./shell/usePanelState";
import { useViewState } from "./shell/useViewState";
import { usePanelQueries } from "./shell/usePanelQueries";
import {
  AUTO_OPEN_LAST_VAULT_DEFAULT,
  AUTO_OPEN_LAST_VAULT_KEY,
  clearUiPrefs,
  countUiPrefs,
  loadBoolPref,
  loadNumberPref,
  saveBoolPref,
  saveNumberPref,
} from "./shell/prefs";
import { reloadPage } from "./shell/reload";
import type { FileEntry } from "./ipc/bindings/FileEntry";
import { ConflictDialog } from "./shell/ConflictDialog";
import { DocEditor } from "./editor/DocEditor";
import { renderMermaidSvg } from "./editor/renderMermaid";
import {
  EMPTY_PLUGIN_ADMISSION,
  loadFenceRendererRegistryFromAdmission,
} from "./editor/fenceRenderers";
import type { PluginFenceBindings } from "./editor/pluginFence";
import { dialectField } from "./editor/longformViews";
import { normalizeParagraphs } from "./editor/normalizeParagraphs";
import {
  lastTableActionError,
  runTableAction,
  tableUiEffect,
  TABLE_COMMAND_ACTIONS,
  hasTableTarget,
  type TableAction,
} from "./editor/tableViews";
import { SaveCoordinator, saveBeforeClose } from "./editor/autosave";
import { errorText } from "./shared/errorText";
import { statusBarSlotsFromAdmission } from "./shell/pluginSlots";
import { bindShortcuts } from "./shell/keymap";
import { flushBeforeNavigate } from "./shell/navigation";
import { discardBlankDoc, isUntitledPath, untitledName } from "./shell/blankDoc";
import { invalidNamePaths } from "./shell/readonly";
import {
  assetUrl,
  backlinksFor,
  blockAt,
  blockGet,
  blockGetById,
  cancelCommand,
  docList,
  docSaveExecutor,
  executeCommand,
  saveAsset,
  indexErrors,
  indexStatus,
  linkCandidates,
  linksForSource,
  fileList,
  invalidLinks,
  listCommands,
  missingAssets,
  moveDoc,
  newRunId,
  outline,
  readDoc,
  renameDoc,
  rewriteLinks,
  setPropertyAndSync,
  typesGet,
  toAssetSrc,
  viewQuery,
  viewsList,
  pluginAdmission,
  pluginRender,
  pluginSafeModeApply,
  pluginSafeModeState,
  pluginSlotActivate,
} from "./ipc/commands";
import { testConfig, testMarker, type TestConfig } from "./ipc/testHooks";
import { listenKernel } from "./ipc/events";
import type { IndexStatus } from "./ipc/bindings/IndexStatus";
import type { PluginAdmission } from "./ipc/bindings/PluginAdmission";
import type { PluginListEntry } from "./ipc/bindings/PluginListEntry";
import type { PluginSafeModeState } from "./ipc/bindings/PluginSafeModeState";
import type { CommandDescriptor } from "./ipc/bindings/CommandDescriptor";
import type { DocContent } from "./ipc/bindings/DocContent";
import type { DocMeta } from "./ipc/bindings/DocMeta";
import type { LinkRecord } from "./ipc/bindings/LinkRecord";
import type { OutlineItem } from "./ipc/bindings/OutlineItem";
import type { VaultInfo } from "./ipc/bindings/VaultInfo";
import type { TypesSnapshot } from "./ipc/bindings/TypesSnapshot";
import type { ScanWarning } from "./ipc/bindings/ScanWarning";
import type { SearchHit } from "./ipc/bindings/SearchHit";
import type { RenameResult } from "./ipc/bindings/RenameResult";
import { EditorView } from "@codemirror/view";
import styles from "./App.module.css";

type ToastKind = "info" | "error";

/**
 * 退出前 best-effort 销毁空白文档的时序上限（v0.12.17）：读盘 / 删除的 IPC 万一挂住，
 * 也绝不能把关窗卡住——超时即放行去关窗，剩余删除随进程退出自然中止（文件留着，下次启动仍可清理）。
 */
const DISCARD_BEFORE_QUIT_MS = 1500;

/** 嵌入只读预览的内容上限：超出截断并标注（S4 已知边界，完整内容回目标文档看）。 */
function truncateEmbed(text: string, maxLines = 80, maxChars = 2000): string {
  // 行尾 ID 是徽记（spec §2.3），不进嵌入正文。
  const stripped = text.replace(/[ \t]\^[a-z0-9]{5}[ \t]*$/u, "");
  const lines = stripped.split("\n");
  if (lines.length <= maxLines && stripped.length <= maxChars) return stripped;
  const kept = lines.slice(0, maxLines).join("\n");
  const body = kept.length > maxChars ? kept.slice(0, maxChars) : kept;
  return `${body}\n…（嵌入内容已截断）`;
}

/**
 * 图片资源解析（architecture §3 外壳模块边界）：editor 不 import ipc 的值，由根组件
 * 注入。模块级稳定身份——longformViews 的资源缓存按解析器分桶，换身份会清空缓存。
 */
async function resolveAssetForEditor(rel: string): Promise<string | null> {
  const abs = await assetUrl(rel);
  return abs ? toAssetSrc(abs) : null;
}

/** `[[` 补全的跨层依赖：同一组引用按次传入，供 DocEditor 构造补全扩展。 */
const LINK_COMPLETION_DEPS: LinkCompletionDeps = { executeCommand, linkCandidates };

export default function App() {
  const [commands, setCommands] = useState<CommandDescriptor[]>([]);
  /** v0.16.5：原始 command_list 清单（设置页只读展示，不受面板可见性策略影响）。 */
  const [allCommands, setAllCommands] = useState<CommandDescriptor[] | null>(null);
  /**
   * 三个调用点（挂载、openPalette、上下文 effect）共享同一写入：
   * 原始清单供设置页，paletteCommands 过滤后的清单供命令面板，避免两处口径漂移。
   */
  const applyCommandList = useCallback((items: CommandDescriptor[]) => {
    setAllCommands(items);
    setCommands(paletteCommands(items));
  }, []);
  const [paletteOpen, setPaletteOpen] = useState(false);
  /** 面板里当前上下文不可执行的命令（光标不在表格里时的 table.*）：灰显不隐藏。 */
  const [paletteUnavailable, setPaletteUnavailable] = useState<ReadonlySet<string>>(
    () => new Set(),
  );
  const {
    panelOpen,
    setPanelOpen,
    panelMounted,
    setPanelMounted,
    panelClosing,
    setPanelClosing,
    panelTab,
    setPanelTab,
    danglingRaws,
    setDanglingRaws,
    linkViewMap,
    setLinkViewMap,
    missingAssetMap,
    setMissingAssetMap,
    invalidLinkMap,
    setInvalidLinkMap,
    preserveRaw,
    setPreserveRaw,
    propertyWriting,
    setPropertyWriting,
  } = usePanelState();
  const [fileEntries, setFileEntries] = useState<FileEntry[]>([]);
  const [fileFolders, setFileFolders] = useState<string[]>([]);
  const [fileWarnings, setFileWarnings] = useState<ScanWarning[]>([]);
  // 缺省宽度与 tokens.css 的 --sidebar-w / --panel-w 必须一致（方向稿 --side-w: 272px /
  // --panel-w: 264px）。此前这里写死 260 / 240 而 token 写 272 / 264，且 App 总是内联
  // 注入 `--sidebar-w` / 传 width，于是 token 的值**从未生效**——两处各写一遍必然漂移，
  // 由 check-design-consistency.sh 规则 20 断言。
  const [sidebarWidth, setSidebarWidth] = useState(() =>
    loadNumberPref("sidebarWidth", 272, SIDEBAR_MIN, SIDEBAR_MAX),
  );
  const [panelWidth, setPanelWidth] = useState(() =>
    loadNumberPref("panelWidth", 264, PANEL_MIN, PANEL_MAX),
  );
  const [viewportWidth, setViewportWidth] = useState(() => window.innerWidth);
  const narrow = useMediaQuery(`(max-width: ${NARROW_MAX}px)`);
  /** ≤520px：侧栏自动收起（此前无此断点，侧栏 160 + 正文 360 = 520px 以下必横向溢出）。 */
  const compact = useMediaQuery(`(max-width: ${COMPACT_MAX}px)`);
  const narrowRef = useRef(narrow);
  narrowRef.current = narrow;
  const [sidebarCollapsed, setSidebarCollapsed] = useState(false);
  const [toastText, setToastText] = useState<string | null>(null);
  const [toastKind, setToastKind] = useState<ToastKind>("info");
  const [toastLeaving, setToastLeaving] = useState(false);
  const [toastAction, setToastAction] = useState<{ label: string; onAct: () => void } | null>(null);
  const [version, setVersion] = useState("—");
  const [buildInfo, setBuildInfo] = useState({ build: "", platform: "" });
  // 应用级外观偏好（M2 S1）：跨 vault、只落 localStorage，不写 vault。
  const [appearance, setAppearance] = useState<Appearance>(
    () => loadAppearance().prefs,
  );
  const [appearanceError, setAppearanceError] = useState<string | null>(
    () => loadAppearance().error,
  );
  const [settingsOpen, setSettingsOpen] = useState(false);
  // 启动时自动打开最近列表第一条（应用级偏好，默认开启）。
  const [autoOpenLastVault, setAutoOpenLastVault] = useState(() =>
    loadBoolPref(AUTO_OPEN_LAST_VAULT_KEY, AUTO_OPEN_LAST_VAULT_DEFAULT),
  );
  const changeAutoOpenLastVault = useCallback((next: boolean) => {
    setAutoOpenLastVault(next);
    saveBoolPref(AUTO_OPEN_LAST_VAULT_KEY, next);
  }, []);
  const appearanceRef = useRef(appearance);
  appearanceRef.current = appearance;
  const {
    vault,
    setVault,
    recentVaults,
    setRecentVaults,
    selected,
    setSelected,
    openTabs,
    setOpenTabs,
    editorText,
    setEditorText,
    docRevision,
    setDocRevision,
    editorFocus,
    setEditorFocus,
    sourceMode,
    setSourceMode,
    focusMode,
    setFocusMode,
    docStatus,
    setDocStatus,
    conflictPath,
    setConflictPath,
    missingPath,
    setMissingPath,
    navLock,
    setNavLock,
  } = useDocumentState();
  // 启动自动开库只尝试一次：快照取首次渲染时的偏好与最近一条，
  // 之后用户改开关或移除最近项都不触发本次启动的二次开库。
  const autoOpenAttemptedRef = useRef(false);
  const autoOpenSnapshotRef = useRef<{ enabled: boolean; lastPath: string | null }>({
    enabled: autoOpenLastVault,
    lastPath: recentVaults[0]?.path ?? null,
  });
  const {
    viewPaths,
    setViewPaths,
    viewItems,
    setViewItems,
    viewRefresh,
    setViewRefresh,
    viewSourceMode,
    setViewSourceMode,
    viewUndo,
    setViewUndo,
    viewFolderDialog,
    setViewFolderDialog,
    relocateDialog,
    setRelocateDialog,
  } = useViewState();
  const openTabsRef = useRef<DocTab[]>([]);
  openTabsRef.current = openTabs;
  // v0.11.19（ADR-0038）：QuickOpen + SearchPanel 收敛为单一统一搜索浮层；
  // anchor="content" 是 ⌘⇧F 别名（锚定内容分区）。
  const [unifiedOpen, setUnifiedOpen] = useState(false);
  const [unifiedAnchor, setUnifiedAnchor] = useState<"content" | undefined>(undefined);
  const recentRef = useRef<string[]>([]);
  const [indexInfo, setIndexInfo] = useState<IndexStatus | null>(null);
  // M6-8G：插件准入快照（宿主给，外壳不自建）。初始为空快照（只有内建围栏）。
  const [pluginAdmissionSnapshot, setPluginAdmissionSnapshot] = useState<PluginAdmission>(
    EMPTY_PLUGIN_ADMISSION,
  );
  /** 拉取序号：只接受最后一次拉取的结果（开库 / 启停的竞争调用不互相覆盖）。 */
  const admissionSeqRef = useRef(0);
  const refreshPluginAdmission = useCallback(() => {
    const seq = ++admissionSeqRef.current;
    void pluginAdmission()
      .then((snapshot) => {
        if (seq !== admissionSeqRef.current) return;
        // 测试路由对未知 IPC 回 null；容错为空快照（未开库的真实回包也是空快照）。
        setPluginAdmissionSnapshot(snapshot ?? EMPTY_PLUGIN_ADMISSION);
      })
      .catch(() => {
        if (seq !== admissionSeqRef.current) return;
        setPluginAdmissionSnapshot(EMPTY_PLUGIN_ADMISSION);
      });
  }, []);
  // 外壳围栏注册表（内建 + 已准入插件贡献，走同一条准入路径）。
  const fenceRegistry = useMemo(
    () => loadFenceRendererRegistryFromAdmission(pluginAdmissionSnapshot),
    [pluginAdmissionSnapshot],
  );
  /** DocEditor 的插件围栏跨层依赖（稳定引用：注册表变化才换身份）。 */
  const pluginFenceDeps = useMemo<PluginFenceBindings>(
    () => ({ renderers: fenceRegistry.renderers, render: pluginRender }),
    [fenceRegistry],
  );
  /** M6-8G：状态栏插槽项（启用 ∩ 准入 ∩ 授 `ui:slot`，按 pluginId → contributionId）。
   *  筛选是纯函数；真正点击时内核还会现场复核一遍。 */
  const pluginStatusSlots = useMemo(
    () => statusBarSlotsFromAdmission(pluginAdmissionSnapshot),
    [pluginAdmissionSnapshot],
  );
  // 开库成功（vault 变化）→ 重新拉准入快照（宿主在开库完成前已按启用 / 准入激活插件）；
  // 启停 / 授权 / 撤权命令成功后另在 `runCommand` 里补拉（没有对应事件）。
  useEffect(() => {
    if (!vault) {
      admissionSeqRef.current += 1;
      setPluginAdmissionSnapshot(EMPTY_PLUGIN_ADMISSION);
      return;
    }
    refreshPluginAdmission();
  }, [vault, refreshPluginAdmission]);
  const [parseErrors, setParseErrors] = useState<{ path: string; message: string }[]>([]);
  // 状态栏解析错误浮层的开关（v0.15.2 步骤 03）：视图顶部「查看解析错误」入口复用这一份浮层，
  // 清单只有一份（index_errors），计数与列表同源。
  const [parseErrorsOpen, setParseErrorsOpen] = useState(false);
  // 清单清空或进入专注模式（状态栏卸载）时收起浮层，避免再次出现时自动弹出
  // 一个用户没打开、且可能指向已卸载状态的浮层。
  useEffect(() => {
    if (parseErrors.length === 0 || focusMode) setParseErrorsOpen(false);
  }, [parseErrors.length, focusMode]);
  const [exportOpen, setExportOpen] = useState<{
    doc: string;
    format: "docx" | "pdf";
    dest?: string;
  } | null>(null);

  /**
   * toast 语义：成功 / 信息 / 错误此前共用同一个深墨色 pill，无图标、无颜色区分，
   * 错误提示（保存失败、改链失败…）与成功提示长得一样，且只停留 2.5s。
   * 默认 kind=info 保持既有调用点签名不变；错误站点显式传 "error"。
   */
  const setToast = useCallback((text: string | null, kind: ToastKind = "info") => {
    setToastText(text);
    setToastKind(text === null ? "info" : kind);
  }, []);

  const activatePluginSlot = useCallback(
    (pluginId: string, contributionId: string) => {
      void pluginSlotActivate({ pluginId, contributionId }).catch((err: unknown) => {
        // 失败要显式可见（超时 / 插件抛错 / 准入被撤回）；成功不弹 toast（点击本身无副作用回执）。
        setToast(errorText(err), "error");
      });
    },
    [setToast],
  );

  // —— M6-8H：设置页插件管理（宿主管理面，`docs/plugins.md` §5 的入口）——
  // 列表来自 `app.pluginList`（管理面）；贡献面仍走 `plugin_admission`（安全模式下宿主回空快照）。
  const hasVault = Boolean(vault);
  // 关于与诊断：界面偏好项数在设置打开时按 iris. 前缀现算，面板不直接读 localStorage。
  const uiPrefCount = settingsOpen ? countUiPrefs() : null;

  const removeRecentVault = useCallback(
    (path: string) => setRecentVaults(forgetVault(path)),
    [setRecentVaults],
  );

  // 清空全部：先确认（复用 dialogConfirm），再逐条 forgetVault，最后一次性回写状态。
  // localStorage 不可用时 forgetVault 静默失败，与移除单条口径一致，不提示假成功。
  const clearRecentVaults = useCallback(() => {
    void (async () => {
      const confirmed = await dialogConfirm(
        "清空最近打开列表？\n\n只会移除这份列表，不会删除任何文件夹或笔记。",
        { title: "Iris", okLabel: "清空", cancelLabel: "取消" },
      );
      if (!confirmed) return;
      // 确认期间可能有新的最近库写入（如启动自动开库）：以当前存储为准逐条清理，
      // 不沿用点击时的旧快照。
      const current = loadRecentVaults();
      let next = current;
      for (const item of current) next = forgetVault(item.path);
      setRecentVaults(next);
    })();
  }, [setRecentVaults]);

  // 恢复默认布局宽度：写回默认值后由既有 saveNumberPref effect 落盘。
  // 272 / 264 与 tokens.css 的 --sidebar-w / --panel-w 一致（规则 20 对拍）。
  const resetLayoutWidths = useCallback(() => {
    setSidebarWidth(272);
    setPanelWidth(264);
  }, []);

  const [pluginList, setPluginList] = useState<PluginListEntry[]>([]);
  const [pluginListLoaded, setPluginListLoaded] = useState(false);
  const [pluginListError, setPluginListError] = useState<string | null>(null);
  const [safeMode, setSafeMode] = useState<PluginSafeModeState | null>(null);
  const pluginListSeqRef = useRef(0);
  // 设置「文件与库 · 类型注册表」：只读快照（v0.16.7）。
  const [types, setTypes] = useState<TypesSnapshot | null>(null);
  const [typesError, setTypesError] = useState<string | null>(null);
  const [typesLoaded, setTypesLoaded] = useState(false);
  const [typesMalformed, setTypesMalformed] = useState(false);
  const typeRegistrySeqRef = useRef(0);

  const refreshPluginList = useCallback(() => {
    const seq = ++pluginListSeqRef.current;
    if (!hasVault) {
      setPluginList([]);
      setPluginListError(null);
      setPluginListLoaded(true);
      return;
    }
    void executeCommand("app.pluginList")
      .then((value) => {
        if (seq !== pluginListSeqRef.current) return;
        // 宿主回包是数组；测试路由 / 异常回包不是数组时按「没有插件」处理，不把非数组塞进列表。
        setPluginList(Array.isArray(value) ? (value as PluginListEntry[]) : []);
        setPluginListError(null);
        setPluginListLoaded(true);
      })
      .catch((err: unknown) => {
        if (seq !== pluginListSeqRef.current) return;
        setPluginList([]);
        setPluginListError(errorText(err));
        setPluginListLoaded(true);
      });
  }, [hasVault]);

  const refreshSafeMode = useCallback(() => {
    void pluginSafeModeState()
      .then((state) => setSafeMode(state))
      .catch(() => setSafeMode(null));
  }, []);

  // 类型注册表：与 refreshPluginList 同款序号防覆盖；区分 INVALID_REGISTRY 与其他失败。
  const refreshTypeRegistry = useCallback(() => {
    const seq = ++typeRegistrySeqRef.current;
    if (!hasVault) {
      setTypes(null);
      setTypesError(null);
      setTypesMalformed(false);
      setTypesLoaded(true);
      return;
    }
    setTypesLoaded(false);
    void typesGet()
      .then((snapshot) => {
        if (seq !== typeRegistrySeqRef.current) return;
        setTypes(snapshot);
        setTypesError(null);
        setTypesMalformed(false);
        setTypesLoaded(true);
      })
      .catch((err: unknown) => {
        if (seq !== typeRegistrySeqRef.current) return;
        setTypes(null);
        setTypesLoaded(true);
        if ((err as { code?: string })?.code === "INVALID_REGISTRY") {
          setTypesMalformed(true);
          setTypesError(null);
        } else {
          setTypesMalformed(false);
          setTypesError(errorText(err));
        }
      });
  }, [hasVault]);

  // 设置面板打开时拉一次（管理面数据不进 ⌘K，也不常驻轮询）；库变化时同步。
  useEffect(() => {
    if (!settingsOpen) return;
    refreshPluginList();
    refreshSafeMode();
    refreshTypeRegistry();
  }, [settingsOpen, refreshPluginList, refreshSafeMode, refreshTypeRegistry]);

  /** 管理面动作：走四条内部命令；成功后刷新列表与准入快照（贡献面跟着变）。 */
  const runPluginAdmin = useCallback(
    (id: string, params: unknown) => {
      void executeCommand(id, params)
        .then(() => {
          refreshPluginAdmission();
          refreshPluginList();
        })
        .catch((err: unknown) => setToast(errorText(err), "error"));
    },
    [refreshPluginAdmission, refreshPluginList, setToast],
  );

  const setNextSafeMode = useCallback(
    (enabled: boolean) => {
      void pluginSafeModeApply({ action: "nextLaunch", enabled })
        .then((result) => {
          setSafeMode({ active: result.active, nextLaunch: result.nextLaunch });
          setToast(
            enabled ? "已设置：下次启动进入安全模式" : "已取消：下次启动恢复正常",
            "info",
          );
        })
        .catch((err: unknown) => setToast(errorText(err), "error"));
    },
    [setToast],
  );

  const unloadAllPlugins = useCallback(async () => {
    const confirmed = await dialogConfirm(
      "立即卸载全部插件？\n\n将停用全部插件并清空本库的插件密钥。启用状态与授权不变；本次会话不再加载插件，下次正常启动仍会按 iris.yaml 激活（密钥需重新配置）。",
      { title: "Iris", okLabel: "卸载全部", cancelLabel: "取消" },
    );
    if (!confirmed) return;
    try {
      const result = await pluginSafeModeApply({ action: "unloadAll" });
      setSafeMode({ active: result.active, nextLaunch: result.nextLaunch });
      refreshPluginAdmission();
      refreshPluginList();
      if (result.purgeError) {
        setToast(
          `已停用全部插件并进入安全模式，但密钥清理未完成：${result.purgeError}`,
          "error",
        );
      } else {
        setToast(
          `已卸载全部插件（清空密钥 ${result.purgedKeys} 项），本次会话不再加载插件`,
          "info",
        );
      }
    } catch (err: unknown) {
      setToast(errorText(err), "error");
    }
  }, [refreshPluginAdmission, refreshPluginList, setToast]);

  // v0.12.12 / A69：权威文本替换的唯一入口——同时推进 revision，保证等值重载也能整块替换。
  const commitEditorText = useCallback((next: string) => {
    setEditorText(next);
    setDocRevision((revision) => revision + 1);
  }, [setDocRevision, setEditorText]);
  // v0.12.12 / B5：大纲偏移 store（按 App 实例；选区变化只通知 BacklinksPanel，不重渲染 App）。
  const outlineOffsetRef = useRef<OutlineOffsetStore | null>(null);
  if (outlineOffsetRef.current === null) outlineOffsetRef.current = createOutlineOffsetStore();
  const outlineOffsetStore = outlineOffsetRef.current;
  const docSession = useDocSession();
  const editorViewRef = useRef<EditorView | null>(null);
  const vaultRef = useRef<VaultInfo | null>(null);
  vaultRef.current = vault;
  const navLockRef = useRef<"idle" | "opening" | "selecting" | "reloading">("idle");
  const navSeqRef = useRef(0);
  const panelOpenRef = useRef(panelOpen);
  const refreshIndexRef = useRef<() => void>(() => {});
  panelOpenRef.current = panelOpen;
  const panelTabRef = useRef<PanelTab>(panelTab);
  panelTabRef.current = panelTab;
  const offsetTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null);
  const currentBlockTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null);
  const pendingLocateRef = useRef<{
    doc: string;
    offset: number;
    step?: "search_located";
  } | null>(null);
  const externalModifiedSeqRef = useRef(0);
  const docTitlesRef = useRef<Record<string, string>>({});
  const epochRef = useRef(0);
  const closingRef = useRef(false);
  const vaultPickerOpenRef = useRef(false);
  const menuActionsRef = useRef<{
    openVault: () => void;
    closeTab: () => void;
  }>({ openVault: () => undefined, closeTab: () => undefined });
  const testRef = useRef<TestConfig | null>(null);
  const panel = usePanelQueries({
    doc: selected,
    open: panelOpen,
    tab: panelTab,
    viewRef: editorViewRef,
    onMarker: (step, data) => {
      if (testRef.current?.hook) void testMarker(step, data);
    },
  });
  const schedulePanelRefreshRef = useRef(panel.schedulePanelRefresh);
  schedulePanelRefreshRef.current = panel.schedulePanelRefresh;
  const testStartedRef = useRef(false);
  const inputMarkedRef = useRef(false);

  // 主题/字号/栏宽即时生效：只改根元素 token 覆盖，组件无需重挂。
  useLayoutEffect(() => {
    applyAppearance(appearance);
  }, [appearance]);

  // 随包字体运行时注册（v0.11.4）：asset 协议把 URL path 直接当文件系统路径用，
  // 相对路径按 CWD 解析、dev 与打包都 404，所以不能用 index.html 的 @font-face。
  // 失败静默回退到 CSS 回退链，不阻塞启动。
  useEffect(() => {
    void registerBundledFonts();
  }, []);

  useEffect(() => {
    if (!testRef.current?.hook) return;
    void testMarker("settings_effective", {
      ...appearance,
      theme_attr: document.documentElement.dataset.theme,
      fs_prose: document.documentElement.style.getPropertyValue("--fs-prose"),
      content_width:
        document.documentElement.style.getPropertyValue("--content-width"),
      // v0.8.0：章节编号开关的生效值（默认 false）。
      heading_numbering: appearance.headingNumbering,
    });
  }, [appearance]);

  const listenersReadyRef = useRef<Promise<void>>(Promise.resolve());
  const listenerStatusRef = useRef<{ ready: string[]; errors: string[] }>({
    ready: [],
    errors: [],
  });
  const setNav = (next: typeof navLock) => {
    navLockRef.current = next;
    setNavLock(next);
  };

  const refreshFiles = useCallback((): Promise<void> => {
    const epoch = epochRef.current;
    const started = performance.now();
    return fileList()
      .then((list) => {
        if (epochRef.current !== epoch) return;
        setFileEntries(list.entries);
        setFileFolders(list.folders ?? []);
        setFileWarnings(list.warnings);
        if (testRef.current?.hook) {
          void testMarker("files_refreshed", {
            count: list.entries.length,
            folders: (list.folders ?? []).length,
            md: list.entries.filter((e) => e.kind === "md").length,
            attachments: list.entries.filter((e) => e.kind === "attachment").length,
            ms: Math.round(performance.now() - started),
          });
        }
      })
      .catch(() => undefined);
  }, []);
  const refreshFilesRef = useRef(refreshFiles);
  refreshFilesRef.current = refreshFiles;

  // 视图清单（M2 S3/S5）：type: view 文档渲染表格/看板；侧栏数据库分区收纳。
  // v0.4.1：补 epoch 守卫——切库后旧响应不得覆盖新库的视图清单（此前无守卫）。
  const refreshViews = useCallback((): Promise<void> => {
    const epoch = epochRef.current;
    return viewsList()
      .then((list) => {
        if (epochRef.current !== epoch) return;
        setViewPaths(new Set(list.map((view) => view.path)));
        setViewItems(
          list.map((view) => ({
            path: view.path,
            name: view.name,
            layout: view.layout,
          })),
        );
      })
      .catch(() => undefined);
  }, [setViewItems, setViewPaths]);
  const refreshViewsRef = useRef(refreshViews);
  refreshViewsRef.current = refreshViews;
  const bumpViewRefresh = useCallback(() => {
    setViewRefresh((n) => n + 1);
  }, [setViewRefresh]);

  // 批量事件合并（v0.4.1）：内核在批量变更时仍逐文件发 doc.changed（外壳的外部修改
  // 检测依赖 relPath），但重查询必须合并——否则 N 个文件会打出约 5N 次 IPC，其中含
  // 全库 file_list 遍历与全量视图查询，在 20k vault 上足以卡死界面。
  const COALESCE_MS = 150;
  const pendingRefreshRef = useRef<{
    views?: boolean;
    viewRefresh?: boolean;
    index?: boolean;
    docs?: boolean;
    files?: boolean;
  }>({});
  const coalesceTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null);
  const refreshDocsRef = useRef<() => void>(() => {});
  const scheduleRefresh = useCallback(
    (flags: {
      views?: boolean;
      viewRefresh?: boolean;
      index?: boolean;
      docs?: boolean;
      files?: boolean;
    }) => {
      pendingRefreshRef.current = { ...pendingRefreshRef.current, ...flags };
      if (coalesceTimerRef.current !== null) return;
      coalesceTimerRef.current = setTimeout(() => {
        coalesceTimerRef.current = null;
        const f = pendingRefreshRef.current;
        pendingRefreshRef.current = {};
        if (f.views) void refreshViewsRef.current();
        if (f.viewRefresh) bumpViewRefresh();
        if (f.index) refreshIndexRef.current();
        if (f.docs) refreshDocsRef.current();
        if (f.files) void refreshFilesRef.current();
      }, COALESCE_MS);
    },
    [bumpViewRefresh],
  );

  // v0.12.12 / B5-C/D：链接派生数据（Set/Map）引用稳定 + 单飞/合并调度（shell/danglingRefresh）。
  const danglingSchedulerRef = useRef<DanglingScheduler | null>(null);
  const getDanglingScheduler = useCallback((): DanglingScheduler => {
    if (danglingSchedulerRef.current) return danglingSchedulerRef.current;
    const scheduler = createDanglingScheduler({
      deps: {
        linksForSource,
        missingAssets,
        invalidLinks,
        readDoc,
        blockGetById,
        titleFor: (path) =>
          docTitlesRef.current[path] ?? path.replace(/\.md$/, "").split("/").pop() ?? path,
        truncate: truncateEmbed,
      },
      onApply: (snap) => {
        // 成功轮必须撤销「索引不可用」的逃生舱：旧实现在 linksForSource 成功后立刻
        // setPreserveRaw(false)，漏掉这一步会让一次瞬时失败把同一文档钉在「全部原文」
        // 直到切档（v0.12.13 复核修补）。
        setPreserveRaw(false);
        // 内容相等时保留旧引用：DocEditor 的 facet 短路是引用比较，否则装饰每次刷新都重建。
        setDanglingRaws((prev) => (sameStringSet(prev, snap.dangling) ? prev : snap.dangling));
        setLinkViewMap((prev) => (sameLinkViewMap(prev, snap.views) ? prev : snap.views));
        setMissingAssetMap((prev) => (sameStringMap(prev, snap.missing) ? prev : snap.missing));
        setInvalidLinkMap((prev) => (sameStringMap(prev, snap.invalid) ? prev : snap.invalid));
        if (testRef.current?.hook) {
          void testMarker("missing_assets", {
            doc: snap.doc,
            count: snap.missing.size,
            assets: [...snap.missing].map(([raw, path]) => ({ raw, path })),
          });
          void testMarker("invalid_links", {
            doc: snap.doc,
            count: snap.invalid.size,
            links: [...snap.invalid].map(([raw, path]) => ({ raw, path })),
          });
          void testMarker("dangling_links", {
            doc: snap.doc,
            count: snap.dangling.size,
            raws: [...snap.dangling],
          });
          const embeds = [...snap.views.values()].filter((v) => v.kind === "embed");
          void testMarker("embed_views", {
            doc: snap.doc,
            count: embeds.length,
            embeds: embeds.map((v) => ({
              raw: v.raw,
              status: v.status,
              content_len: v.content?.length ?? 0,
            })),
          });
        }
      },
      onError: () => {
        // 索引不可用/查询失败：保留原文（S4 §4.4），不隐藏内容。
        setDanglingRaws((prev) => (prev.size === 0 ? prev : new Set()));
        setLinkViewMap((prev) => (prev.size === 0 ? prev : new Map()));
        setMissingAssetMap((prev) => (prev.size === 0 ? prev : new Map()));
        setInvalidLinkMap((prev) => (prev.size === 0 ? prev : new Map()));
        setPreserveRaw(true);
      },
    });
    danglingSchedulerRef.current = scheduler;
    return scheduler;
  }, [setDanglingRaws, setInvalidLinkMap, setLinkViewMap, setMissingAssetMap, setPreserveRaw]);

  const refreshDanglingLinks = useCallback(async () => {
    const doc = docSession.ref.current?.path ?? null;
    const scheduler = getDanglingScheduler();
    if (!doc) {
      scheduler.reset();
      setDanglingRaws((prev) => (prev.size === 0 ? prev : new Set()));
      setLinkViewMap((prev) => (prev.size === 0 ? prev : new Map()));
      setMissingAssetMap((prev) => (prev.size === 0 ? prev : new Map()));
      setInvalidLinkMap((prev) => (prev.size === 0 ? prev : new Map()));
      setPreserveRaw(false);
      return;
    }
    // 单飞 + 尾随合并、切档旧轮丢弃、并行查询与嵌入并发都在 scheduler 内（有单测）。
    scheduler.request(doc);
  }, [getDanglingScheduler, setDanglingRaws, setInvalidLinkMap, setLinkViewMap, setMissingAssetMap, setPreserveRaw]);
  const refreshDanglingLinksRef = useRef(refreshDanglingLinks);
  refreshDanglingLinksRef.current = refreshDanglingLinks;

  const locatePending = useCallback(() => {
    const pending = pendingLocateRef.current;
    const view = editorViewRef.current;
    if (!pending || !view || (docSession.ref.current?.path ?? null) !== pending.doc) return;
    pendingLocateRef.current = null;
    requestAnimationFrame(() => {
      if (!view.dom.isConnected || (docSession.ref.current?.path ?? null) !== pending.doc) return;
      const pos = Math.min(pending.offset, view.state.doc.length);
      view.dispatch({
        selection: { anchor: pos },
        effects: EditorView.scrollIntoView(pos, { y: "center" }),
      });
      view.focus();
      if (testRef.current?.hook) {
        void testMarker(pending.step ?? "backlink_located", {
          doc: pending.doc,
          offset: pos,
        });
      }
    });
  }, []);

  useEffect(
    () => () => {
      if (offsetTimerRef.current !== null) clearTimeout(offsetTimerRef.current);
      if (currentBlockTimerRef.current !== null) {
        clearTimeout(currentBlockTimerRef.current);
      }
    },
    [],
  );

  const readOnlyPaths = useMemo(
    () => invalidNamePaths(vault?.warnings ?? []),
    [vault],
  );
  const selectedReadOnly = selected ? readOnlyPaths.has(selected) : false;
  const selectedIsView = selected !== null && viewPaths.has(selected);
  useEffect(() => {
    setViewSourceMode(false);
  }, [selected, setViewSourceMode]);

  // 顶部文档头已移除：文档状态统一在底部状态栏展示。
  const saveStateText = missingPath
    ? "文件已删除或移动"
    : selectedReadOnly
      ? "只读（文件名非法）"
      : docStatus
        ? docStatus.kind === "saving"
          ? "保存中"
          : docStatus.kind === "conflict"
            ? "冲突"
            : docStatus.kind === "error"
              ? "保存失败"
              : docStatus.kind === "dirty"
                ? "未保存"
                : docStatus.savedAt
                  ? `已保存 ${docStatus.savedAt}`
                  : "已保存"
        : "";

  useEffect(() => {
    if (selected && selectedReadOnly && testRef.current?.hook) {
      void testMarker("doc_readonly", { doc: selected });
    }
  }, [selected, selectedReadOnly]);

  const confirmDiscard = useCallback(
    (message: string) =>
      dialogConfirm(message, {
        title: "Iris",
        okLabel: "继续",
        cancelLabel: "取消",
      }),
    [],
  );

  useEffect(() => {
    const unlisteners: Array<Promise<() => void>> = [];
    const tracks: Promise<void>[] = [];
    const status = { ready: [] as string[], errors: [] as string[] };
    listenerStatusRef.current = status;
    const track = (name: string, p: Promise<() => void>) => {
      const seen = p.then(
        (unlisten) => {
          status.ready.push(name);
          return unlisten;
        },
        (err: unknown) => {
          status.errors.push(`${name}: ${String(err)}`);
          throw err;
        },
      );
      seen.catch(() => undefined);
      unlisteners.push(seen);
      tracks.push(seen.then(() => undefined, () => undefined));
    };
    const refreshIndex = () => {
      const epoch = epochRef.current;
      void indexStatus()
        .then((s) => {
          if (epochRef.current === epoch) {
            setIndexInfo(s);
            if (testRef.current?.hook) {
              void testMarker("index_status", {
                state: s.state,
                docs: s.docs,
                blocks: s.blocks,
                parse_errors: s.parse_errors,
              });
            }
          }
        })
        .catch(() => undefined);
      void indexErrors()
        .then((errors) => {
          if (epochRef.current === epoch) setParseErrors(errors);
        })
        .catch(() => undefined);
    };
    refreshIndexRef.current = refreshIndex;
    const markMissing = (path: string, coordinator: SaveCoordinator) => {
      const session = docSession.ref.current;
      if (!session || session.path !== path || session.coordinator !== coordinator) return;
      coordinator.dispose();
      docSession.clear();
      setConflictPath(null);
      setMissingPath(path);
      setDocStatus({
        kind: "error",
        baselineHash: coordinator.getStatus().baselineHash,
        message: "文件已在外部删除或移动",
      });
      if (testRef.current?.hook) void testMarker("doc_missing", { path });
    };
    const refreshDocs = () => {
      const epoch = epochRef.current;
      void docList()
        .then((docs) => {
          if (epochRef.current !== epoch || navLockRef.current === "opening") return;
          setVault((v) => (v ? { ...v, docs } : v));
          if (testRef.current?.hook) {
            void testMarker("docs_refreshed", {
              count: docs.length,
              paths: docs.map((d) => d.rel_path),
            });
          }
          const path = (docSession.ref.current?.path ?? null);
          const coordinator = docSession.ref.current?.coordinator;
          if (path && coordinator && !docs.some((d) => d.rel_path === path)) {
            markMissing(path, coordinator);
          }
        })
        .catch(() => undefined);
    };
    refreshDocsRef.current = refreshDocs;

    track(
      "index.progress",
      listenKernel<{ done: number; total: number }>("index.progress", (payload) => {
        setIndexInfo((prev) => ({
          state: "indexing",
          done: payload.done,
          total: payload.total,
          docs: prev?.docs ?? 0,
          blocks: prev?.blocks ?? 0,
          parse_errors: prev?.parse_errors ?? 0,
          reason: prev?.reason,
          verified_docs: prev?.verified_docs ?? 0,
          verify_partial: prev?.verify_partial ?? false,
        }));
      }),
    );
    track(
      "index.ready",
      listenKernel<{ docs: number; blocks: number }>("index.ready", (payload) => {
        if (testRef.current?.hook) {
          void testMarker("index_ready", {
            docs: payload.docs,
            blocks: payload.blocks,
          });
        }
        scheduleRefresh({
          index: true,
          docs: true,
          files: true,
          views: true,
          viewRefresh: true,
        });
        void refreshDanglingLinksRef.current();
        schedulePanelRefreshRef.current("index.ready");
      }),
    );
    track(
      "index.error",
      listenKernel("index.error", () => {
        refreshIndex();
        schedulePanelRefreshRef.current("index.error");
      }),
    );
    track(
      "doc.changed",
      listenKernel<{ relPath: string; change: string }>("doc.changed", (payload) => {
        const { relPath, change } = payload;
        if (testRef.current?.hook) {
          void testMarker("doc_changed", { relPath, change });
        }
        // 重查询走合并（v0.4.1）：批量变更时逐文件事件会打出 5N 次 IPC。
        scheduleRefresh({ views: true, viewRefresh: true, index: true });
        schedulePanelRefreshRef.current("doc.changed");
        if (change === "modified") {
          const session = docSession.ref.current;
          if (!session || session.path !== relPath) return;
          const path = relPath;
          const coordinator = session.coordinator;
          const seq = ++externalModifiedSeqRef.current;
          void (async () => {
            try {
              const content = await readDoc(path);
              if (!docSession.isCurrent(session) || seq !== externalModifiedSeqRef.current) {
                return;
              }
              if (coordinator.getStatus().baselineHash === content.hash) return; // touch/自写
              if (coordinator.isDirty() || coordinator.getStatus().kind === "saving") {
                coordinator.markExternalConflict();
                setMissingPath(null);
                setConflictPath(path);
                if (testRef.current?.hook) {
                  void testMarker("external_conflict", { path });
                }
                return;
              }
              // 干净文档：自动采纳磁盘内容，不显示可丢数据的“重新载入”横幅。
              coordinator.resolveConflict(content.text, content.hash);
              commitEditorText(content.text);
              setConflictPath(null);
              setMissingPath(null);
              if (testRef.current?.hook) {
                void testMarker("external_auto_reload", {
                  path,
                  hash: content.hash,
                  chars: content.text.length,
                });
              }
            } catch (err: unknown) {
              if (!docSession.isCurrent(session) || seq !== externalModifiedSeqRef.current) {
                return;
              }
              if (
                err &&
                typeof err === "object" &&
                "code" in err &&
                (err as { code?: string }).code === "DOC_NOT_FOUND"
              ) {
                markMissing(path, coordinator);
              } else {
                setToast(errorText(err), "error");
              }
            }
          })();
          return;
        }
        scheduleRefresh({ docs: true, files: true });
        if (change === "deleted" && (docSession.ref.current?.path ?? null) === relPath) {
          const coordinator = docSession.ref.current?.coordinator;
          if (coordinator) markMissing(relPath, coordinator);
        }
      }),
    );
    track(
      "docs.changed",
      listenKernel("docs.changed", () => {
        // 批量变更信号：一次合并刷新（v0.4.1）。
        scheduleRefresh({
          index: true,
          docs: true,
          files: true,
          views: true,
          viewRefresh: true,
        });
        schedulePanelRefreshRef.current("docs.changed");
      }),
    );
    track(
      "links.changed",
      listenKernel<{ relPath: string }>("links.changed", (payload) => {
        void refreshDanglingLinksRef.current();
        scheduleRefresh({ viewRefresh: true });
        schedulePanelRefreshRef.current("links.changed");
        if (!testRef.current?.hook) return;
        void testMarker("links_changed", payload);
        const doc = testRef.current.doc;
        if (!doc) return;
        // E1：外部改目标后回查来源链接，证明 1 秒内状态更新。
        void linksForSource(doc)
          .then((links) => testMarker("links_after_change", { links }))
          .catch(() => undefined);
      }),
    );
    listenersReadyRef.current = Promise.all(tracks).then(() => undefined);
    listCommands(buildCommandContext(null, false))
      .then(applyCommandList)
      .catch((e: unknown) => setToast(errorText(e), "error"));
    executeCommand("app.about")
      .then((value) => {
        const info = value as
          | { version?: string; build?: string; platform?: string }
          | null;
        if (info?.version) setVersion(info.version);
        setBuildInfo({
          build: info?.build ?? "",
          platform: info?.platform ?? "",
        });
      })
      .catch(() => undefined);
    return () => {
      for (const u of unlisteners) void u.then((f) => f()).catch(() => undefined);
    };
  }, [applyCommandList, setConflictPath, setDocStatus, setMissingPath, setToast, setVault]);

  const ensureSaved = useCallback(async (): Promise<boolean> => {
    const coordinator = docSession.ref.current?.coordinator;
    if (!coordinator) return true;
    await coordinator.requestSave();
    if (coordinator.isDirty()) {
      setToast(coordinator.getStatus().message ?? "请先保存当前文档");
      return false;
    }
    return true;
  }, [setToast]);

  // 清除界面偏好并重载：先确认；确认后先冲刷当前文档（保存失败则中止），再只清 iris.*
  // 并整页重载，与错误边界同一套 clearUiPrefs + reloadPage 做法。
  const clearUiPrefsAndReload = useCallback(async () => {
    const confirmed = await dialogConfirm(
      "清除界面偏好并重载？\n\n会清除外观、最近库、启动开关、布局宽度、文件树与视图分区偏好；不修改库与文档。未保存的编辑会丢失，请先保存当前文档。",
      { title: "Iris", okLabel: "清除并重载", cancelLabel: "取消" },
    );
    if (!confirmed) return;
    if (!(await ensureSaved())) return;
    clearUiPrefs();
    reloadPage();
  }, [ensureSaved]);

  const editViewSource = useCallback(() => {
    setViewSourceMode(true);
    setEditorFocus(true);
    if (testRef.current?.hook) void testMarker("view_source_mode", { mode: "edit" });
  }, [setEditorFocus, setViewSourceMode]);

  const returnToView = useCallback(async () => {
    if (!(await ensureSaved())) return;
    // v0.12.12 / A69：源码模式下缓冲才是权威；返回表格前把最新文本同步回 editorText
    // 并推进 revision，否则 ViewPane 会拿进入源码模式前的旧文本渲染。
    const latest = editorViewRef.current?.state.doc.toString() ?? editorText;
    commitEditorText(latest);
    setViewSourceMode(false);
    if (testRef.current?.hook) void testMarker("view_source_mode", { mode: "view" });
  }, [ensureSaved, commitEditorText, editorText, setViewSourceMode]);

  const currentBlock = useCallback(async () => {
    const path = (docSession.ref.current?.path ?? null);
    const view = editorViewRef.current;
    if (!path || !view || !view.dom.isConnected) {
      setToast(UI_COPY.needDoc);
      return null;
    }
    const offset = view.state.selection.main.head;
    try {
      const block = await blockAt(path, offset);
      if (testRef.current?.hook) {
        void testMarker("cursor_block", {
          doc: path,
          offset,
          address: block.address,
          block_id: block.block_id,
        });
      }
      return block;
    } catch (e: unknown) {
      setToast(errorText(e), "error");
      if (testRef.current?.hook) {
        void testMarker("cursor_block_error", {
          doc: path,
          offset,
          message: errorText(e),
        });
      }
      return null;
    }
  }, [setToast]);

  // M6-7 复核：开库带 runId 并给取消入口——命令声明可取消（预算 300s），外壳此前既不传
  // runId 也没有入口，能力在界面上不可达。
  const [openRunId, setOpenRunId] = useState<string | null>(null);

  const cancelOpenVault = useCallback(async () => {
    if (!openRunId) return;
    try {
      const result = await cancelCommand(openRunId);
      if (!result.accepted) setToast("无法取消：开库已进入提交或已完成");
    } catch {
      // 取消通道失败不影响终态：原调用仍以 CANCELLED / TIMED_OUT 或成功为准。
    }
  }, [openRunId, setToast]);

  const openVaultPath = useCallback(
    async (
      picked: string,
      flush = true,
      options?: { announceSuccess?: boolean; fromStartup?: boolean },
    ): Promise<boolean> => {
      if (navLockRef.current !== "idle") return false;
      const announceSuccess = options?.announceSuccess ?? true;
      setNav("opening");
      const runId = newRunId();
      setOpenRunId(runId);
      try {
        if (flush) {
          const canProceed = await flushBeforeNavigate(
            docSession.ref.current?.coordinator ?? null,
            "confirm",
            confirmDiscard,
          );
          if (!canProceed) return false;
        }
        const value = await executeCommand("app.openVault", { path: picked }, null, runId);
        const info = value as VaultInfo;
        epochRef.current += 1;
        docSession.ref.current?.coordinator?.dispose();
        docSession.clear();
        setVault(info);
        setViewPaths(new Set());
        void refreshViewsRef.current();
        setOpenTabs([]);
        openTabsRef.current = [];
        setFileEntries([]);
        setFileFolders([]);
        setFileWarnings([]);
        setSelected(null);
        commitEditorText("");
        setDocStatus(null);
        setConflictPath(null);
        setMissingPath(null);
        recentRef.current = [];
        setRecentVaults(rememberVault(info.root, info.name));
        if (announceSuccess) setToast(`已打开 ${info.name}（${info.docs.length} 篇）`);
        refreshIndexRef.current();
        void indexStatus().then(setIndexInfo).catch(() => undefined);
        void indexErrors().then(setParseErrors).catch(() => undefined);
        return true;
      } catch (e: unknown) {
        // 失败保留当前 vault；把失败尝试写过的进度状态回查成旧 vault 真相。
        const code = (e as { code?: string } | null)?.code;
        if (code === "CANCELLED") {
          // 无库（扉页 / 启动自动开库被取消）时静默：没有「当前库保持不变」可承诺。
          if (vaultRef.current) {
            setToast("已取消打开文件夹，当前库保持不变");
          }
        } else if (code === "TIMED_OUT") {
          setToast(
            vaultRef.current
              ? "打开超时（超过 300 秒预算），已中止，当前库保持不变"
              : "打开超时（超过 300 秒预算），已中止",
            "error",
          );
        } else if (code === "VAULT_NOT_FOUND") {
          // 不显示路径：最近列表本身也不展示路径。
          setToast("这个文件夹已不存在或无法访问，可从「最近打开」中移除。", "error");
        } else {
          setToast(errorText(e), "error");
        }
        void indexStatus().then(setIndexInfo).catch(() => undefined);
        void indexErrors().then(setParseErrors).catch(() => undefined);
        return false;
      } finally {
        setOpenRunId(null);
        if (navLockRef.current !== "idle") setNav("idle");
      }
    },
    [confirmDiscard, setConflictPath, setDocStatus, setMissingPath, setNav, setOpenTabs, setOpenRunId, setRecentVaults, setSelected, setToast, setVault, setViewPaths],
  );

  // 启动自动开库：偏好开启且最近列表非空时，等事件监听就绪后直接打开最近一条。
  // 失败不自动移除最近项——由用户在扉页的「⋯」里移除；成功后进入正常工作台且不弹成功 toast。
  useEffect(() => {
    if (autoOpenAttemptedRef.current) return;
    autoOpenAttemptedRef.current = true;
    const { enabled, lastPath } = autoOpenSnapshotRef.current;
    if (!enabled || !lastPath) return;
    void (async () => {
      await listenersReadyRef.current;
      if (navLockRef.current !== "idle" || vaultRef.current || vaultPickerOpenRef.current) return;
      await openVaultPath(lastPath, false, { announceSuccess: false, fromStartup: true });
    })();
  }, [openVaultPath]);

  const openVault = useCallback(async () => {
    if (navLockRef.current !== "idle" || vaultPickerOpenRef.current) return;
    vaultPickerOpenRef.current = true;
    try {
      const picked = await open({ directory: true });
      if (typeof picked !== "string") return;
      await openVaultPath(picked);
    } catch (e: unknown) {
      setToast(errorText(e), "error");
    } finally {
      vaultPickerOpenRef.current = false;
    }
  }, [openVaultPath, setToast]);

  menuActionsRef.current.openVault = () => {
    if (imeGraceActive() || navLockRef.current !== "idle") return;
    setPaletteOpen(false);
    setUnifiedOpen(false);
    void openVault();
  };

  useEffect(() => {
    void installAppMenu(menuActionsRef).catch(() => undefined);
  }, []);

  const attachDoc = useCallback(
    (
      relPath: string,
      text: string,
      hash: string,
      focus = false,
      // v0.12.12 / A70：异步调用方在 await 前捕获会话身份；`undefined` = 不设防。
      expected?: DocSession | null,
    ) => {
      // await 期间用户可能已切档：不得用旧文档的迟到结果 dispose 当前 coordinator、
      // 改 setSelected/editorText（A70）。文件/索引写回照常，只是不碰 UI 活动文档。
      if (expected !== undefined && docSession.ref.current !== expected) return;
      if (pendingLocateRef.current && pendingLocateRef.current.doc !== relPath) {
        pendingLocateRef.current = null;
      }
      docSession.ref.current?.coordinator?.dispose();
      const coordinator = new SaveCoordinator(text, hash, {
        // when=HasDoc 复核：执行器固定携带 hasDoc 上下文
        save: docSaveExecutor(relPath),
        onStatus: (s) => {
          setDocStatus(s);
          if (s.kind === "conflict") setConflictPath(relPath);
          if (s.kind === "error" && testRef.current?.hook) {
            void testMarker("doc_save_error", { path: relPath, message: s.message });
          }
          if (s.kind === "saved") {
            void indexStatus().then(setIndexInfo).catch(() => undefined);
            void indexErrors().then(setParseErrors).catch(() => undefined);
            if (testRef.current?.hook) {
              void testMarker("doc_saved", { path: relPath, hash: s.baselineHash });
            }
          }
        },
      });
      docSession.activate(relPath, coordinator);
      recentRef.current = [relPath, ...recentRef.current.filter((r) => r !== relPath)].slice(0, 20);
      const tabExisted = openTabsRef.current.some((tab) => tab.relPath === relPath);
      setOpenTabs((prev) => {
        const next = addTab(prev, {
          relPath,
          title: tabTitle(relPath, docTitlesRef.current),
        });
        openTabsRef.current = next;
        return next;
      });
      if (!tabExisted && testRef.current?.hook) {
        void testMarker("tab_opened", { path: relPath });
      }
      setSelected(relPath);
      setViewSourceMode(false);
      commitEditorText(text);
      setEditorFocus(focus);
      setDocStatus(coordinator.getStatus());
      setConflictPath(null);
      setMissingPath(null);
    },
    [commitEditorText, setConflictPath, setDocStatus, setEditorFocus, setMissingPath, setOpenTabs, setSelected, setViewSourceMode],
  );

  const remapOpenPath = useCallback((oldPath: string, newPath: string) => {
    const title = tabTitle(newPath, docTitlesRef.current);
    setOpenTabs((prev) => {
      const next = remapTab(prev, oldPath, newPath, title);
      openTabsRef.current = next;
      return next;
    });
    recentRef.current = recentRef.current.map((p) => (p === oldPath ? newPath : p));
  }, [setOpenTabs]);

  const refreshAfterRelocate = useCallback(() => {
    void refreshFilesRef.current();
    void docList()
      .then((docs) => setVault((v) => (v ? { ...v, docs } : v)))
      .catch(() => undefined);
    refreshIndexRef.current();
    void indexErrors().then(setParseErrors).catch(() => undefined);
  }, [setVault]);

  /** 活动文档被移动或改链后：readDoc → attachDoc 重挂（spec §3.1）。 */
  const reattachIfNeeded = useCallback(
    async (
      oldPath: string,
      newPath: string,
      rewritten: string[],
      kind: "rename" | "move",
    ) => {
      const session = docSession.ref.current;
      const active = session?.path ?? null;
      let target: string | null = null;
      if (active === oldPath) target = newPath;
      else if (active && rewritten.includes(active)) target = active;
      if (!target) return;
      try {
        const content = await readDoc(target);
        attachDoc(target, content.text, content.hash, true, session);
        if (testRef.current?.hook) {
          void testMarker("doc_reattached", {
            from: oldPath,
            path: target,
            hash: content.hash,
            kind,
          });
        }
      } catch (e: unknown) {
        setToast(errorText(e), "error");
      }
    },
    [attachDoc, setToast],
  );

  const retryRewriteRef = useRef<(oldPath: string, newPath: string) => Promise<void>>(
    async () => undefined,
  );
  const retryRewrite = useCallback(
    async (oldPath: string, newPath: string) => {
      setToastAction(null);
      try {
        const result = await rewriteLinks(oldPath, newPath);
        await reattachIfNeeded(oldPath, newPath, result.rewritten, "rename");
        refreshAfterRelocate();
        if (testRef.current?.hook) {
          void testMarker("link_rewrite_retried", {
            oldPath,
            newPath,
            rewritten: result.rewritten,
            failed: result.failed,
          });
        }
        if (result.failed.length > 0) {
          setToast(
            `改链仍有 ${result.failed.length} 篇失败（成功 ${result.rewritten.length} 篇）`,
          );
          setToastAction({
            label: "重试改链",
            onAct: () => void retryRewriteRef.current(oldPath, newPath),
          });
        } else {
          setToast(`改链完成：${result.rewritten.length} 篇`);
        }
      } catch (e: unknown) {
        const details = (e as { details?: { rewritten?: string[]; failed?: string[] } })
          .details;
        if (details?.failed?.length) {
          await reattachIfNeeded(oldPath, newPath, details.rewritten ?? [], "rename");
          refreshAfterRelocate();
          setToast(
            `改链仍有 ${details.failed.length} 篇失败（成功 ${
              details.rewritten?.length ?? 0
            } 篇）`,
          );
          setToastAction({
            label: "重试改链",
            onAct: () => void retryRewriteRef.current(oldPath, newPath),
          });
        } else {
          setToast(errorText(e), "error");
        }
      }
    },
    [reattachIfNeeded, refreshAfterRelocate, setToast],
  );
  retryRewriteRef.current = retryRewrite;

  const applyRelocate = useCallback(
    async (mode: "rename" | "move", oldPath: string, result: RenameResult) => {
      remapOpenPath(oldPath, result.path);
      await reattachIfNeeded(oldPath, result.path, result.rewritten, mode);
      refreshAfterRelocate();
      if (testRef.current?.hook) {
        void testMarker(mode === "rename" ? "doc_renamed" : "doc_moved", {
          oldPath,
          newPath: result.path,
          partial: result.partial,
          rewritten: result.rewritten,
          failed: result.failed,
        });
      }
      const verb = mode === "rename" ? "重命名" : "移动";
      if (result.partial) {
        setToast(
          `已${verb}为 ${result.path}；改链成功 ${result.rewritten.length} 篇，失败 ${result.failed.length} 篇`,
        );
        setToastAction({
          label: "重试改链",
          onAct: () => void retryRewrite(oldPath, result.path),
        });
      } else {
        setToast(`已${verb}为 ${result.path}（改链 ${result.rewritten.length} 篇）`);
      }
    },
    [remapOpenPath, reattachIfNeeded, refreshAfterRelocate, retryRewrite, setToast],
  );

  const openRelocateDialog = useCallback(
    (mode: "rename" | "move", path: string | null) => {
      if (!path) {
        setToast(UI_COPY.needDoc);
        return;
      }
      setRelocateDialog({ mode, path, error: null });
    },
    [setRelocateDialog, setToast],
  );

  const submitRelocate = useCallback(
    async (value: string): Promise<boolean> => {
      const dialog = relocateDialog;
      if (!dialog) return false;
      if (!(await ensureSaved())) return false;
      try {
        const result =
          dialog.mode === "rename"
            ? await renameDoc(dialog.path, value)
            : await moveDoc(dialog.path, value);
        await applyRelocate(dialog.mode, dialog.path, result);
        setRelocateDialog(null);
        return true;
      } catch (e: unknown) {
        if (testRef.current?.hook) {
          void testMarker("relocate_error", {
            mode: dialog.mode,
            path: dialog.path,
            value,
            code: (e as { code?: string })?.code ?? "",
            message: errorText(e),
          });
        }
        setRelocateDialog((prev) =>
          prev ? { ...prev, error: errorText(e) } : prev,
        );
        return false;
      }
    },
    [applyRelocate, ensureSaved, relocateDialog, setRelocateDialog],
  );

  const freezeCurrentBlock = useCallback(async () => {
    const session = docSession.ref.current;
    const path = session?.path ?? null;
    if (!path) {
      setToast(UI_COPY.needDoc);
      return;
    }
    if (!(await ensureSaved())) return;
    const block = await currentBlock();
    if (!block) return;
    try {
      const value = await executeCommand(
        "block.freeze",
        { doc: path, address: block.address },
        buildCommandContext(path, false),
      );
      const id = (value as { block_id?: string } | null)?.block_id ?? "";
      const content = await readDoc(path);
      attachDoc(path, content.text, content.hash, false, session);
      setToast(`已冻结 ^${id}`);
      if (testRef.current?.hook) {
        void testMarker("block_freeze", {
          doc: path,
          address: block.address,
          block_id: id,
        });
      }
    } catch (e: unknown) {
      setToast(errorText(e), "error");
    }
  }, [attachDoc, currentBlock, ensureSaved, setToast]);

  // 属性写回（spec §3.1 自写协议）：冲刷 → 写 → 重挂缓冲；错误 toast 不吞
  const syncPropertyWrite = useCallback(
    async (doc: string, key: string, value: PropValue | null) => {
      setPropertyWriting(true);
      try {
        // 只有目标就是活动文档时才重挂缓冲。视图单元格 / 看板拖拽写的是**行笔记**，
        // 而活动文档是视图笔记本身；无条件 attachDoc 会 setSelected(行笔记)、开新标签，
        // 把视图整个切走（v0.4.1）。setPropertyAndSync 的注释本就要求
        // 「非活动文档无缓冲时传空回调」。
        const session = docSession.ref.current;
        const isActiveDoc = session?.path === doc;
        const result = await setPropertyAndSync({
          doc,
          key,
          value,
          ensureSaved,
          readDoc,
          // await 后先验证仍是同一个会话才允许重挂（A70）；否则行笔记写回不得切走视图。
          attachDoc:
            isActiveDoc && session
              ? (path, text, hash) => attachDoc(path, text, hash, false, session)
              : () => {},
        });
        if (result && testRef.current?.hook) {
          const latest = docSession.ref.current?.coordinator?.getLatestText() ?? "";
          void testMarker("property_buffer_synced", {
            doc,
            key,
            hash: result.hash,
            text: latest,
          });
        }
        return result;
      } catch (e: unknown) {
        setToast(errorText(e), "error");
        setToastAction(null);
        throw e;
      } finally {
        setPropertyWriting(false);
      }
    },
    [attachDoc, ensureSaved, setPropertyWriting, setToast],
  );
  const properties = usePropertiesPanel({
    doc: selected,
    open: panelOpen,
    tab: panelTab,
    syncWrite: syncPropertyWrite,
    onMarker: (step, data) => {
      if (testRef.current?.hook) void testMarker(step, data);
    },
  });
  const propertiesRef = useRef(properties);
  propertiesRef.current = properties;

  // 单步撤销：toast「已写入属性 · 撤销」（s3 §4.3）
  useEffect(() => {
    const slot = properties.undo;
    if (!slot) return;
    setToast("已写入属性");
    setToastAction({
      label: "撤销",
      onAct: () => {
        setToast(null);
        setToastAction(null);
        void propertiesRef.current.undoLast();
      },
    });
  }, [properties.undo, setToast]);

  // S5 单元格/看板写回：同一 property.set 活动缓冲协议（syncPropertyWrite）。
  const commitViewCell = useCallback(
    async (
      doc: string,
      key: string,
      value: PropValue | null,
      previous?: PropValue | null,
    ): Promise<boolean> => {
      try {
        const result = await syncPropertyWrite(doc, key, value);
        if (result) {
          bumpViewRefresh();
          setViewUndo({ doc, key, previous: previous ?? null });
          return true;
        }
        return false;
      } catch {
        return false; // 错误 toast 已由 syncPropertyWrite 弹出
      }
    },
    [syncPropertyWrite, bumpViewRefresh, setViewUndo],
  );

  // 视图单步撤销 toast（与属性面板同一语言）。
  useEffect(() => {
    const slot = viewUndo;
    if (!slot) return;
    setToast("已写入属性");
    setToastAction({
      label: "撤销",
      onAct: () => {
        setToast(null);
        setToastAction(null);
        setViewUndo(null);
        void syncPropertyWrite(slot.doc, slot.key, slot.previous).then((ok) => {
          if (ok) bumpViewRefresh();
        });
      },
    });
  }, [viewUndo, syncPropertyWrite, bumpViewRefresh, setToast, setViewUndo]);

  // S5 行创建：view.addRow → 刷新行集与文件清单。

  const viewDocPaths = useMemo(
    () =>
      fileEntries
        .filter((e) => e.kind === "md" && e.rel_path.endsWith(".md"))
        .map((e) => e.rel_path),
    [fileEntries],
  );


  const copyBlockLink = useCallback(
    async (blockId?: string) => {
      const path = (docSession.ref.current?.path ?? null);
      if (!path) {
        setToast(UI_COPY.needDoc);
        return;
      }
      let id = blockId;
      if (!id) {
        const block = await currentBlock();
        if (!block) return;
        if (!block.block_id) {
          setToast("当前块还没有冻结 ID");
          if (testRef.current?.hook) {
            void testMarker("block_copy_link_error", {
              doc: path,
              reason: "no_block_id",
              address: block.address,
            });
          }
          return;
        }
        id = block.block_id;
      }
      try {
        const value = await executeCommand(
          "block.copyLink",
          { doc: path, blockId: id, sourceDoc: path },
          buildCommandContext(path, false),
        );
        const markdown = (value as { markdown?: string } | null)?.markdown;
        if (!markdown) {
          setToast("复制失败");
          return;
        }
        const ok = await copyText(markdown);
        setToast(ok ? `已复制 ${markdown}` : "复制失败");
        if (testRef.current?.hook) {
          void testMarker("block_copy_link", {
            doc: path,
            block_id: id,
            markdown,
            copied: ok,
          });
        }
      } catch (e: unknown) {
        setToast(errorText(e), "error");
        if (testRef.current?.hook) {
          void testMarker("block_copy_link_error", {
            doc: path,
            reason: "command_failed",
            message: errorText(e),
          });
        }
      }
    },
    [currentBlock, setToast],
  );

  const startLinkInsert = useCallback(() => {
    const path = (docSession.ref.current?.path ?? null);
    const view = editorViewRef.current;
    if (!path || !view || !view.dom.isConnected) {
      setToast(UI_COPY.needDoc);
      return;
    }
    openLinkCompletion(view);
    if (testRef.current?.hook) {
      void testMarker("link_insert_started", { doc: path });
    }
  }, [setToast]);

  const selectDoc = useCallback(
    async (relPath: string, focus = false): Promise<boolean> => {
      if (navLockRef.current === "opening") return false;
      if (relPath === (docSession.ref.current?.path ?? null)) {
        if (focus) {
          requestAnimationFrame(() => {
            document.querySelector<HTMLElement>(".cm-content")?.focus();
          });
        }
        return true;
      }
      const sessionBefore = docSession.ref.current;
      const previous = (sessionBefore?.path ?? null);
      const seq = ++navSeqRef.current;
      setNav("selecting");
      try {
        // 切换前冲刷未保存内容；失败/冲突则中止切换，不提供丢弃选项
        const canProceed = await flushBeforeNavigate(
          docSession.ref.current?.coordinator ?? null,
          "never",
          confirmDiscard,
        );
        if (seq !== navSeqRef.current) return false;
        if (!canProceed) {
          setToast("有未保存的更改，请先处理冲突或重试保存");
          return false;
        }
        const meta = vaultRef.current?.docs.find((d) => d.rel_path === relPath);
        if (meta && meta.size > 10 * 1024 * 1024) {
          const mb = (meta.size / 1024 / 1024).toFixed(1);
          setToast(`大文件 ${mb} MB，打开可能较慢`);
          if (testRef.current?.hook) {
            void testMarker("large_doc_prompt", { path: relPath, mb: Number(mb) });
          }
        }
        const content = await readDoc(relPath);
        if (seq !== navSeqRef.current) return false;
        attachDoc(relPath, content.text, content.hash, focus, sessionBefore);
        if (testRef.current?.hook) {
          void testMarker("tab_activated", { path: relPath, previous });
        }
        return true;
      } catch (e: unknown) {
        setToast(errorText(e), "error");
        return false;
      } finally {
        if (seq === navSeqRef.current) setNav("idle");
      }
    },
    /*
     * 依赖里**不能**有 `vault`：函数体读的是 `vaultRef.current`（每次渲染同步），
     * `vault` 本身未被引用。此前把它列进依赖，导致 selectDoc 在 openVaultPath 的
     * setVault 之后换身份 → test-hook effect（deps `[openVaultPath, selectDoc]`）
     * 重跑 → cleanup 把 `cancelled` 置真，而新 run 被 testStartedRef 挡掉，
     * 于是 `doc_opened` marker **永远不会发出**（S3.5 期间实测确认）。
     */
    [attachDoc, confirmDiscard, setNav, setToast],
  );

  const openBacklink = useCallback(
    async (item: LinkRecord) => {
      const sourceDoc = item.source_doc;
      let offset: number | null = null;
      try {
        const block = await blockGet(sourceDoc, item.source_block);
        offset = block.start_utf16;
      } catch (e: unknown) {
        if (testRef.current?.hook) {
          void testMarker("backlink_locate_error", {
            doc: sourceDoc,
            address: item.source_block,
            message: errorText(e),
          });
        }
      }
      if (testRef.current?.hook) {
        void testMarker("backlink_navigated", {
          target: (docSession.ref.current?.path ?? null),
          source_doc: sourceDoc,
          source_block: item.source_block,
          offset,
        });
      }
      if ((docSession.ref.current?.path ?? null) === sourceDoc) {
        if (offset === null) {
          setToast("来源块已不存在");
          return;
        }
        pendingLocateRef.current = { doc: sourceDoc, offset };
        locatePending();
        return;
      }
      pendingLocateRef.current =
        offset === null ? null : { doc: sourceDoc, offset };
      const opened = await selectDoc(sourceDoc, true);
      if (!opened && pendingLocateRef.current?.doc === sourceDoc) {
        pendingLocateRef.current = null;
      }
      if (offset === null) setToast("来源块已不存在，已打开来源文档");
    },
    [locatePending, selectDoc, setToast],
  );

  // v0.12.14 / A50：⌘/Ctrl+点击或聚焦回车跳内部链接目标；外部 URL 不动作（不引入 opener 能力）。
  const openLinkTarget = useCallback(
    async (target: { doc: string; block: string | null }) => {
      let doc = target.doc;
      let offset: number | null = null;
      if (target.block) {
        try {
          const record = await blockGetById(target.block);
          doc = record.doc;
          offset = record.start_utf16;
        } catch {
          // 块已不存在（悬空）：只打开文档，不定位。
        }
      }
      pendingLocateRef.current = offset === null ? null : { doc, offset };
      const opened = await selectDoc(doc, true);
      if (!opened && pendingLocateRef.current?.doc === doc) pendingLocateRef.current = null;
    },
    [selectDoc],
  );

  const openSearchHit = useCallback(
    async (hit: SearchHit) => {
      setUnifiedOpen(false);
      let offset: number | null = null;
      if (hit.address) {
        try {
          offset = (await blockGet(hit.path, hit.address)).start_utf16;
        } catch {
          offset = null;
        }
      }
      const current = docSession.ref.current?.path ?? null;
      if (current === hit.path) {
        if (offset !== null) {
          pendingLocateRef.current = { doc: hit.path, offset, step: "search_located" };
          locatePending();
        } else {
          requestAnimationFrame(() => {
            document.querySelector<HTMLElement>(".cm-content")?.focus();
          });
          if (hit.address) setToast("结果块已不存在，已打开文档");
        }
        if (testRef.current?.hook) {
          void testMarker("search_navigated", {
            path: hit.path,
            address: hit.address,
            offset,
          });
        }
        return;
      }
      pendingLocateRef.current =
        offset === null ? null : { doc: hit.path, offset, step: "search_located" };
      const opened = await selectDoc(hit.path, true);
      if (!opened && pendingLocateRef.current?.doc === hit.path) {
        pendingLocateRef.current = null;
      }
      if (offset === null && hit.address) setToast("结果块已不存在，已打开文档");
      if (testRef.current?.hook) {
        void testMarker("search_navigated", {
          path: hit.path,
          address: hit.address,
          offset,
          opened,
        });
      }
    },
    [locatePending, selectDoc, setToast],
  );

  const toggleBacklinks = useCallback(async () => {
    if (narrowRef.current) {
      setToast("窗口过窄，右侧面板不可用。");
      return;
    }
    const path = (docSession.ref.current?.path ?? null);
    if (!path) {
      /*
       * v0.9.0 S9：无文档时命令层没有上下文，但面板**已经开着**就必须能收起——
       * 否则关掉最后一个标签后右栏会变成一个关不掉的空面板。
       * （面板关闭且无文档时，顶栏按钮本身是禁用的，见 TopBar 的 disabled 条件。）
       */
      const next = !panelOpenRef.current;
      panelOpenRef.current = next;
      setPanelOpen(next);
      return;
    }
    try {
      await executeCommand(
        "panel.toggleBacklinks",
        null,
        buildCommandContext(path, docSession.ref.current?.coordinator?.isDirty() ?? false),
      );
      const next = !panelOpenRef.current;
      panelOpenRef.current = next;
      panelTabRef.current = "backlinks";
      setPanelTab("backlinks");
      setPanelOpen(next);
      if (testRef.current?.hook) {
        void testMarker("backlinks_toggled", { open: next, doc: path });
        void testMarker("panel_toggled", { open: next, tab: "backlinks" });
      }
    } catch (e: unknown) {
      setToast(errorText(e), "error");
    }
  }, [setPanelOpen, setPanelTab, setToast]);

  const addViewRow = useCallback(async () => {
    if (!selected) return;
    try {
      const value = await executeCommand("view.addRow", { viewPath: selected });
      const rel = (value as { rel_path?: string })?.rel_path;
      const visible = (value as { visible?: boolean })?.visible;
      // 新建行不保证满足 where 的范围条件（如 rating >= 4）：visible=false 时必须
      // 提示并提供打开入口，否则用户会以为「点了没反应」（spec §3.3 / v0.31）。
      if (visible === false && rel) {
        setToast(`已新建 ${rel}，但当前查询条件未包含它`);
        setToastAction({
          label: "打开",
          onAct: () => {
            setToast(null);
            setToastAction(null);
            void selectDoc(rel, true);
          },
        });
      } else {
        setToast(rel ? `已新建行 ${rel}` : "已新建行");
        setToastAction(null);
      }
      bumpViewRefresh();
      void refreshFilesRef.current();
      if (testRef.current?.hook) {
        void testMarker("view_row_added", { view: selected, rel_path: rel, visible });
      }
    } catch (e: unknown) {
      setToast(errorText(e), "error");
      setToastAction(null);
    }
  }, [selected, bumpViewRefresh, selectDoc, setToast]);

  const handleSelectionChange = useCallback(
    (offset: number) => {
      // 大纲当前标题高亮（S4）：只在右栏开着大纲 tab 时更新；偏移写入面板订阅的 store，
      // 不再 setState → 不再因选区变化重渲染 App / 文件树（v0.12.12 / B5）。
      if (offsetTimerRef.current !== null) clearTimeout(offsetTimerRef.current);
      offsetTimerRef.current = setTimeout(() => {
        offsetTimerRef.current = null;
        outlineOffsetStore.set(
          panelOpenRef.current && panelTabRef.current === "outline" ? offset : null,
        );
      }, 120);
      if (!panelOpenRef.current || panelTabRef.current !== "backlinks") return;
      if (currentBlockTimerRef.current !== null) {
        clearTimeout(currentBlockTimerRef.current);
      }
      currentBlockTimerRef.current = setTimeout(() => {
        currentBlockTimerRef.current = null;
        void panel.syncCurrentBlock(offset);
      }, 120);
    },
    [panel.syncCurrentBlock, outlineOffsetStore],
  );

  /** 大纲点击：同文档 reveal 到标题块起点（S4 §4.2）。 */
  const goToOutline = useCallback((item: OutlineItem) => {
    const view = editorViewRef.current;
    if (!view) return;
    const pos = Math.min(item.start_utf16, view.state.doc.length);
    view.dispatch({ selection: { anchor: pos }, scrollIntoView: true });
    view.focus();
    if (testRef.current?.hook) {
      void testMarker("outline_located", {
        doc: (docSession.ref.current?.path ?? null),
        address: item.address,
        offset: pos,
      });
    }
  }, []);

  // 测试钩子专用的回调 ref：启动期间 `openVaultPath` / `selectDoc` 会换身份
  // （setVault / setCommands 等状态更新重建 useCallback），effect 若把它们列进依赖就会
  // 重跑，cleanup 把**已经开完库**的第一轮标成 cancelled —— 于是 `vault_opened` /
  // `doc_opened` / `editor_ready` 一个都不发，GUI 测量装置采不到任何样本
  // （v0.13.4 M6-9 实测）。改为「只跑一次 + 经 ref 取最新回调」。
  const hookOpenVaultRef = useRef(openVaultPath);
  hookOpenVaultRef.current = openVaultPath;
  const hookSelectDocRef = useRef(selectDoc);
  hookSelectDocRef.current = selectDoc;

  // 测试构建专用：IRIS_TEST_HOOK=1 时自动打开 vault/doc，供 E1 证据脚本使用。
  useEffect(() => {
    let cancelled = false;
    void (async () => {
      const cfg = await testConfig();
      if (!cfg?.hook || !cfg.vault || testStartedRef.current) return;
      testStartedRef.current = true;
      testRef.current = cfg;
      await testMarker("app_started", cfg);
      await testMarker("appearance_loaded", appearanceRef.current);
      await testMarker("appearance_effective", {
        ...appearanceRef.current,
        theme_attr: document.documentElement.dataset.theme,
        fs_prose: document.documentElement.style.getPropertyValue("--fs-prose"),
        content_width:
          document.documentElement.style.getPropertyValue("--content-width"),
        heading_numbering: appearanceRef.current.headingNumbering,
      });
      // M2 S1 无窗口降级 E1：走同一 updateAppearance（写 prefs + 即时生效），
      // 不模拟 DOM 点击；键鼠/截图仍由窗口级脚本在真实桌面执行。
      // 格式 `theme:fontSize:contentWidth[:numbering]`（v0.8.0 起第四段可选：
      // `on` / `off`；缺省保持默认关）。三段旧格式继续有效。
      const drive = cfg.settings_drive?.split(":");
      if (drive && (drive.length === 3 || drive.length === 4)) {
        const theme = drive[0] === "light" || drive[0] === "dark" ? drive[0] : null;
        const fontSize = Number(drive[1]);
        const contentWidth = Number(drive[2]);
        const numberingRaw = drive.length === 4 ? drive[3] : null;
        // 第四段接受 `on` / `off` 与 `true` / `false`——验收脚本的 read_prefs /
        // TARGET_NUMBERING 用布尔字面量，命令式用法习惯 on/off，两者都认。
        const numberingOk =
          numberingRaw === null ||
          numberingRaw === "on" ||
          numberingRaw === "off" ||
          numberingRaw === "true" ||
          numberingRaw === "false";
        if (
          theme &&
          Number.isFinite(fontSize) &&
          Number.isFinite(contentWidth) &&
          numberingOk
        ) {
          const target = withAppearancePatch(DEFAULT_APPEARANCE, {
            theme,
            fontSize,
            contentWidth,
            headingNumbering: numberingRaw === "on" || numberingRaw === "true",
          });
          updateAppearance(target);
          await testMarker("settings_driven", target);
        } else {
          await testMarker("settings_drive_invalid", {
            raw: cfg.settings_drive,
          });
        }
      }
      // 监听注册必须先完成，否则首轮 index.ready / 后续 doc.changed 会丢。
      await Promise.race([
        listenersReadyRef.current,
        new Promise<void>((resolve) => setTimeout(resolve, 2000)),
      ]);
      await testMarker("listeners_ready", {
        ready: listenerStatusRef.current.ready,
        errors: listenerStatusRef.current.errors,
      });
      const ok = await hookOpenVaultRef.current(cfg.vault, false);
      if (!ok || cancelled) return;
      await testMarker("vault_opened");
      if (cfg.doc) {
        await hookSelectDocRef.current(cfg.doc, true);
        if (!cancelled) await testMarker("doc_opened");
        // E1：真实验证只读块查询（地址与 ID 两条路径）与索引一致。
        try {
          const byAddress = await blockGet(cfg.doc, cfg.block ?? "#1/¶1");
          const byId = byAddress.block_id
            ? await blockGetById(byAddress.block_id)
            : null;
          await testMarker("block_get", {
            address: byAddress.address,
            block_id: byAddress.block_id,
            kind: byAddress.kind,
            same_by_id: byId?.address === byAddress.address,
          });
        } catch (e: unknown) {
          await testMarker("block_get_error", { message: errorText(e) });
        }
        // E1：`[[` 候选查询（S2）。
        try {
          const candidates = await linkCandidates(cfg.doc, "", 10);
          await testMarker("link_candidates", {
            doc: cfg.doc,
            count: candidates.length,
            candidates,
          });
        } catch (e: unknown) {
          await testMarker("link_candidates_error", { message: errorText(e) });
        }
        // E1：文档大纲查询（S4）。
        try {
          const items = await outline(cfg.doc);
          await testMarker("outline_probe", {
            doc: cfg.doc,
            count: items.length,
            headings: items.map((item) => ({
              level: item.level,
              text: item.text,
              address: item.address,
              start_utf16: item.start_utf16,
            })),
          });
        } catch (e: unknown) {
          await testMarker("outline_probe_error", { message: errorText(e) });
        }
        // E1：链接与反链只读查询（S1）。
        try {
          const links = await linksForSource(cfg.doc);
          await testMarker("links_for_source", { doc: cfg.doc, links });
        } catch (e: unknown) {
          await testMarker("links_for_source_error", { message: errorText(e) });
        }
        if (cfg.backlink_doc) {
          try {
            const backlinks = await backlinksFor(cfg.backlink_doc);
            await testMarker("backlinks_for", {
              doc: cfg.backlink_doc,
              backlinks,
            });
          } catch (e: unknown) {
            await testMarker("backlinks_for_error", { message: errorText(e) });
          }
        }
        // S6 E1：导出浮层驱动（`docx:<dest>` / `pdf:<dest>`）——预置目标并打开
        // 浮层，「导出」由脚本按 Return（初始焦点）触发，形态与真实键盘路径一致。
        if (cfg.export_drive && !cancelled) {
          const sep = cfg.export_drive.indexOf(":");
          const fmt = cfg.export_drive.slice(0, sep);
          const dest = cfg.export_drive.slice(sep + 1);
          if ((fmt === "docx" || fmt === "pdf") && dest !== "") {
            setExportOpen({ doc: cfg.doc, format: fmt, dest });
            await testMarker("export_ui_open", { format: fmt, dest });
          } else {
            await testMarker("export_ui_open_error", {
              drive: cfg.export_drive,
            });
          }
        }
      }
      // M2 S4 无窗口 E1 抽样：真实 IPC 跑视图查询 + tag: 过滤（索引就绪后）。
      if (cfg.query_drive && !cancelled) {
        const [viewPath, tagExpr] = cfg.query_drive.split("|");
        let lastErr: unknown = null;
        for (let i = 0; i < 30; i += 1) {
          if (cancelled) return;
          try {
            const result = await viewQuery(viewPath);
            await testMarker("s4_view_query", {
              path: viewPath,
              name: result.name,
              layout: result.layout,
              rows: result.rows.map((r) => r.path),
              row_count: result.rows.length,
              errors: result.errors,
              warnings: result.warnings,
              truncated: result.truncated,
            });
            lastErr = null;
            break;
          } catch (e: unknown) {
            lastErr = e;
            await new Promise((r) => setTimeout(r, 100));
          }
        }
        if (lastErr) {
          await testMarker("s4_view_query_error", { message: errorText(lastErr) });
        }
        try {
          const list = await fileList();
          const tag = tagExpr?.startsWith("tag:") ? tagExpr.slice(4) : null;
          const tagged = tag
            ? list.entries.filter((e) => e.tags.includes(tag))
            : [];
          await testMarker("s4_tag_filter", {
            query: tagExpr ?? null,
            total: list.entries.length,
            matched: tagged.map((e) => e.rel_path),
            matched_count: tagged.length,
          });
        } catch (e: unknown) {
          await testMarker("s4_tag_filter_error", { message: errorText(e) });
        }
      }
      // M2 S5 无窗口 E1 抽样：真实 IPC 行创建 + 属性写回。
      if (cfg.edit_drive && !cancelled) {
        const [viewPath, assignment] = cfg.edit_drive.split("|");
        const eq = assignment?.indexOf("=") ?? -1;
        const field = eq > 0 ? assignment.slice(0, eq) : "title";
        const raw = eq > 0 ? assignment.slice(eq + 1) : "";
        try {
          const created = (await executeCommand("view.addRow", {
            viewPath,
          })) as { rel_path?: string };
          const rel = created.rel_path ?? null;
          await testMarker("s5_row_added", { view: viewPath, rel_path: rel });
          if (rel && field) {
            const num = Number(raw);
            const value: PropValue | null =
              raw === "" ? null : Number.isFinite(num) && raw.trim() !== "" && !Number.isNaN(num) && /^-?\d+(\.\d+)?$/.test(raw)
                ? num
                : raw;
            const result = await setPropertyAndSync({
              doc: rel,
              key: field,
              value,
              ensureSaved: async () => true,
              readDoc,
              attachDoc: async () => {},
            });
            await testMarker("s5_cell_committed", {
              doc: rel,
              field,
              value: result ? value : null,
              hash: result?.hash ?? null,
            });
          }
        } catch (e: unknown) {
          await testMarker("s5_edit_error", { message: errorText(e) });
        }
      }
    })();
    return () => {
      cancelled = true;
    };
    // 只跑一次：回调经 ref 取最新值（见上方注释）；其余闭包值在挂载时捕获即可
    // （钩子只在启动阶段用一次）。
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  // 面板打开或切回「大纲」tab 时，用当前选区初始化高亮（此前只在后续选区变化才有值）。
  useEffect(() => {
    if (!panelOpen || panelTab !== "outline") return;
    const head = editorViewRef.current?.state.selection.main.head ?? null;
    outlineOffsetStore.set(head);
  }, [panelOpen, panelTab, selected, outlineOffsetStore]);

  useEffect(() => {
    setDanglingRaws((prev) => (prev.size === 0 ? prev : new Set()));
    setLinkViewMap((prev) => (prev.size === 0 ? prev : new Map()));
    setMissingAssetMap((prev) => (prev.size === 0 ? prev : new Map()));
    setInvalidLinkMap((prev) => (prev.size === 0 ? prev : new Map()));
    setPreserveRaw(false);
    // 打开文档时光标在文首，大纲先有一个当前标题（S4）。偏移在 store 里，不触发 App 重渲染。
    outlineOffsetStore.set(null);
    externalModifiedSeqRef.current += 1;
    for (const timer of [offsetTimerRef.current, currentBlockTimerRef.current]) {
      if (timer !== null) clearTimeout(timer);
    }
    offsetTimerRef.current = null;
    currentBlockTimerRef.current = null;
    void refreshDanglingLinks();
  }, [selected, refreshDanglingLinks, outlineOffsetStore, setDanglingRaws, setInvalidLinkMap, setLinkViewMap, setMissingAssetMap, setPreserveRaw]);

  // 打开 vault 后立即刷文件清单（S5）；后续由 docs/doc 事件驱动。
  useEffect(() => {
    if (vault?.root) refreshFilesRef.current();
  }, [vault?.root]);

  const closeDoc = useCallback(() => {
    docSession.ref.current?.coordinator?.dispose();
    docSession.clear();
    editorViewRef.current = null;
    setSelected(null);
    commitEditorText("");
    setDocStatus(null);
    setConflictPath(null);
    setMissingPath(null);
  }, [setConflictPath, setDocStatus, setMissingPath, setSelected]);

  /**
   * 关闭标签后调用：默认名 + 磁盘实质空白的文档直接物理删除（v0.12.16，spec §3.2）。
   * 不弹确认、不进回收站；读盘 / 删除失败一律静默放行——关闭流程绝不因此阻塞。
   */
  const discardBlank = useCallback(
    async (relPath: string): Promise<boolean> => {
      const discarded = await discardBlankDoc(relPath, {
        read: async (path) => {
          const doc = await readDoc(path);
          return { text: doc.text, hash: doc.hash };
        },
        remove: (path, expectedHash) => executeCommand("doc.delete", { path, expectedHash }),
      });
      if (!discarded) return false;
      void refreshFilesRef.current();
      void docList().then((docs) => setVault((v) => (v ? { ...v, docs } : v)));
      if (testRef.current?.hook) {
        void testMarker("doc_discarded", { path: relPath });
      }
      return true;
    },
    [setVault],
  );

  const closeTab = useCallback(
    async (relPath: string) => {
      if (navLockRef.current !== "idle") return;
      if (relPath !== (docSession.ref.current?.path ?? null)) {
        const result = closeTabState(openTabsRef.current, relPath, (docSession.ref.current?.path ?? null));
        setOpenTabs(result.tabs);
        openTabsRef.current = result.tabs;
        if (testRef.current?.hook) {
          void testMarker("tab_closed", { path: relPath, next: result.next });
        }
        void discardBlank(relPath);
        return;
      }
      // 文件已在外部删除/移动时缓冲区只是本机副本，允许直接关闭（横幅另有另存副本）。
      const canProceed =
        missingPath === relPath
          ? true
          : await flushBeforeNavigate(
              docSession.ref.current?.coordinator ?? null,
              "never",
              confirmDiscard,
            );
      if (!canProceed) {
        setToast("有未保存的更改，请先处理冲突或重试保存");
        if (testRef.current?.hook) {
          void testMarker("tab_close_blocked", { path: relPath, reason: "dirty" });
        }
        return;
      }
      const result = closeTabState(openTabsRef.current, relPath, (docSession.ref.current?.path ?? null));
      if (result.next) {
        const opened = await selectDoc(result.next);
        if (!opened) return;
      }
      setOpenTabs(result.tabs);
      openTabsRef.current = result.tabs;
      if (testRef.current?.hook) {
        void testMarker("tab_closed", { path: relPath, next: result.next });
      }
      if (!result.next) closeDoc();
      void discardBlank(relPath);
    },
    [closeDoc, confirmDiscard, discardBlank, missingPath, selectDoc, setOpenTabs, setToast],
  );

  menuActionsRef.current.closeTab = () => {
    const path = (docSession.ref.current?.path ?? null);
    if (path) void closeTab(path);
  };

  const createDoc = useCallback(async (folderOverride?: string) => {
    if (!vault) {
      setToast(UI_COPY.needVault);
      return;
    }
    if (navLockRef.current === "opening") return;
    const sessionBefore = docSession.ref.current;
    const seq = ++navSeqRef.current;
    setNav("selecting");
    try {
      const canProceed = await flushBeforeNavigate(
        docSession.ref.current?.coordinator ?? null,
        "confirm",
        confirmDiscard,
      );
      if (seq !== navSeqRef.current) return;
      if (!canProceed) return;
      const folder =
        folderOverride ??
        (selected ? selected.split("/").slice(0, -1).join("/") || "" : "");
      type CreateResult = { rel_path: string; hash: string; mtime_ms: number };
      let created: CreateResult | null = null;
      for (let n = 1; n <= 100 && !created; n += 1) {
        const name = untitledName(n);
        try {
          created = (await executeCommand(
            "doc.create",
            { folder, name, content: "" },
            buildCommandContext(selected, docSession.ref.current?.coordinator?.isDirty() ?? false),
          )) as CreateResult;
        } catch (e: unknown) {
          if (e && typeof e === "object" && "code" in e && (e as { code: string }).code === "DOC_EXISTS") {
            continue;
          }
          throw e;
        }
      }
      if (!created) {
        setToast("同名文档过多，请手动重命名");
        return;
      }
      if (seq !== navSeqRef.current) return;
      const title = created.rel_path.split("/").pop()!.replace(/\.md$/, "");
      const meta: DocMeta = {
        rel_path: created.rel_path,
        title,
        size: 0,
        mtime_ms: created.mtime_ms,
      };
      // 树局部刷新（不重扫全库）
      setVault((v) =>
        v ? { ...v, docs: [...v.docs, meta].sort((a, b) => (a.rel_path < b.rel_path ? -1 : 1)) } : v,
      );
      attachDoc(created.rel_path, "", created.hash, true, sessionBefore);
      void refreshFilesRef.current();
      if (testRef.current?.hook) {
        void testMarker("doc_created", { path: created.rel_path, folder });
      }
      setToast(`已创建 ${created.rel_path}`);
    } catch (e: unknown) {
      setToast(errorText(e), "error");
    } finally {
      if (seq === navSeqRef.current) setNav("idle");
    }
  }, [vault, selected, attachDoc, confirmDiscard, setNav, setToast, setVault]);

  /**
   * 新建视图（v0.9.0）：落点由调用方给定，不再硬编码 `folder: "library"`。
   *
   * 此前硬编码的 `library/` 在多数库里不存在，内核 `view_create` → `create_doc` 要求目录
   * 已存在（`session.rs:1220` 拒绝空 folder、`write.rs:270` 目录不存在返回 `NOT_FOUND`），
   * 于是「新建视图」必然报「目标不存在」。`folder` 同时写进视图 frontmatter 决定**新建行**
   * 的落点，所以必须由用户当前所在目录决定，不能替用户猜。
   */
  const createView = useCallback(
    async (folder: string): Promise<string | null> => {
      if (folder === "") {
        // v0.10.2：不把用户堵在 toast 上——直接弹出落点选择（列出库里现有文件夹），
        // 选完继续创建。视图与它的新建行都会落在所选文件夹。
        setViewFolderDialog({ error: null });
        return null;
      }
      const name = `视图-${new Date().toISOString().slice(0, 10)}`;
      try {
        const value = await executeCommand(
          "view.create",
          { folder, name },
          buildCommandContext(
            selected,
            docSession.ref.current?.coordinator?.isDirty() ?? false,
          ),
        );
        const rel = (value as { rel_path?: string })?.rel_path ?? null;
        await refreshViewsRef.current();
        await refreshFilesRef.current();
        if (rel) void selectDoc(rel, true);
        return rel;
      } catch (e: unknown) {
        setToast(errorText(e), "error");
        setToastAction(null);
        return null;
      }
    },
    [selected, selectDoc, setToast, setViewFolderDialog],
  );

  const reloadFromDisk = useCallback(
    async (cause: "userCommand" | "conflictChoice" = "userCommand") => {
      const path = (docSession.ref.current?.path ?? null);
      if (!path) return;
      if (navLockRef.current === "opening") return;
      const coordinator = docSession.ref.current?.coordinator;
      const seq = ++navSeqRef.current;
      setNav("reloading");
      try {
        if (cause === "userCommand") {
          const canProceed = await flushBeforeNavigate(
            docSession.ref.current?.coordinator ?? null,
            "confirm",
            confirmDiscard,
          );
          if (seq !== navSeqRef.current) return;
          if (!canProceed) return;
        }
        const content = (await executeCommand(
          "doc.reload",
          { path },
          buildCommandContext(path, docSession.ref.current?.coordinator?.isDirty() ?? false),
        )) as DocContent;
        if (
          seq !== navSeqRef.current ||
          (docSession.ref.current?.path ?? null) !== path ||
          docSession.ref.current?.coordinator !== coordinator
        ) {
          return;
        }
        if (missingPath === path) {
          attachDoc(path, content.text, content.hash, true);
        } else {
          coordinator?.resolveConflict(content.text, content.hash);
          commitEditorText(content.text);
        }
        setConflictPath(null);
        setMissingPath(null);
        setToast("已重新载入");
      } catch (e: unknown) {
        if (
          e &&
          typeof e === "object" &&
          "code" in e &&
          (e as { code?: string }).code === "DOC_NOT_FOUND"
        ) {
          coordinator?.dispose();
          setConflictPath(null);
          setMissingPath(path);
          setToast("文件已被删除或移动");
        } else {
          setToast(errorText(e), "error");
        }
      } finally {
        if (seq === navSeqRef.current) setNav("idle");
      }
    },
    [confirmDiscard, missingPath, attachDoc, setConflictPath, setMissingPath, setNav, setToast],
  );

  const overwrite = useCallback(async () => {
    if (!selected || !docSession.ref.current?.coordinator) return;
    const coordinator = docSession.ref.current?.coordinator;
    try {
      const content = await readDoc(selected); // 取当前 hash，覆盖变成合法条件写入
      coordinator.setBaseline(content.hash);
      await coordinator.requestSave();
      if (coordinator.getStatus().kind !== "saved") {
        setToast(coordinator.getStatus().message ?? "保存未完成，请重试");
        return; // 仍冲突/失败：保留对话框
      }
      setConflictPath(null);
    } catch (e: unknown) {
      if (
        e &&
        typeof e === "object" &&
        "code" in e &&
        (e as { code?: string }).code === "DOC_NOT_FOUND"
      ) {
        setToast("文件已被删除，请选择“另存副本”");
      } else {
        setToast(errorText(e), "error");
      }
      // 保留冲突对话框，用户仍可选另存副本
    }
  }, [selected, setConflictPath, setToast]);

  const saveAsCopy = useCallback(async () => {
    if (!selected || !docSession.ref.current?.coordinator || !vault) return;
    const session = docSession.ref.current;
    try {
      const text = docSession.ref.current?.coordinator.getLatestText();
      const folder = selected.split("/").slice(0, -1).join("/") || "";
      const base = selected.split("/").pop()!.replace(/\.md$/, "");
      const stamp = new Date()
        .toISOString()
        .slice(0, 16)
        .replace("T", "-")
        .replace(":", "");
      const result = (await executeCommand(
        "doc.create",
        { folder, name: `${base} (冲突 ${stamp})`, content: text },
        buildCommandContext(selected, true),
      )) as { rel_path: string; hash: string; mtime_ms: number };
      const title = result.rel_path.split("/").pop()!.replace(/\.md$/, "");
      setVault((v) =>
        v
          ? {
              ...v,
              docs: [
                ...v.docs,
                {
                  rel_path: result.rel_path,
                  title,
                  size: text.length,
                  mtime_ms: result.mtime_ms,
                } as DocMeta,
              ].sort((a, b) => (a.rel_path < b.rel_path ? -1 : 1)),
            }
          : v,
      );
      attachDoc(result.rel_path, text, result.hash, false, session);
      setToast(`已另存副本：${result.rel_path}`);
    } catch (e: unknown) {
      setToast(errorText(e), "error");
    }
  }, [selected, vault, attachDoc, setToast, setVault]);

  const handleEditorChange = useCallback((text: string, composing: boolean) => {
    if (navLockRef.current !== "idle") return;
    if (testRef.current?.hook && !inputMarkedRef.current) {
      inputMarkedRef.current = true;
      void testMarker("input_accepted", { chars: text.length });
    }
    // 编辑器缓冲保留 `[[查询`，但保存管线只看可落盘文本：瞬态 wikilink
    // 在序列化前剥离，前置/后续正文照常入队，避免切档或关窗丢字。
    docSession.ref.current?.coordinator?.noteChange(
      sanitizeTransientWikilinks(text),
      composing,
    );
  }, []);

  const handleEditorBlur = useCallback(() => {
    if (navLockRef.current !== "idle") return;
    // 失焦一律冲刷；`[[查询` 已在 noteChange 时从可落盘文本剥离。
    void docSession.ref.current?.coordinator?.requestSave();
  }, []);

  const focusEditor = useCallback(() => {
    if (!(docSession.ref.current?.path ?? null)) return;
    requestAnimationFrame(() => {
      document.querySelector<HTMLElement>(".cm-content")?.focus();
    });
  }, []);

  // v0.11.19：统一搜索（⌘P 打开；⌘⇧F 为锚定内容区的别名）
  const openUnifiedSearch = useCallback((anchor?: "content") => {
    if (!vaultRef.current) {
      setToast(UI_COPY.needVault);
      return;
    }
    setPaletteOpen(false);
    setUnifiedAnchor(anchor);
    setUnifiedOpen(true);
    if (testRef.current?.hook) void testMarker("search_opened");
  }, [setToast]);

  const closeSearch = useCallback(() => {
    setUnifiedOpen(false);
    focusEditor();
  }, [focusEditor]);

  // 命令面板：打开与执行。需参数的命令由外壳供给参数源（对话框 / 统一搜索），再走命令层。
  const openPalette = useCallback(async () => {
    // 用 ref 取当前文档：快捷键监听可能比 React 状态晚一拍注册。
    const path = (docSession.ref.current?.path ?? null);
    const context = buildCommandContext(path, docSession.ref.current?.coordinator?.isDirty() ?? false);
    try {
      const items = await listCommands(context);
      // v0.10.2：面板可见性统一由 commandPaletteModel 决定（隐藏 6 条缺参数的死入口，
      // 它们各有正确位置；property.set 也在其中）。此前这里只剔 property.set，
      // 于是其它 5 条在面板里点了只弹「需要参数：…」。
      applyCommandList(items);
      const view = editorViewRef.current;
      const inTable = view ? hasTableTarget(view.state) : false;
      setPaletteUnavailable(
        inTable ? new Set() : new Set(Object.keys(TABLE_COMMAND_ACTIONS)),
      );
      if (testRef.current?.hook) {
        void testMarker("palette_opened", {
          selected: path,
          has_doc: context.hasDoc,
          count: items.length,
        });
      }
    } catch (e: unknown) {
      setToast(errorText(e), "error");
    }
    setUnifiedOpen(false);
    setPaletteOpen(true);
  }, [applyCommandList, setToast]);

  // app.openSettings 是宿主 UI 意图；设置面板由外壳渲染（无 vault 亦可开）。
  const openSettings = useCallback(async () => {
    try {
      const context = buildCommandContext(
        selected,
        docSession.ref.current?.coordinator?.isDirty() ?? false,
      );
      const value = await executeCommand("app.openSettings", null, context);
      if (
        value &&
        typeof value === "object" &&
        (value as { action?: string }).action === "openSettings"
      ) {
        setSettingsOpen(true);
        if (testRef.current?.hook) void testMarker("settings_opened", {});
      }
    } catch (e: unknown) {
      setToast(errorText(e), "error");
    }
  }, [selected, setToast]);

  // 改一项即写 prefs + 即时生效；写失败提示并回退默认（spec §3.5）。
  const updateAppearance = useCallback((patch: Partial<Appearance>) => {
    const next = withAppearancePatch(appearanceRef.current, patch);
    const error = saveAppearance(next);
    if (error) {
      setAppearance({ ...DEFAULT_APPEARANCE });
      setAppearanceError(error);
      setToast(error);
      if (testRef.current?.hook) {
        void testMarker("settings_save_failed", { message: error });
      }
      return;
    }
    setAppearance(next);
    setAppearanceError(null);
    if (testRef.current?.hook) void testMarker("settings_changed", next);
  }, [setToast]);

  // M6-7D：index.rebuild / index.verify 走「确认 → 进度 → 取消」的可取消长任务路径。
  const [longTask, setLongTask] = useState<IndexTaskState | null>(null);

  // 进度按 runId 过滤：只有本次运行的 index.progress 驱动这条进度条。
  useEffect(() => {
    const runId = longTask?.runId;
    if (!runId) return;
    const un = listenKernel<{ done: number; total: number }>(
      "index.progress",
      (payload) => {
        setLongTask((prev) =>
          prev && prev.runId === runId
            ? { ...prev, done: payload.done, total: payload.total }
            : prev,
        );
      },
      { runId },
    );
    let cancelled = false;
    void un.then((dispose) => {
      if (cancelled) dispose();
    });
    return () => {
      cancelled = true;
      void un.then((dispose) => dispose());
    };
  }, [longTask?.runId]);

  const startIndexTask = useCallback(
    async (id: "index.rebuild" | "index.verify", label: string) => {
      if (longTask) {
        // 已有索引任务在跑：再起一个会让先前的运行失去取消入口，直接拒绝。
        setToast(`已有${longTask.label}在进行，请先取消或等待完成`, "error");
        return;
      }
      const runId = newRunId();
      setLongTask({ id, label, runId, done: 0, total: 0, cancelling: false });
      try {
        const context = buildCommandContext(
          selected,
          docSession.ref.current?.coordinator?.isDirty() ?? false,
        );
        const value = (await executeCommand(id, null, context, runId)) as
          | { docs?: number; blocks?: number }
          | null;
        setToast(`${label}完成：${value?.docs ?? 0} 篇文档`);
        refreshIndexRef.current();
      } catch (e: unknown) {
        const code = (e as { code?: string } | null)?.code;
        if (code === "CANCELLED") {
          setToast(`${label}已取消，索引未改动`);
        } else if (code === "TIMED_OUT") {
          setToast(`${label}超时（超过 600 秒预算），索引未改动`, "error");
        } else {
          setToast(errorText(e), "error");
        }
      } finally {
        // 取消 / 超时不会发 index.ready，状态栏可能停在「索引中」——回查一次真实状态。
        refreshIndexRef.current();
        setLongTask((prev) => (prev && prev.runId === runId ? null : prev));
      }
    },
    [longTask, selected, setToast],
  );

  const cancelLongTask = useCallback(async () => {
    if (!longTask || longTask.cancelling) return;
    const runId = longTask.runId;
    setLongTask((prev) =>
      prev && prev.runId === runId ? { ...prev, cancelling: true } : prev,
    );
    try {
      const result = await cancelCommand(runId);
      if (!result.accepted) {
        setToast("无法取消：任务已进入提交或已完成");
        // 取消被拒（任务已进入提交或完成）：不能继续挂着「正在取消…」，否则页面卡死。
        setLongTask((prev) =>
          prev && prev.runId === runId ? { ...prev, cancelling: false } : prev,
        );
      }
    } catch {
      setLongTask((prev) =>
        prev && prev.runId === runId ? { ...prev, cancelling: false } : prev,
      );
    }
  }, [longTask, setToast]);

  // 确认 + 启动长任务：命令面板与设置页「索引与维护」共用同一套文案与入口，
  // 不在两处各写一份（否则必然漂移）。
  const confirmAndStartIndexTask = useCallback(
    async (id: "index.rebuild" | "index.verify") => {
      const what = id === "index.rebuild" ? "全量重建索引" : "全量校验索引与文件一致";
      const ok = await dialogConfirm(
        `${what}？期间保存与检索会变慢；文件本身不会被修改。`,
        { title: "Iris", okLabel: "继续", cancelLabel: "取消" },
      );
      if (!ok) return;
      await startIndexTask(id, what);
    },
    [startIndexTask],
  );

  const runCommand = async (id: string) => {
    setPaletteOpen(false);
    if (id === "app.openVault") return void openVault();
    if (id === "doc.openQuickly") {
      if (!vault) {
        setToast(UI_COPY.needVault);
        return;
      }
      try {
        const context = buildCommandContext(
          selected,
          docSession.ref.current?.coordinator?.isDirty() ?? false,
        );
        await executeCommand("doc.openQuickly", { query: null }, context);
        openUnifiedSearch();
      } catch (e: unknown) {
        setToast(errorText(e), "error");
      }
      return;
    }
    if (id === "doc.create") return void createDoc();
    if (id === "index.rebuild" || id === "index.verify") {
      // 重建 / 校验期间保存与检索会变慢，必须先问一次；确认后走可取消的长任务路径
      // （M6-7D：进度条 + 取消入口）。确认与启动是共用函数，设置页走同一处。
      await confirmAndStartIndexTask(id);
      return;
    }
    /*
     * v0.11.19（ADR-0038）：`app.openSettings` / `doc.save` / `doc.rename` / `doc.move` /
     * `panel.toggleBacklinks` / `export.docx` / `export.pdf` / `view.create` 八条随入口收敛
     * 砍出命令面板。各自的常驻入口（状态栏齿轮 / ⌘S 与自动保存 / 文件行 ⋯ 菜单 / 顶栏
     * 开关与 ⌘⇧B / 右缘导出按钮 / 侧栏视图分区）直接调对应函数、不经这里——分支留着
     * 就是无人能到达的死代码，故删。
     */
    if (id === "doc.reload" && selected) return void reloadFromDisk("userCommand");
    if (id === "block.freeze") return void freezeCurrentBlock();
    if (id === "block.copyLink") return void copyBlockLink();
    if (id === "link.insert") return startLinkInsert();
    if (id.startsWith("table.")) {
      // M3 S5 表格组件：内核返回宿主意图，表块重写由组件执行（commands.md M3）
      try {
        const context = buildCommandContext(
          selected,
          docSession.ref.current?.coordinator?.isDirty() ?? false,
        );
        await executeCommand(id, null, context);
        const view = editorViewRef.current;
        const action = TABLE_COMMAND_ACTIONS[id];
        const ok = view && action ? runTableAction(view, action) : false;
        if (!ok) {
          // 子集闸门等场景给出具体原因（改写会丢内容），否则用通用提示
          setToast(lastTableActionError() ?? "不在可编辑表格中", "error");
        } else {
          focusEditor();
        }
      } catch (e: unknown) {
        setToast(errorText(e), "error");
      }
      return;
    }
    if (id === "editor.toggleSource") {
      try {
        const context = buildCommandContext(
          selected,
          docSession.ref.current?.coordinator?.isDirty() ?? false,
        );
        const value = await executeCommand(id, null, context);
        if (
          value &&
          typeof value === "object" &&
          (value as { action?: string }).action === "toggleSource"
        ) {
          const next = !sourceMode;
          setSourceMode(next);
          setToast(next ? "源码模式" : "普通模式");
          focusEditor();
          if (testRef.current?.hook) {
            void testMarker("source_mode", {
              mode: next ? "source" : "normal",
              doc: (docSession.ref.current?.path ?? null),
            });
          }
        }
      } catch (e: unknown) {
        setToast(errorText(e), "error");
      }
      return;
    }
    if (id === "editor.normalizeParagraphs") {
      try {
        const context = buildCommandContext(
          selected,
          docSession.ref.current?.coordinator?.isDirty() ?? false,
        );
        const value = await executeCommand(id, null, context);
        if (
          value &&
          typeof value === "object" &&
          (value as { action?: string }).action === "normalizeParagraphs"
        ) {
          const view = editorViewRef.current;
          const changed = view ? normalizeParagraphs(view) : false;
          if (changed) {
            setToast("已把段落内的软换行转为空行");
            focusEditor();
          } else {
            setToast("没有可改写的软换行");
          }
        }
      } catch (e: unknown) {
        setToast(errorText(e), "error");
      }
      return;
    }
    if (id === "editor.focusMode") {
      try {
        const context = buildCommandContext(
          selected,
          docSession.ref.current?.coordinator?.isDirty() ?? false,
        );
        const value = await executeCommand(id, null, context);
        if (
          value &&
          typeof value === "object" &&
          (value as { action?: string }).action === "toggleFocusMode"
        ) {
          const next = !focusMode;
          setFocusMode(next);
          if (next) {
            setSidebarCollapsed(true);
            setPanelOpen(false);
          }
          setToast(next ? "专注模式" : "退出专注模式");
          focusEditor();
        }
      } catch (e: unknown) {
        setToast(errorText(e), "error");
      }
      return;
    }
    try {
      const descriptor = commands.find((command) => command.id === id);
      const required = (descriptor?.params ?? []).filter((p) => p.required).map((p) => p.name);
      if (required.length > 0) {
        // 必填参数的命令不能从命令面板裸调（内核会返回 INVALID_PARAMS）。给可执行指引，
        // 而不是把内核错误码抛给用户。folder.create / links.rewrite / view.state /
        // view.addRow / export.typst 都属此类。
        setToast(
          `「${descriptor?.title ?? id}」需要在对应位置操作（需要参数：${required.join("、")}）`,
          "error",
        );
        return;
      }
      const context = buildCommandContext(selected, docSession.ref.current?.coordinator?.isDirty() ?? false);
      await executeCommand(id, null, context);
      // M6-8G：插件启停 / 授权 / 撤权成功后准入快照变了 → 围栏注册表与状态栏插槽要跟着变。
      if (id.startsWith("app.plugin")) refreshPluginAdmission();
      setToast(describeResult(id, descriptor?.title));
    } catch (e: unknown) {
      setToast(errorText(e), "error");
    }
  };

  const shortcutsPaused =
    navLock !== "idle" ||
    missingPath !== null ||
    conflictPath !== null ||
    paletteOpen ||
    unifiedOpen ||
    settingsOpen;

  useEffect(() => {
    if (shortcutsPaused) return;
    return bindShortcuts([
      { key: "k", meta: true, handler: () => void openPalette() },
      // ⌘P 经命令层（改动前即如此）：doc.openQuickly 是返回宿主意图的命令，注册表仍是
      // 这条快捷键的唯一真相。ADR-0038 砍掉它的面板条目后，调用方只剩这里与侧栏搜索入口。
      { key: "p", meta: true, handler: () => void runCommand("doc.openQuickly") },
      // ⌘⇧F 是统一搜索锚定内容区的别名：直接开浮层（与 ⌘⇧B / ⌘S 同一做法）。
      // search.fullText 是「执行检索」的命令（必填 query），不是宿主意图——开浮层的时机
      // 没有查询词可传，真正的检索在浮层里按 `search_full_text` IPC 发起。
      { key: "f", meta: true, shift: true, handler: () => openUnifiedSearch("content") },
      { key: "o", meta: true, handler: () => void openVault() },
      { key: "n", meta: true, handler: () => void createDoc() },
      {
        key: "b",
        meta: true,
        shift: true,
        handler: () => void toggleBacklinks(),
      },
      {
        key: "s",
        meta: true,
        handler: () => {
          void docSession.ref.current?.coordinator?.requestSave();
        },
      },
    ]);
  }, [openVault, createDoc, openPalette, openUnifiedSearch, shortcutsPaused, toggleBacklinks, vault]);

  useEffect(() => {
    if (navLock !== "idle" || missingPath || conflictPath) {
      setPaletteOpen(false);
      setUnifiedOpen(false);
    }
  }, [navLock, missingPath, conflictPath]);

  useEffect(() => {
    const epoch = epochRef.current;
    const context = buildCommandContext(
      missingPath ? null : selected,
      docSession.ref.current?.coordinator?.isDirty() ?? false,
    );
    listCommands(context)
      .then((next) => {
        if (epochRef.current === epoch) applyCommandList(next);
      })
      .catch(() => undefined);
  }, [applyCommandList, vault?.root, selected, missingPath, docStatus?.kind, docStatus?.baselineHash]);

  // 关窗流程里要调 discardBlank（稳定引用），走 ref 以免给这个 effect 增依赖。
  const discardBlankRef = useRef(discardBlank);
  discardBlankRef.current = discardBlank;

  // 关闭前冲刷
  useEffect(() => {
    const unlisten = getCurrentWindow().onCloseRequested(async (event) => {
      if (closingRef.current) return;
      const coordinator = docSession.ref.current?.coordinator ?? null;
      // 退出时同样销毁「默认名 + 磁盘空白」的标签（v0.12.16）：否则这些文件会在下次
      // 启动时留在库里、却没有标签指向它们。存在候选标签才需要拦下关窗流程。
      const candidates = openTabsRef.current.filter((t) => isUntitledPath(t.relPath));
      if (!coordinator?.isDirty() && candidates.length === 0) return; // 默认放行
      event.preventDefault();
      closingRef.current = true;
      // 交出异步收尾后不再立刻复位（否则二次关窗请求会重入）；收尾结束才复位，
      // 这样 `close()` 真的失败时用户仍能再次发起关窗。
      let handedOff = false;
      try {
        const finish = () => {
          handedOff = true;
          void (async () => {
            try {
              // best-effort 销毁设时序上限：读盘 / 删除的 IPC 万一挂住，也绝不能把关窗卡住。
              await Promise.race([
                (async () => {
                  for (const tab of candidates) await discardBlankRef.current(tab.relPath);
                })(),
                new Promise((resolve) => setTimeout(resolve, DISCARD_BEFORE_QUIT_MS)),
              ]);
            } finally {
              closingRef.current = false;
              void getCurrentWindow().close();
            }
          })();
        };
        if (coordinator) {
          await saveBeforeClose(
            coordinator,
            async (message) => {
              try {
                return await dialogConfirm(message, {
                  title: "Iris",
                  okLabel: "关闭",
                  cancelLabel: "取消",
                });
              } catch {
                // 对话框失败按取消处理，不能把关窗流程卡在未处理拒绝上。
                return false;
              }
            },
            finish,
          );
        } else {
          finish();
        }
      } finally {
        if (!handedOff) closingRef.current = false;
      }
    });
    return () => {
      void unlisten.then((f) => f());
    };
  }, []);

  // Windows 自绘标题栏（ADR-0026）：跟踪最大化状态，供图标切换与窗口描边使用。
  const platform = usePlatform();
  const isWindows = platform === "windows";
  const [maximized, setMaximized] = useState(false);

  useEffect(() => {
    if (!isWindows) return;
    const win = getCurrentWindow();
    let unlisten: (() => void) | undefined;
    const sync = () => {
      void win
        .isMaximized()
        .then(setMaximized)
        .catch(() => undefined);
    };
    sync();
    void win
      .onResized(sync)
      .then((f) => {
        unlisten = f;
      })
      .catch(() => undefined);
    return () => {
      unlisten?.();
    };
  }, [isWindows]);

  const windowControls = isWindows
    ? {
        maximized,
        onMinimize: () => {
          void Promise.resolve(getCurrentWindow().minimize()).catch(() => undefined);
        },
        onToggleMaximize: () => {
          void Promise.resolve(getCurrentWindow().toggleMaximize()).catch(() => undefined);
        },
        // 走既有 onCloseRequested 守卫：脏文档先保存再关。
        onClose: () => {
          void Promise.resolve(getCurrentWindow().close()).catch(() => undefined);
        },
      }
    : undefined;

  useEffect(() => {
    if (!toastText) {
      setToastLeaving(false);
      setToastAction(null);
      return;
    }
    setToastLeaving(false);
    const hold = toastAction ? 6500 : 2500;
    // v0.6.0 S3：退场时长读 token，不再写死 120（CSS 的 .toastLeaving 用 --dur-exit）。
    const fade = setTimeout(() => setToastLeaving(true), hold - motionMs("--dur-exit"));
    const clear = setTimeout(() => {
      setToast(null);
      setToastAction(null);
    }, hold);
    return () => {
      clearTimeout(fade);
      clearTimeout(clear);
    };
  }, [toastText, toastAction, setToast]);

  const docTitles = useMemo(() => {
    const map: Record<string, string> = {};
    for (const doc of vault?.docs ?? []) map[doc.rel_path] = doc.title;
    return map;
  }, [vault?.docs]);
  docTitlesRef.current = docTitles;

  useEffect(() => {
    saveNumberPref("sidebarWidth", sidebarWidth);
  }, [sidebarWidth]);

  useEffect(() => {
    saveNumberPref("panelWidth", panelWidth);
  }, [panelWidth]);

  useEffect(() => {
    const onResize = () => {
      setViewportWidth(window.innerWidth);
      setSidebarWidth((width) =>
        Math.min(width, Math.max(SIDEBAR_MIN, window.innerWidth - CONTENT_MIN)),
      );
      setPanelWidth((width) =>
        // 480 = SIDEBAR_MAX（v0.9.0 S9：此前是裸字面量，与 breakpoints.ts 各写一遍）
        Math.min(width, Math.max(PANEL_MIN, window.innerWidth - SIDEBAR_MAX)),
      );
    };
    window.addEventListener("resize", onResize);
    return () => window.removeEventListener("resize", onResize);
  }, []);

  // 三栏争宽：先保正文 360px，再依次夹取右栏与左栏，避免 881px 附近把正文压没。
  useEffect(() => {
    if (narrow) return;
    const available = Math.max(CONTENT_MIN, viewportWidth - CONTENT_MIN);
    const maxPanel = Math.min(
      PANEL_MAX,
      Math.max(PANEL_MIN, available - (sidebarCollapsed ? 0 : sidebarWidth)),
    );
    const nextPanel = panelOpen ? Math.min(panelWidth, maxPanel) : panelWidth;
    if (panelOpen && nextPanel !== panelWidth) setPanelWidth(nextPanel);
    if (!panelOpen) return;
    const maxSidebar = Math.min(
      SIDEBAR_MAX,
      Math.max(SIDEBAR_MIN, available - nextPanel),
    );
    if (sidebarWidth > maxSidebar) setSidebarWidth(maxSidebar);
  }, [sidebarWidth, panelWidth, sidebarCollapsed, panelOpen, narrow, viewportWidth]);

  useEffect(() => {
    if (!narrow || !panelOpenRef.current) return;
    panelOpenRef.current = false;
    setPanelOpen(false);
    if (testRef.current?.hook) {
      void testMarker("panel_toggled", { open: false, reason: "narrow" });
    }
  }, [narrow, setPanelOpen]);

  // ≤520px：侧栏自动收起（此前只有右栏会，窄屏下用户必须手动收左栏）。
  // 收起后仍可用顶栏按钮手动展开——这里只在进入紧凑档时收一次，不锁死。
  useEffect(() => {
    if (!compact || sidebarCollapsed) return;
    setSidebarCollapsed(true);
    if (testRef.current?.hook) {
      void testMarker("sidebar_toggled", { open: false, reason: "compact" });
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [compact]);

  // 右栏退出 = `--dur-exit`（120ms，v0.10.2 订正原注释的 160ms）：条件卸载会截断动画，
  // 因此保留挂载到动画结束（时长由 motionMs 读 token，含减少动态效果）。
  useEffect(() => {
    if (panelOpen) {
      setPanelMounted(true);
      setPanelClosing(false);
      return;
    }
    if (!panelMounted) return;
    setPanelClosing(true);
    const timer = setTimeout(() => {
      setPanelMounted(false);
      setPanelClosing(false);
    }, motionMs("--dur-exit")); // v0.6.0 S3：不再写死 160
    return () => clearTimeout(timer);
  }, [panelOpen, panelMounted, setPanelClosing, setPanelMounted]);

  useEffect(() => {
    if (!testRef.current?.hook) return;
    const measure = () => {
      const rect = (selector: string) => {
        const el = document.querySelector<HTMLElement>(selector);
        if (!el) return null;
        const box = el.getBoundingClientRect();
        return { x: box.x, y: box.y, w: box.width, h: box.height };
      };
      void testMarker("chrome_geometry", {
        dpr: window.devicePixelRatio,
        bar: rect("[data-shell-topbar]"),
        sidebarToggle: rect("[data-chrome-sidebar-toggle]"),
        tablist: rect("[data-chrome-tablist]"),
        tab: rect("[data-chrome-tab-shell]"),
        tabButton: rect("[data-chrome-tab]"),
        newNote: rect("[data-chrome-new]"),
        panelButton: rect("[data-chrome-panel]"),
        settings: rect("[data-chrome-settings]"),
        panel: rect("[data-right-panel]"),
        rail: rect("[data-chrome-rail]"),
        railPalette: rect("[data-chrome-palette]"),
        railExport: rect("[data-chrome-export]"),
      });
    };
    const frame = requestAnimationFrame(measure);
    const timer = setTimeout(measure, 700);
    window.addEventListener("resize", measure);
    return () => {
      cancelAnimationFrame(frame);
      clearTimeout(timer);
      window.removeEventListener("resize", measure);
    };
  }, [openTabs.length, selected, sidebarCollapsed, panelOpen, narrow]);

  // —— v0.12.12 B5-B（G15 重估）：FileTree 身份稳定化 ——
  //
  // v0.11.16 曾因「稳定化 entries 后 19-hover-selected-view 行背景确定性漂移、机制未明」
  // 而放弃，连 `memo(FileTree)` 与 10 个 useCallback 也没上。本版用 20k entries 的
  // 用 20k entries 的 React Profiler 重新度量（v0.12.12，装置已随 B5 诊断测试删除）：
  // 现状每次父级重渲染 ~185ms；只稳定 entries 仍 ~173ms（内部 memo 大多不命中）；
  // 完整稳定化（entries + 全部 props + memo(FileTree)）~0ms。收益成立，故全部落地。
  // 稳定化后按规则复跑 17/18/19 视觉状态并查明/记录漂移机制（见 v0.12.12 result）。
  //
  // `treeWarnings` / `docPaths` 自 v0.11.16 已 memo（各自单独上时视觉回归 3/3 全过）。
  const treeWarnings = useMemo(
    () => [...(vault?.warnings ?? []), ...fileWarnings],
    [vault?.warnings, fileWarnings],
  );
  const docPaths = useMemo(
    () => (vault?.docs ?? []).map((d) => d.rel_path),
    [vault],
  );

  // v0.12.12 B5-B / G15：FileTree 的 20k 每次 App 渲染重建（Profiler ~185ms）要消失，
  // entries 与所有回调的引用都必须稳定，否则 memo(FileTree) 不会命中。
  const treeEntries = useMemo(
    () => fileEntries.filter((e) => !viewPaths.has(e.rel_path)),
    [fileEntries, viewPaths],
  );
  const selectedRef = useRef(selected);
  selectedRef.current = selected;
  const runCommandRef = useRef(runCommand);
  runCommandRef.current = runCommand;

  const onOpenEntry = useCallback(
    (entry: FileEntry) => void selectDoc(entry.rel_path),
    [selectDoc],
  );
  const onCreateDocFromTree = useCallback(
    (folder: string) => void createDoc(folder),
    [createDoc],
  );
  const onOpenSearchFromTree = useCallback(() => {
    void runCommandRef.current("doc.openQuickly");
  }, []);
  const onCreateFolderFromTree = useCallback(async (folder: string, name: string) => {
    const result = (await executeCommand(
      "folder.create",
      { folder, name },
      buildCommandContext(
        selectedRef.current,
        docSession.ref.current?.coordinator?.isDirty() ?? false,
      ),
    )) as { rel_path: string };
    await refreshFilesRef.current();
    if (testRef.current?.hook) {
      void testMarker("folder_created", { path: result.rel_path });
    }
    return result.rel_path;
    // docSession.ref 是稳定引用（useRef 对象），列出来只为消掉 exhaustive-deps 警告，
    // 不影响 memo(FileTree) 命中。
  }, [docSession.ref]);
  const onSelectAttachmentFromTree = useCallback((relPath: string) => {
    if (testRef.current?.hook) {
      void testMarker("asset_selected", { rel: relPath });
    }
  }, []);
  const onRequestRenameFromTree = useCallback(
    (relPath: string) => openRelocateDialog("rename", relPath),
    [openRelocateDialog],
  );
  const onRequestMoveFromTree = useCallback(
    (relPath: string) => openRelocateDialog("move", relPath),
    [openRelocateDialog],
  );
  const onRequestExportFromTree = useCallback((relPath: string) => {
    setExportOpen({ doc: relPath, format: "docx" });
  }, []);
  const onRequestDeleteFromTree = useCallback((relPath: string) => {
    void dialogConfirm(
      `确定要删除「${relPath}」吗？此操作不可恢复。`,
      { title: "Iris", okLabel: "删除", cancelLabel: "取消" },
    ).then((ok) => {
      if (!ok) return;
      void (async () => {
        try {
          // spec I9：删除也是写入，必须声明调用方看到的那一版。活动文档直接用
          // 保存协调器的 baselineHash；非活动文档先 readDoc 取磁盘 hash。
          // 外部改写后删除返回 WRITE_CONFLICT，而不是静默销毁较新内容。
          const session = docSession.ref.current;
          const expectedHash =
            session?.path === relPath
              ? session.coordinator.getStatus().baselineHash
              : (await readDoc(relPath)).hash;
          await executeCommand("doc.delete", {
            path: relPath,
            expectedHash,
          });
          setToast(`已删除 ${relPath}`);
          void refreshFilesRef.current();
          void docList().then((docs) => setVault((v) => (v ? { ...v, docs } : v)));
        } catch (e: unknown) {
          setToast(errorText(e), "error");
        }
      })();
    });
    // 同上：稳定引用，仅为消掉 exhaustive-deps 警告。
  }, [docSession.ref, setToast, setVault]);
  const onTestMarkerFromTree = useCallback(
    (step: string, data?: Record<string, unknown>) => {
      if (testRef.current?.hook) void testMarker(step, data);
    },
    [],
  );

  return (
    <div
      className={styles.app}
      data-nav-lock={navLock}
      data-platform={platform}
      data-maximized={isWindows && maximized ? "true" : undefined}
    >
      <TopBar
        tabs={openTabs.map((tab) => ({
          relPath: tab.relPath,
          title: docTitles[tab.relPath] ?? tab.title,
        }))}
        active={selected}
        dirty={!!docStatus && docStatus.kind !== "saved"}
        hasVault={vault !== null}
        chromeOnly={vault === null}
        sidebarCollapsed={sidebarCollapsed}
        panelOpen={panelOpen && !narrow}
        panelAvailable={!narrow}
        platform={platform}
        windowControls={windowControls}
        onOpenVault={isWindows ? () => menuActionsRef.current.openVault() : undefined}
        onActivate={(relPath) => void selectDoc(relPath)}
        onClose={(relPath) => void closeTab(relPath)}
        onCreate={() => void createDoc()}
        onToggleSidebar={() => {
          const next = !sidebarCollapsed;
          setSidebarCollapsed(next);
          if (testRef.current?.hook) {
            void testMarker("sidebar_toggled", { open: !next });
          }
        }}
        onTogglePanel={() => void toggleBacklinks()}
      />
      {navLock === "opening" && (
        <div className={styles.indexingBar} role="status">
          <span>正在打开文件夹并建立索引…</span>
          {openRunId && (
            <button type="button" onClick={() => void cancelOpenVault()}>
              取消
            </button>
          )}
        </div>
      )}
      {longTask && (
        <div className={styles.indexingBar} role="status">
          <span>
            {longTask.label}
            {longTask.total > 0 ? `：${longTask.done}/${longTask.total}` : "…"}
          </span>
          <button
            type="button"
            onClick={() => void cancelLongTask()}
            disabled={longTask.cancelling}
          >
            {longTask.cancelling ? "正在取消…" : "取消"}
          </button>
        </div>
      )}
      {vault ? (
      <div className={styles.main}>
        <aside
          id="file-sidebar"
          className={styles.sidebar}
          data-collapsed={sidebarCollapsed ? "true" : undefined}
          inert={sidebarCollapsed}
          style={{ "--sidebar-w": `${sidebarWidth}px` } as CSSProperties}
        >
          <ScopedErrorBoundary label="文件栏">
          {vault ? (
            <FileTree
              key={vault.root}
              entries={treeEntries}
              folders={fileFolders}
              warnings={treeWarnings}
              rootName={vault.name}
              vaultRoot={vault.root}
              selected={selected}
              onOpen={onOpenEntry}
              onCreateDoc={onCreateDocFromTree}
              views={viewItems}
              onCreateView={createView}
              onOpenSearch={onOpenSearchFromTree}
              searchHint={hintKey("P")}
              onCreateFolder={onCreateFolderFromTree}
              onSelectAttachment={onSelectAttachmentFromTree}
              onRequestRename={onRequestRenameFromTree}
              onRequestMove={onRequestMoveFromTree}
              onRequestExport={onRequestExportFromTree}
              onRequestDelete={onRequestDeleteFromTree}
              onTestMarker={onTestMarkerFromTree}
            />
          ) : null}
          </ScopedErrorBoundary>
        </aside>
        {!sidebarCollapsed && (
          <Resizer
            orientation="vertical"
            className={styles.sideResizer}
            value={sidebarWidth}
            min={SIDEBAR_MIN}
            max={Math.min(
              SIDEBAR_MAX,
              Math.max(
                SIDEBAR_MIN,
                viewportWidth - (panelOpen ? panelWidth : 0) - CONTENT_MIN,
              ),
            )}
            label="调整侧栏宽度"
            onChange={setSidebarWidth}
          />
        )}

        <main className={styles.content}>
          <EditorRail
            onOpenPalette={() => void openPalette()}
            paletteHint={hintKey("K")}
            onExport={() => {
              if (!selected) {
                setToast(UI_COPY.needDoc);
                return;
              }
              setExportOpen({ doc: selected, format: "docx" });
            }}
            canExport={selected !== null}
          />
          <ScopedErrorBoundary label="编辑区">
          <div className={styles.contentBody}>
            {!selected && (
              <div className={styles.contentEmpty}>
                <p className={`${styles.emptyTitle} ${styles.emptyTitleSmall}`}>
                  未选择文档
                </p>
                <p className={styles.emptyHint}>从左侧选择一篇笔记，或按 {hintKey("N")} 新建。</p>
              </div>
            )}
            {selected && (
              <div className={styles.docWrap}>
                {missingPath && (
                  <div className={styles.externalBar} role="status">
                    <span>「{missingPath}」已在外部删除或移动，缓冲仅为本机副本</span>
                    <button
                      type="button"
                      onClick={() => void reloadFromDisk("conflictChoice")}
                    >
                      重新载入
                    </button>
                    <button type="button" onClick={() => void saveAsCopy()}>
                      另存副本
                    </button>
                    <button type="button" onClick={() => void closeTab(selected)}>
                      关闭文档
                    </button>
                  </div>
                )}
                {selectedIsView && viewSourceMode && (
                  <div className={styles.viewSourceBar} role="status">
                    <span>正在编辑视图源码（frontmatter 与 iris 块）</span>
                    <button type="button" onClick={() => void returnToView()}>
                      返回表格
                    </button>
                  </div>
                )}
                {selectedIsView && !viewSourceMode ? (
                  <ViewPane
                    key={selected}
                    docPath={selected}
                    refreshKey={viewRefresh}
                    onOpenDoc={(relPath) => void selectDoc(relPath, true)}
                    onEditSource={editViewSource}
                    onCommitProperty={commitViewCell}
                    onAddRow={addViewRow}
                    docPaths={viewDocPaths}
                    onShowParseErrors={
                      // 清单为空时不给入口（点了没反应就是死控件）。专注模式下状态栏
                      // 不渲染，点击入口先退出专注模式再打开浮层——spec §2.6「给出查看
                      // 解析错误的入口」没有专注模式例外。
                      parseErrors.length > 0
                        ? () => {
                            if (focusMode) setFocusMode(false);
                            setParseErrorsOpen(true);
                          }
                        : undefined
                    }
                    parseErrorsOpen={parseErrorsOpen}
                    onMarker={(step, data) => {
                      if (testRef.current?.hook) void testMarker(step, data);
                    }}
                  />
                ) : (
                <DocEditor
                  key={selected}
                  text={editorText}
                  docRevision={docRevision}
                  readOnly={
                    docStatus?.kind === "conflict" ||
                    selectedReadOnly ||
                    missingPath !== null ||
                    propertyWriting ||
                    navLock !== "idle"
                  }
                  autoFocus={editorFocus}
                  sourceMode={sourceMode}
                  headingNumbering={appearance.headingNumbering}
                  danglingLinks={danglingRaws}
                  linkViews={linkViewMap}
                  missingAssets={missingAssetMap}
                  onCompletionOpen={() => {
                    if (testRef.current?.hook) void testMarker("completion_opened");
                  }}
                  invalidLinks={invalidLinkMap}
                  preserveRaw={preserveRaw}
                  docPath={selected}
                  pluginFence={pluginFenceDeps}
                  linkCompletionDeps={LINK_COMPLETION_DEPS}
                  narrowMax={NARROW_MAX}
                  resolveAsset={resolveAssetForEditor}
                  saveAsset={saveAsset}
                  onPasteError={(message) => setToast(message, "error")}
                  caretBlinkMs={motionMs("--dur-caret")}
                  onSelectionChange={handleSelectionChange}
                  onCopyBlockLink={(id) => void copyBlockLink(id)}
                  onOpenLink={(target) => void openLinkTarget(target)}
                  onChange={handleEditorChange}
                  onBlur={handleEditorBlur}
                  onReady={(view) => {
                    editorViewRef.current = view;
                    locatePending();
                    if (!testRef.current?.hook) return;
                    void testMarker("editor_ready");
                    if (testRef.current.input) {
                      // selectDoc 的 navLock 在 onReady 之后才归 idle，延后一拍再输入。
                      setTimeout(() => {
                        if (view.dom.isConnected) {
                          view.dispatch({ changes: { from: 0, insert: "x" } });
                        }
                      }, 50);
                    }
                    if (testRef.current.scroll_to) {
                      // S4 E1：渲染稳定后把目标滚入视口（页边脚注入镜）
                      const selector = testRef.current.scroll_to;
                      setTimeout(() => {
                        document
                          .querySelector(selector)
                          ?.scrollIntoView({ block: "center" });
                      }, 800);
                    }
                    if (testRef.current.table_ops) {
                      // S5 E1：表格组件操作序列（合并/拆分往返）——渲染稳定后逐条执行，
                      // 每条以单事务重写表块（与命令同路径），逐条上报产物文本供磁盘对账。
                      const rawOps = testRef.current.table_ops;
                      setTimeout(() => {
                        void (async () => {
                          const v = editorViewRef.current;
                          if (!v) return;
                          let spec: Array<{
                            /** 目标表格在文档中的序号（缺省 0）。此前硬编码 blocks[0]——
                             *  vault 有 2 个表时 E1 只操作第 0 个。 */
                            table?: number;
                            sel?: number[];
                            cell?: number[];
                            action: TableAction;
                          }> = [];
                          try {
                            spec = JSON.parse(rawOps) as typeof spec;
                          } catch {
                            void testMarker("table_ops_done", { ok: false, error: "bad json" });
                            return;
                          }
                          const results: boolean[] = [];
                          for (let i = 0; i < spec.length; i++) {
                            const op = spec[i];
                            const blocks = v.state.field(dialectField).tableBlocks;
                            const tableIndex = op.table ?? 0;
                            const blockFrom = blocks[tableIndex]?.from ?? 0;
                            const sel = op.sel
                              ? {
                                  r0: op.sel[0],
                                  c0: op.sel[1],
                                  r1: op.sel[2],
                                  c1: op.sel[3],
                                }
                              : null;
                            const active = op.cell
                              ? { r: op.cell[0], c: op.cell[1] }
                              : sel
                                ? { r: sel.r0, c: sel.c0 }
                                : null;
                            v.dispatch({
                              effects: tableUiEffect({ blockFrom, sel, active }),
                            });
                            const ok = runTableAction(v, op.action);
                            results.push(ok);
                            const b = v.state.field(dialectField).tableBlocks[tableIndex];
                            void testMarker("table_op", {
                              i,
                              ok,
                              table: tableIndex,
                              action: op.action.type,
                              block_text: b
                                ? v.state.doc.sliceString(b.from, b.to)
                                : null,
                            });
                          }
                          await docSession.ref.current?.coordinator?.requestSave();
                          void testMarker("table_ops_done", { ok: results.every(Boolean), results });
                        })();
                      }, 1200);
                    }
                  }}
                  onPerf={
                    testRef.current?.perf
                      ? (ms) => void testMarker("perf", { ms })
                      : undefined
                  }
                  onPerfFrame={
                    testRef.current?.perf
                      ? (ms) =>
                          void testMarker("perf_frame", {
                            ms,
                            proxy: "keydown_double_rAF",
                          })
                      : undefined
                  }
                  onPerfPaint={
                    testRef.current?.perf
                      ? (ms) =>
                          void testMarker("perf_paint", {
                            ms,
                            source: "event_timing",
                          })
                      : undefined
                  }
                  onLongformRendered={
                    testRef.current?.hook
                      ? (counts) => void testMarker("longform_rendered", counts)
                      : undefined
                  }
                  onLongformViewsRendered={
                    testRef.current?.hook
                      ? (counts) => void testMarker("longform_views_rendered", counts)
                      : undefined
                  }
                  onSyntaxRendered={
                    testRef.current?.hook
                      ? (counts) => void testMarker("syntax_rendered", counts)
                      : undefined
                  }
                />
                )}
              </div>
            )}
          </div>
          </ScopedErrorBoundary>
        </main>

        {panelOpen && !narrow && (
          <Resizer
            orientation="vertical"
            className={styles.panelResizer}
            // 分隔条在右栏**左侧**：向右拖 = 面板变窄（v0.9.0 S9）
            invert
            value={panelWidth}
            min={PANEL_MIN}
              max={Math.min(
                PANEL_MAX,
                Math.max(
                  PANEL_MIN,
                  viewportWidth -
                    (sidebarCollapsed ? 0 : sidebarWidth) -
                    CONTENT_MIN,
                ),
              )}
            label="调整右侧面板宽度"
            onChange={setPanelWidth}
          />
        )}
        {(panelMounted || panelOpen) && !narrow && (
          <ScopedErrorBoundary label="右侧面板">
          <BacklinksPanel
            doc={selected}
            tab={panelTab}
            items={panel.backlinkItems}
            state={panel.backlinkState}
            currentBlockId={panel.currentBlockId}
            titles={docTitles}
            outlineItems={panel.outlineItems}
            outlineState={panel.outlineState}
            offsetStore={outlineOffsetStore}
            propertiesBody={
              <PropertiesPanel
                doc={properties.doc}
                snapshot={properties.snapshot}
                types={properties.types}
                typesMalformed={properties.typesMalformed}
                state={properties.state}
                loadError={properties.loadError}
                busy={properties.busy}
                docPaths={docPaths}
                onCommit={(key, value) => properties.commit(key, value)}
                onChooseType={(type) => properties.chooseType(type)}
              />
            }
            width={panelWidth}
            closing={panelClosing}
            onTab={(tab) => {
              panelTabRef.current = tab;
              setPanelTab(tab);
            }}
            onGoTo={(item) => void openBacklink(item)}
            onGoToOutline={goToOutline}
          />
          </ScopedErrorBoundary>
        )}
      </div>
      ) : (
        <Launcher
          recentVaults={recentVaults}
          version={version === "—" ? "" : version}
          onOpenVault={() => void openVault()}
          onOpenRecent={(path) => void openVaultPath(path)}
          onRemoveRecent={removeRecentVault}
          onOpenSettings={() => void openSettings()}
        />
      )}

      {vault && !focusMode && (
        <StatusBar
          version={version}
          vaultName={vault?.name ?? null}
          index={indexInfo}
          parseErrors={parseErrors}
          errorsOpen={parseErrorsOpen}
          onErrorsOpenChange={setParseErrorsOpen}
          saveState={saveStateText}
          onOpenSettings={() => void openSettings()}
          pluginSlots={pluginStatusSlots}
          onActivateSlot={activatePluginSlot}
        />
      )}

      <SettingsPanel
        open={settingsOpen}
        prefs={appearance}
        version={version === "—" ? "" : version}
        build={buildInfo.build}
        platform={buildInfo.platform}
        error={appearanceError}
        onChange={updateAppearance}
        autoOpenLastVault={autoOpenLastVault}
        onAutoOpenLastVaultChange={changeAutoOpenLastVault}
        sidebarWidth={sidebarWidth}
        panelWidth={panelWidth}
        onResetLayout={resetLayoutWidths}
        recentVaults={recentVaults}
        onRemoveRecent={removeRecentVault}
        onClearRecent={clearRecentVaults}
        indexInfo={indexInfo}
        parseErrors={parseErrors}
        longTask={longTask}
        commands={allCommands}
        types={types}
        typesError={typesError}
        typesLoaded={typesLoaded}
        typesMalformed={typesMalformed}
        vaultName={vault?.name ?? null}
        vaultDocCount={vault?.docs.length ?? 0}
        uiPrefCount={uiPrefCount}
        onClearUiPrefs={() => void clearUiPrefsAndReload()}
        onStartIndexTask={(id) => void confirmAndStartIndexTask(id)}
        onCancelIndexTask={() => void cancelLongTask()}
        onClose={() => {
          setSettingsOpen(false);
          if (testRef.current?.hook) void testMarker("settings_closed", {});
        }}
        onMarker={(step, data) => {
          if (testRef.current?.hook) void testMarker(step, data);
        }}
        plugins={pluginList}
        pluginsLoaded={pluginListLoaded}
        pluginsError={pluginListError}
        hasVault={hasVault}
        safeMode={safeMode}
        onSetPluginEnabled={(pluginId, enabled) =>
          runPluginAdmin("app.pluginSetEnabled", { pluginId, enabled })
        }
        onGrantPlugin={(pluginId, capability) =>
          runPluginAdmin("app.pluginGrant", { pluginId, capability })
        }
        onRevokePlugin={(pluginId, capability) =>
          runPluginAdmin("app.pluginRevoke", { pluginId, capability })
        }
        onSetNextSafeMode={setNextSafeMode}
        onUnloadAllPlugins={() => void unloadAllPlugins()}
        onRefreshPlugins={refreshPluginList}
      />

      {paletteOpen && (
        <CommandPalette
          commands={commands}
          unavailable={paletteUnavailable}
          onExecute={(id) => void runCommand(id)}
          onClose={() => {
            setPaletteOpen(false);
            focusEditor();
          }}
        />
      )}

      {unifiedOpen && vault && (
        <UnifiedSearch
          docs={vault.docs}
          entries={treeEntries}
          recent={recentRef.current}
          anchor={unifiedAnchor}
          onPickDoc={(rel) => {
            setUnifiedOpen(false);
            void selectDoc(rel, true);
          }}
          onPickHit={(hit) => void openSearchHit(hit)}
          onClose={closeSearch}
          onMeasured={
            testRef.current?.hook
              ? (ms, count) => void testMarker("quickopen_measured", { ms, count })
              : undefined
          }
          onMarker={(step, data) => {
            if (testRef.current?.hook) void testMarker(step, data);
          }}
        />
      )}

      {exportOpen && (
        <ExportDialog
          open
          docPath={exportOpen.doc}
          initialFormat={exportOpen.format}
          initialDest={exportOpen.dest}
          ensureSaved={ensureSaved}
          renderMermaid={renderMermaidSvg}
          onClose={() => setExportOpen(null)}
          onDone={(path) => setToast(`已导出：${path}`)}
          // 关闭浮层后组件已卸载，失败若只走 setFail 会完全静默（spec §2.8「失败必须
          // 显式」）。经宿主弹 error toast，成功/失败两条路径对称。
          onFail={(title, guidance) => setToast(`${title}：${guidance}`, "error")}
          onMarker={
            testRef.current?.hook
              ? (step, data) => void testMarker(step, data)
              : undefined
          }
        />
      )}

      {viewFolderDialog && (
        <PathDialog
          open
          title="选择视图落点"
          hint={
            fileFolders.length > 0
              ? `视图与它的新建行都会落在这个文件夹。现有：${fileFolders.slice(0, 8).join(" / ")}`
              : "库里还没有文件夹。先在侧栏新建一个文件夹，或输入一个已存在的文件夹名。"
          }
          label="文件夹（相对库根）"
          initialValue={fileFolders[0] ?? ""}
          submitLabel="创建视图"
          error={viewFolderDialog.error}
          onSubmit={async (value) => {
            const folder = value.trim();
            if (!folder) {
              setViewFolderDialog({ error: "请输入文件夹名。" });
              return false;
            }
            if (!fileFolders.includes(folder)) {
              setViewFolderDialog({
                error: `没有这个文件夹：${folder}（现有：${fileFolders.slice(0, 6).join(" / ") || "无"}）`,
              });
              return false;
            }
            setViewFolderDialog(null);
            await createView(folder);
            return true;
          }}
          onClose={() => setViewFolderDialog(null)}
        />
      )}

      {relocateDialog && (
        <PathDialog
          open
          title={relocateDialog.mode === "rename" ? "重命名" : "移动"}
          hint={relocateDialog.path}
          label={relocateDialog.mode === "rename" ? "新文件名" : "目标文件夹"}
          initialValue={
            relocateDialog.mode === "rename"
              ? (relocateDialog.path.split("/").pop() ?? "")
              : (relocateDialog.path.includes("/")
                  ? relocateDialog.path.slice(0, relocateDialog.path.lastIndexOf("/"))
                  : "")
          }
          submitLabel={relocateDialog.mode === "rename" ? "重命名" : "移动"}
          error={relocateDialog.error}
          onSubmit={submitRelocate}
          onClose={() => setRelocateDialog(null)}
        />
      )}

      {conflictPath && (
        <ConflictDialog
          relPath={conflictPath}
          onReload={() => void reloadFromDisk("conflictChoice")}
          onOverwrite={() => void overwrite()}
          onSaveAs={() => void saveAsCopy()}
        />
      )}

      {toastText && (
        <div
          className={`${styles.toast} ${
            toastKind === "error" ? styles.toastError : ""
          } ${toastLeaving ? styles.toastLeaving : ""}`}
          // 错误用 alert + assertive：屏幕阅读器立即播报，不等礼貌队列
          role={toastKind === "error" ? "alert" : "status"}
          aria-live={toastKind === "error" ? "assertive" : "polite"}
          data-toast
          data-toast-kind={toastKind}
          data-toast-leaving={toastLeaving ? "true" : undefined}
        >
          {toastKind === "error" && <AlertIcon size={14} />}
          {toastText}
          {toastAction && (
            <button
              type="button"
              className={styles.toastAction}
              onClick={() => toastAction.onAct()}
              data-marker="toast_action"
            >
              {toastAction.label}
            </button>
          )}
        </div>
      )}
    </div>
  );
}

async function copyText(text: string): Promise<boolean> {
  try {
    if (navigator.clipboard?.writeText) {
      await navigator.clipboard.writeText(text);
      return true;
    }
  } catch {
    // 退化到 execCommand
  }
  try {
    const area = document.createElement("textarea");
    area.value = text;
    area.style.position = "fixed";
    area.style.opacity = "0";
    document.body.append(area);
    area.select();
    const ok = document.execCommand("copy");
    area.remove();
    return ok;
  } catch {
    return false;
  }
}

/** 命令面板兜底分支的结果提示。 */
function describeResult(id: string, title?: string): string {
  // v0.11.19（ADR-0038）：此前有 `app.about` 的专属文案（「Iris x.y.z」）——该条砍出面板后
  // 再到不了这里（版本信息在设置面板「关于」页），分支成了无人能触达的死代码。
  return `已执行：${title ?? id}`;
}

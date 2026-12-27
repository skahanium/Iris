import { convertFileSrc, invoke } from "@tauri-apps/api/core";
import type { BlockRecord } from "./bindings/BlockRecord";
import type { CommandDescriptor } from "./bindings/CommandDescriptor";
import type { CommandCancelResult } from "./bindings/CommandCancelResult";
import type { CommandResult } from "./bindings/CommandResult";
import type { DocContent } from "./bindings/DocContent";
import type { DocMeta } from "./bindings/DocMeta";
import type { IndexStatus } from "./bindings/IndexStatus";
import type { LinkCandidate } from "./bindings/LinkCandidate";
import type { LinkRecord } from "./bindings/LinkRecord";
import type { OutlineItem } from "./bindings/OutlineItem";
import type { PluginAdmission } from "./bindings/PluginAdmission";
import type { PluginSafeModeResult } from "./bindings/PluginSafeModeResult";
import type { PluginSafeModeState } from "./bindings/PluginSafeModeState";
import type { RenderNode } from "./bindings/RenderNode";
import type { AssetRef } from "./bindings/AssetRef";
import type { FileList } from "./bindings/FileList";
import type { PropertiesSnapshot } from "./bindings/PropertiesSnapshot";
import type { RenameResult } from "./bindings/RenameResult";
import type { RewriteResult } from "./bindings/RewriteResult";
import type { SearchHit } from "./bindings/SearchHit";
import type { TypesSnapshot } from "./bindings/TypesSnapshot";
import type { ViewListItem } from "./bindings/ViewListItem";
import type { ViewQueryResult } from "./bindings/ViewQueryResult";
import type { ViewNoteModel } from "./bindings/ViewNoteModel";
import type { ViewStateStore } from "./bindings/ViewStateStore";
import type { ViewSort } from "./bindings/ViewSort";

// 唯一 invoke 入口：任何功能不得绕过此处直接 invoke（边界脚本强制）。
// 只读查询直连；写操作一律走 command_execute（architecture S2）。

export interface CommandContext {
  hasDoc: boolean;
  isDirty: boolean;
}

/** 可用命令（按 `when` 过滤，宿主视角）。 */
export async function listCommands(
  context?: CommandContext | null,
): Promise<CommandDescriptor[]> {
  return invoke<CommandDescriptor[]>("command_list", { context: context ?? null });
}

/** 执行命令，返回结果载荷；失败抛出 { code, message }。 */
export async function executeCommand(
  id: string,
  params: unknown = null,
  context?: CommandContext | null,
  runId?: string,
): Promise<unknown> {
  const result = await invoke<CommandResult>("command_execute", {
    request: { id, params, context: context ?? null, ...(runId ? { runId } : {}) },
  });
  return result.value;
}

/** 可取消长任务使用调用方生成的随机标识；只有持有该标识的发起方能请求取消。 */
export function newRunId(): string {
  if (typeof crypto !== "undefined" && typeof crypto.randomUUID === "function") {
    return crypto.randomUUID();
  }
  return `run-${Date.now()}-${Math.random().toString(16).slice(2)}`;
}

/** 请求取消一个长任务；受理不等于已经停住，原调用会以 CANCELLED 或更早的成功为准。 */
export async function cancelCommand(runId: string): Promise<CommandCancelResult> {
  return invoke<CommandCancelResult>("command_cancel", { runId });
}

/** 只读：读取当前 vault 中的文档（S1）。 */
export async function readDoc(relPath: string): Promise<DocContent> {
  return invoke<DocContent>("doc_read", { relPath });
}

/** 只读：按 `(doc, address)` 查询块（S0）；只查索引。 */
export async function blockGet(doc: string, address: string): Promise<BlockRecord> {
  return invoke<BlockRecord>("block_get", { doc, address });
}

/** 只读：按 effective block ID 查询块（S0）；只查索引。 */
export async function blockGetById(id: string): Promise<BlockRecord> {
  return invoke<BlockRecord>("block_get_by_id", { id });
}

/** 只读：光标 UTF-16 偏移所在块（S2）。 */
export async function blockAt(doc: string, offset: number): Promise<BlockRecord> {
  return invoke<BlockRecord>("block_at", { doc, offset });
}

/** 只读：文档大纲（S4 §4.1）。 */
export async function outline(doc: string): Promise<OutlineItem[]> {
  return invoke<OutlineItem[]>("outline", { doc });
}

/** 只读：缺失附件（S4 §4.4）；不依赖索引。 */
export async function missingAssets(doc: string): Promise<AssetRef[]> {
  return invoke<AssetRef[]>("missing_assets", { doc });
}

/** 只读：非法/逃逸 Markdown 链接（S6 E8）。 */
export async function invalidLinks(doc: string): Promise<AssetRef[]> {
  return invoke<AssetRef[]>("invalid_links", { doc });
}

/** 只读：文件清单（S5 §4.1）。folder 缺省列全库；附件只列不算索引。 */
export async function fileList(folder?: string | null): Promise<FileList> {
  return invoke<FileList>("file_list", { folder: folder ?? null });
}

/** 只读：`[[` 补全候选（S2）。 */
export async function linkCandidates(
  doc: string,
  query: string,
  limit = 20,
): Promise<LinkCandidate[]> {
  return invoke<LinkCandidate[]>("link_candidates", { doc, query, limit });
}

/** 只读：来源文档的链接（S1）。 */
export async function linksForSource(doc: string): Promise<LinkRecord[]> {
  return invoke<LinkRecord[]>("links_for_source", { doc });
}

/** 只读：目标文档/块的反链（S1）；含悬空记录。 */
export async function backlinksFor(
  doc: string,
  blockId?: string | null,
): Promise<LinkRecord[]> {
  return invoke<LinkRecord[]>("backlinks_for", { doc, blockId: blockId ?? null });
}

/** 只读：文档属性快照（M1b S1）。 */
export async function propertiesGet(doc: string): Promise<PropertiesSnapshot> {
  return invoke<PropertiesSnapshot>("properties_get", { doc });
}

/** 只读：类型注册表快照（M1b S1）；malformed 抛 `INVALID_REGISTRY`。 */
export async function typesGet(): Promise<TypesSnapshot> {
  return invoke<TypesSnapshot>("types_get");
}

/** 只读：全文检索（M1b S4）；与公共命令 search.fullText 共享内核实现。 */
export async function searchFullText(query: string, limit = 50): Promise<SearchHit[]> {
  return invoke<SearchHit[]>("search_full_text", { query, limit });
}

/**
 * `property.set` 写回 + 活动缓冲重挂（spec §3.1 自写协议，M1b S2）。
 *
 * 写前 `ensureSaved` 冲刷脏缓冲；`expectedHash` 取写前读到的全文 hash；
 * 写后 `readDoc` → `attachDoc` 重挂缓冲与保存协调器 hash，禁止旧缓冲在下次
 * 自动保存时回滚属性（CM6 撤销栈随重挂重置，面板用单步撤销提示补偿）。
 * `attachDoc` 传空回调可只写不挂（非活动文档无缓冲）。
 */
export async function setPropertyAndSync(args: {
  doc: string;
  key: string;
  value: string | number | boolean | string[] | null;
  ensureSaved: () => Promise<boolean>;
  readDoc: (path: string) => Promise<DocContent>;
  attachDoc: (path: string, text: string, hash: string) => void;
}): Promise<{ hash: string; key: string; value: unknown } | null> {
  const { doc, key, value, ensureSaved, readDoc, attachDoc } = args;
  if (!(await ensureSaved())) return null;
  const current = await readDoc(doc);
  const result = await executeCommand("property.set", {
    doc,
    key,
    value,
    expectedHash: current.hash,
  }, { hasDoc: true, isDirty: false }) as { hash: string; key: string; value: unknown };
  const content = await readDoc(doc);
  attachDoc(doc, content.text, content.hash);
  return result;
}

/** 只读：索引状态（S3）。 */
export async function indexStatus(): Promise<IndexStatus> {
  return invoke<IndexStatus>("index_status");
}

/**
 * M6-8G：插件准入快照（只读 IPC）——启用 / 准入 / 授权 + 已准入插件的渲染器与插槽声明。
 * 未开库时宿主返回空快照；外壳不自建准入结论（debt C9 尾句）。
 */
export async function pluginAdmission(): Promise<PluginAdmission> {
  return invoke<PluginAdmission>("plugin_admission");
}

/**
 * M6-8G：围栏渲染器调用（只读 IPC，不是命令）。成功返回已通过宿主校验的声明式树；
 * 失败抛出 `{code,message,details}`（`RENDER_*` / `PLUGIN_ACCESS_DENIED`）。
 */
export async function pluginRender(args: {
  pluginId: string;
  rendererId: string;
  doc: string;
  info: string;
  source: string;
}): Promise<RenderNode> {
  return invoke<RenderNode>("plugin_render", args);
}

/**
 * M6-8G：插槽激活（只读 IPC，不是命令）。现场准入后调插件 `invoke("slot.activate",
 * {contributionId})`，成功返回 null；失败抛出 `{code,message,details}`（`SLOT_*` /
 * `PLUGIN_ACCESS_DENIED`）。点击不写 vault。
 */
export async function pluginSlotActivate(args: {
  pluginId: string;
  contributionId: string;
}): Promise<null> {
  return invoke<null>("plugin_slot_activate", args);
}

/**
 * M6-8H：安全模式状态（只读 IPC）。`active` 是本次会话是否处于安全模式，`nextLaunch` 是
 * 「下次以安全模式启动」标记是否已挂起；app data 不可用时宿主回 `nextLaunch: false`。
 */
export async function pluginSafeModeState(): Promise<PluginSafeModeState> {
  return invoke<PluginSafeModeState>("plugin_safe_mode");
}

/**
 * M6-8H：安全模式的两个入口（控制面 IPC，不是命令——契约 §5 的管理面仍只有四条内部命令）。
 * `nextLaunch` 挂起 / 取消下次启动标记；`unloadAll` = 「立即卸载全部」：停用全部实例 +
 * 本次会话进入安全模式 + 清空该 vault 的插件密钥（不改写启用状态、不动授权）。
 * 密钥清理失败时 `purgeError` 非空，前两步不回滚。
 */
export async function pluginSafeModeApply(args: {
  action: "nextLaunch" | "unloadAll";
  enabled?: boolean;
}): Promise<PluginSafeModeResult> {
  return invoke<PluginSafeModeResult>("plugin_safe_mode_apply", args);
}

/** 只读：文档清单（查询 = 真相；树刷新与 ⌘P 数据源）。 */
export async function docList(): Promise<DocMeta[]> {
  return invoke<DocMeta[]>("doc_list");
}

/** 只读：解析错误清单。 */
export async function indexErrors(): Promise<{ path: string; message: string }[]> {
  return invoke<{ path: string; message: string }[]>("index_errors");
}

/** 文档保存执行器（S4 when=HasDoc 复核）：固定携带 hasDoc 上下文，杜绝调用点漏传。 */
export function docSaveExecutor(
  relPath: string,
): (content: string, expectedHash: string) => Promise<{ hash: string }> {
  return async (content, expectedHash) => {
    const result = (await executeCommand(
      "doc.save",
      { path: relPath, content, expectedHash },
      { hasDoc: true, isDirty: true },
    )) as { hash: string };
    return { hash: result.hash };
  };
}

/**
 * v0.15.0（阶段 3）：剪贴板图片落盘（内部命令 doc.saveAsset）。经内核写入闸门原子写到
 * 目标文档同级 assets/，返回 { path }（vault 相对路径）供外壳插入标准图片链接。
 */
export async function saveAsset(args: {
  doc: string;
  ext: string;
  data: string;
}): Promise<{ path: string }> {
  return (await executeCommand("doc.saveAsset", args, {
    hasDoc: true,
    isDirty: false,
  })) as { path: string };
}

/** S5：重命名文档并重写全库链接（公共命令）。 */
export async function renameDoc(path: string, newName: string): Promise<RenameResult> {
  return (await executeCommand(
    "doc.rename",
    { path, newName },
    { hasDoc: true, isDirty: false },
  )) as RenameResult;
}

/** S5：移动文档并重写全库链接（公共命令）。 */
export async function moveDoc(path: string, newFolder: string): Promise<RenameResult> {
  return (await executeCommand(
    "doc.move",
    { path, newFolder },
    { hasDoc: true, isDirty: false },
  )) as RenameResult;
}

/** S5：部分失败后的幂等改链重试（内部命令）。 */
export async function rewriteLinks(
  oldPath: string,
  newPath: string,
): Promise<RewriteResult> {
  return (await executeCommand(
    "links.rewrite",
    { oldPath, newPath },
    { hasDoc: true, isDirty: false },
  )) as RewriteResult;
}

/** 只读：视图清单（M2 S2）：`type: view` 笔记。 */
export async function viewsList(): Promise<ViewListItem[]> {
  return invoke<ViewListItem[]>("views_list");
}

/** 只读：视图查询（M2 S2）；查询语法错误经 `errors` 返回，不抛错。 */
export async function viewQuery(viewPath: string): Promise<ViewQueryResult> {
  return invoke<ViewQueryResult>("view_query", { viewPath });
}

/** 只读：视图笔记模型（M5.5 B6b，ADR-0043 决定 7）；结构化错误经 `errors` 返回，不抛错。 */
export async function viewNoteModel(viewPath: string): Promise<ViewNoteModel> {
  return invoke<ViewNoteModel>("view_note_model", { viewPath });
}

/** 只读：视图本地状态（M2 S3）；坏文件/缺失回默认。 */
export async function viewStateGet(): Promise<ViewStateStore> {
  return invoke<ViewStateStore>("view_state_get");
}

/** 写视图本地状态（M2 S3）：只写 `.iris/view_state.json`，不写 vault。 */
export async function setViewState(
  viewPath: string,
  patch: {
    columns?: Record<string, number>;
    sort?: ViewSort | null;
    clearSort?: boolean;
    collapse?: { query: boolean };
  },
): Promise<ViewStateStore> {
  return (await executeCommand("view.state", {
    viewPath,
    columns: patch.columns ?? null,
    sort: patch.sort ?? null,
    clearSort: patch.clearSort ?? false,
    collapse: patch.collapse ?? null,
  })) as ViewStateStore;
}

// ==================== M3 S3 导出资源通道（spec §2.8） ====================

/** mermaid 预渲染资源（key = 块地址，如 `#3/¶2`；svg = `<svg>` 文本）。 */
export type ExportAsset = { key: string; svg: string };

/** 只读：导出待预渲染资源清单（mermaid 围栏：key + 源码）。 */
/** 只读 IPC：vault 相对附件路径 → 绝对路径（前端经 convertFileSrc 转 asset URL）。 */
export async function assetUrl(rel: string): Promise<string | null> {
  return invoke<string | null>("asset_url", { rel });
}

/**
 * 文件系统绝对路径 → Tauri asset URL（v0.12.18 B7a / debt G19）。
 *
 * 平台 API（`@tauri-apps/api/core` 的 `convertFileSrc`）只允许在登记的入口导入；编辑器层
 * 此前在 `longformViews.ts` 直连，本函数把调用点收进 IPC 边界模块，editor 不再直连平台 API。
 * 已是 URL（视觉回归 mock 返回 dev server / data URL）时直通。
 */
export function toAssetSrc(abs: string): string {
  return /^(?:https?:|data:|asset:)/.test(abs) ? abs : convertFileSrc(abs);
}

export async function exportAssetsGet(
  doc: string,
): Promise<Array<{ key: string; source: string }>> {
  return invoke<Array<{ key: string; source: string }>>("export_assets_get", {
    doc,
  });
}

/**
 * 导出（M3 S2 命令）：assets 为外壳渲染的 mermaid SVG 资源。
 *
 * `numbering`（v0.8.0，spec v0.45 §2.8）：是否在产物中写章节编号；缺省 `false`
 * （与偏好默认一致）。只作用于章编号线，图/表题注编号不受影响。
 */
export async function exportDoc(
  id: "export.docx" | "export.pdf" | "export.typst",
  doc: string,
  dest: string,
  assets: ExportAsset[] = [],
  numbering = false,
  runId?: string,
): Promise<{ path: string; format: string }> {
  return (await executeCommand(id, { doc, dest, assets, numbering }, null, runId)) as {
    path: string;
    format: string;
  };
}

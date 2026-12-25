// 围栏渲染器注册表（spec §2.7.2「围栏渲染器注册表」，v0.12.14 / B6a）。
//
// 「按 info string 分派的渲染器即注册表的一类消费方；未知 info string 一律退化为代码块；
// `iris`（§2.6）与 `mermaid` 是首批注册项。」
//
// 本模块**故意保持纯函数、零依赖**：识别口径（longform.ts）与渲染（irisBlockDecor.ts /
// longformDecor.ts）都从这里取，避免 editorModel ↔ longform 的循环 import。
//
// 匹配口径逐项登记，不做全局统一——两条注册项的契约不同：
// - `mermaid`：**前缀**（大小写不敏感）。与导出侧 `export::mermaid_body`
//   （`info.trim_start().to_lowercase().starts_with("mermaid")`）同口径，避免「编辑器按
//   代码块显示、导出却预渲染成 SVG」的分叉。
// - `iris`：**全等**（大小写敏感）。spec §2.6 写死「info string（trim 后）为 `iris`」，
//   内核 `syntax::iris::scan` 亦为 `info.trim() == "iris"`。
//
// A73 已修（v0.13.0 M6-3）：IR（Rust `syntax/build.rs` 与 TS `ir.ts`）也改成 mermaid 前缀
// 匹配，与本注册表、导出侧 `export::mermaid_body` 同口径；`iris` 仍全等。
//
// M6-6：注册项声明所有者与所需能力；插件贡献只能在宿主按准入快照校验后进入注册表。
// 能力词汇由 Rust 单向生成（`Capability`），此模块不另写一份名单。校验不是沙箱：
// 宿主内核仍是授权的唯一来源，M6-8 的运行时负责隔离不可信插件代码。
//
// 三条准入口径：
// - **来源不靠声明自证**：内建项由本模块提供，贡献一律按插件处理；贡献里写
//   `owner: { kind: "host" }` 直接判为无效声明，不能冒充宿主项跳过启用与能力校验。
// - **命名空间**（architecture §7.1 S10）：插件渲染器 ID 必须以 `<pluginId>.` 开头。
// - **声明不得为空**：渲染器必然要装饰编辑区，「不需要任何能力」的声明视为无效，
//   不能靠空需求绕开能力校验。
// - **重建**：准入快照变化（启用名单、授权、vault 切换）后必须重新调用
//   `loadFenceRendererRegistry`；`FENCE_RENDERERS` 只是内建项的冻结结果。

import type { Capability } from "../ipc/bindings/Capability";
import type { PluginAdmission } from "../ipc/bindings/PluginAdmission";
import type { PluginDenyReason } from "../ipc/bindings/PluginDenyReason";

export type FenceRendererId = string;

export type FenceRendererOwner =
  | { kind: "host" }
  | { kind: "plugin"; pluginId: string };

export interface FenceRendererDef {
  id: FenceRendererId;
  /** info string 键（小写）。 */
  info: string;
  /** exact = trim 后全等；prefix = trim 后前缀匹配（均按 matchCaseSensitive 决定大小写）。 */
  match: "exact" | "prefix";
  caseSensitive: boolean;
  owner: FenceRendererOwner;
  /** 需求，不是授权；插件项的实际授权由宿主另行给出。 */
  requires: readonly Capability[];
}

/**
 * 宿主内核生成的准入快照：**与内核同源**（ts-rs 绑定 `PluginAdmission`，
 * 由只读 IPC `plugin_admission` 提供）。前端不读 iris.yaml，也不能凭它扩大权限。
 */
export type FencePluginAdmission = PluginAdmission;

export type FenceRendererRefusalReason =
  | Extract<
      PluginDenyReason,
      "plugin_disabled" | "not_admitted" | "capability_not_granted"
    >
  | "renderer_conflict"
  | "id_not_namespaced"
  | "invalid_declaration";

export interface FenceRendererRefusal {
  readonly rendererId: string | null;
  readonly pluginId: string | null;
  readonly reason: FenceRendererRefusalReason;
  readonly missingCapabilities: readonly Capability[];
}

export interface FenceRendererRegistry {
  readonly renderers: readonly FenceRendererDef[];
  /** 被拒项不进入 renderers；未知或失效围栏照旧退化为代码块。 */
  readonly refusals: readonly FenceRendererRefusal[];
}

const BUILTIN_FENCE_RENDERERS: readonly FenceRendererDef[] = [
  {
    id: "mermaid",
    info: "mermaid",
    match: "prefix",
    caseSensitive: false,
    owner: { kind: "host" },
    requires: ["editor:decorate"],
  },
  {
    id: "iris",
    info: "iris",
    match: "exact",
    caseSensitive: true,
    owner: { kind: "host" },
    requires: ["editor:decorate"],
  },
];

/** 空准入快照（未开库 / 读取失败 / 单测缺省）。 */
export const EMPTY_PLUGIN_ADMISSION: FencePluginAdmission = {
  enabledPluginIds: [],
  admittedPluginIds: [],
  grants: [],
  renderers: [],
  slots: [],
};

/** 准入输入：可信与否由调用来源决定，不看声明自己怎么说。 */
interface AdmitInput {
  readonly def: FenceRendererDef;
  readonly trusted: boolean;
}

function refusal(
  definition: FenceRendererDef,
  reason: FenceRendererRefusalReason,
  missingCapabilities: readonly Capability[] = [],
): FenceRendererRefusal {
  return Object.freeze({
    rendererId: definition.id.trim() || null,
    pluginId:
      definition.owner.kind === "plugin"
        ? definition.owner.pluginId.trim() || null
        : null,
    reason,
    missingCapabilities: Object.freeze([...missingCapabilities]),
  });
}

function normalizedInfo(definition: FenceRendererDef, foldCase: boolean): string {
  const info = definition.info.trim();
  return foldCase ? info.toLowerCase() : info;
}

/** 两条声明的实际匹配集合是否相交；相交就不能靠数组顺序决定谁生效。 */
function rendersOverlap(a: FenceRendererDef, b: FenceRendererDef): boolean {
  // 只要有一方忽略大小写，交集就可能出现在任一方的大小写变体上，因此两边都折叠。
  const foldCase = !a.caseSensitive || !b.caseSensitive;
  const ai = normalizedInfo(a, foldCase);
  const bi = normalizedInfo(b, foldCase);
  if (ai === bi) return true;
  if (a.match === "prefix" && bi.startsWith(ai)) return true;
  if (b.match === "prefix" && ai.startsWith(bi)) return true;
  return false;
}

function admitDeclarations(
  inputs: readonly AdmitInput[],
  admission: FencePluginAdmission,
): FenceRendererRegistry {
  const accepted: FenceRendererDef[] = [];
  const refusals: FenceRendererRefusal[] = [];
  // 快照由宿主构造；这里仍按规范形式比对，避免空白差异造成「看起来已授权却拒绝」。
  const enabled = new Set(admission.enabledPluginIds.map((id) => id.trim()));
  // 准入结论来自内核（manifest 有效且未与其他已准入插件冲突）：外壳只消费，不自行判定。
  const admittedIds = new Set(admission.admittedPluginIds.map((id) => id.trim()));
  const grants = new Map(
    admission.grants.map((grant) => [
      grant.pluginId.trim(),
      new Set(grant.capabilities),
    ]),
  );

  // 内建项先准入，因此插件不能抢先占据内建项或改变其优先级。
  const ordered = [
    ...inputs.filter((input) => input.trusted),
    ...inputs.filter((input) => !input.trusted),
  ];

  for (const { def: definition, trusted } of ordered) {
    // 身份只取一次规范形式：启用名单、授权与命名空间前缀必须比对同一个字符串。
    const pluginId =
      definition.owner.kind === "plugin" ? definition.owner.pluginId.trim() : "";
    if (
      !definition.id.trim() ||
      !definition.info.trim() ||
      definition.requires.length === 0 ||
      (definition.match !== "exact" && definition.match !== "prefix") ||
      (definition.owner.kind === "plugin" && !pluginId) ||
      (trusted && definition.owner.kind !== "host") ||
      (!trusted && definition.owner.kind !== "plugin")
    ) {
      refusals.push(refusal(definition, "invalid_declaration"));
      continue;
    }

    const normalized: FenceRendererDef = {
      ...definition,
      id: definition.id.trim(),
      info: definition.caseSensitive
        ? definition.info.trim()
        : definition.info.trim().toLowerCase(),
      owner:
        definition.owner.kind === "plugin"
          ? { kind: "plugin", pluginId }
          : definition.owner,
    };

    if (!trusted) {
      // 命名空间：插件贡献的 ID 必须落在自己的 pluginId 之下（S10）。
      if (!normalized.id.startsWith(`${pluginId}.`)) {
        refusals.push(refusal(definition, "id_not_namespaced"));
        continue;
      }
      if (!enabled.has(pluginId)) {
        refusals.push(refusal(definition, "plugin_disabled"));
        continue;
      }
      if (!admittedIds.has(pluginId)) {
        // 已启用但 manifest 无效 / 与其他插件冲突：与命令侧共用 `not_admitted` 词。
        refusals.push(refusal(definition, "not_admitted"));
        continue;
      }
      const granted = grants.get(pluginId) ?? new Set<Capability>();
      const missing = definition.requires.filter((capability) => !granted.has(capability));
      if (missing.length > 0) {
        refusals.push(refusal(definition, "capability_not_granted", missing));
        continue;
      }
    }

    if (
      accepted.some(
        (existing) => existing.id === normalized.id || rendersOverlap(existing, normalized),
      )
    ) {
      refusals.push(refusal(definition, "renderer_conflict"));
      continue;
    }

    const admitted = Object.freeze({
      ...normalized,
      owner: Object.freeze({ ...normalized.owner }),
      requires: Object.freeze([...normalized.requires]),
    });
    accepted.push(admitted);
  }

  return Object.freeze({
    renderers: Object.freeze(accepted),
    refusals: Object.freeze(refusals),
  });
}

/**
 * 宿主加载入口：内建项与插件贡献走同一次准入。
 * 插件运行时只在 M6-8 提供 contributions 与内核快照；M6-6 的现状就是零插件贡献。
 */
export function loadFenceRendererRegistry(
  contributions: readonly FenceRendererDef[],
  admission: FencePluginAdmission = EMPTY_PLUGIN_ADMISSION,
): FenceRendererRegistry {
  return admitDeclarations(
    [
      ...BUILTIN_FENCE_RENDERERS.map((def) => ({ def, trusted: true })),
      ...contributions.map((def) => ({ def, trusted: false })),
    ],
    admission,
  );
}

const builtinRegistry = admitDeclarations(
  BUILTIN_FENCE_RENDERERS.map((def) => ({ def, trusted: true })),
  EMPTY_PLUGIN_ADMISSION,
);
if (builtinRegistry.refusals.length > 0) {
  // 内建项是随程序发布的声明；缺项或冲突属于开发缺陷，不能悄悄变成代码块。
  throw new Error(
    `内建围栏渲染器声明无效：${builtinRegistry.refusals
      .map((item) => `${item.rendererId ?? "?"}:${item.reason}`)
      .join(", ")}`,
  );
}

export const FENCE_RENDERERS: readonly FenceRendererDef[] = builtinRegistry.renderers;

/** 准入快照里的一条渲染器声明（不新 import 绑定，避免再登记一条跨层类型依赖）。 */
type AdmissionRendererDecl = PluginAdmission["renderers"][number];

/**
 * M6-8G：把 `plugin_admission.renderers`（已准入插件的声明）转成 `loadFenceRendererRegistry`
 * 的贡献输入。`match` 不是 `exact` / `prefix` 的声明在这里就丢弃——准入由加载器按
 * 「无效声明」拒绝，不能先猜一个匹配方向。
 *
 * 只做形状转换，不做授权判定：启用 / 准入 / 能力全部交给加载器的同一条准入路径。
 */
export function fenceContributionsFromAdmission(
  admission: FencePluginAdmission,
): FenceRendererDef[] {
  const out: FenceRendererDef[] = [];
  for (const decl of (admission.renderers ?? []) as AdmissionRendererDecl[]) {
    if (decl.match !== "exact" && decl.match !== "prefix") continue;
    out.push({
      id: decl.id,
      info: decl.info,
      match: decl.match,
      caseSensitive: decl.caseSensitive,
      owner: { kind: "plugin", pluginId: decl.pluginId },
      requires: decl.requires,
    });
  }
  return out;
}

/**
 * M6-8G：从内核准入快照直接装配围栏注册表（内建项 + 已准入插件贡献，同一条准入路径）。
 * 返回值每次调用都是新对象；`DocEditor` 以 `.renderers` 的引用身份触发模型重建。
 */
export function loadFenceRendererRegistryFromAdmission(
  admission: FencePluginAdmission,
): FenceRendererRegistry {
  return loadFenceRendererRegistry(fenceContributionsFromAdmission(admission), admission);
}

/** 按 info string 取渲染器；未知 info string 返回 null（退化代码块）。 */
export function fenceRendererFor(
  info: string,
  renderers: readonly FenceRendererDef[] = FENCE_RENDERERS,
): FenceRendererDef | null {
  const trimmed = info.trim();
  for (const def of renderers) {
    const key = def.caseSensitive ? trimmed : trimmed.toLowerCase();
    const hit = def.match === "exact" ? key === def.info : key.startsWith(def.info);
    if (hit) return def;
  }
  return null;
}

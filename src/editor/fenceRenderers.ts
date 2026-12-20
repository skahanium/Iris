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

import type { Capability } from "../ipc/bindings/Capability";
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

/** 宿主内核生成的准入快照。前端不读 iris.yaml，也不能凭它扩大权限。 */
export interface FencePluginAdmission {
  readonly enabledPluginIds: readonly string[];
  readonly grants: readonly {
    readonly pluginId: string;
    readonly capabilities: readonly Capability[];
  }[];
}

export type FenceRendererRefusalReason =
  | Extract<PluginDenyReason, "plugin_disabled" | "capability_not_granted">
  | "renderer_conflict"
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

const EMPTY_ADMISSION: FencePluginAdmission = { enabledPluginIds: [], grants: [] };

function refusal(
  definition: FenceRendererDef,
  reason: FenceRendererRefusalReason,
  missingCapabilities: readonly Capability[] = [],
): FenceRendererRefusal {
  return Object.freeze({
    rendererId: definition.id || null,
    pluginId:
      definition.owner.kind === "plugin" ? definition.owner.pluginId || null : null,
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
  declarations: readonly FenceRendererDef[],
  admission: FencePluginAdmission,
): FenceRendererRegistry {
  const accepted: FenceRendererDef[] = [];
  const refusals: FenceRendererRefusal[] = [];
  const enabled = new Set(admission.enabledPluginIds);
  const grants = new Map(
    admission.grants.map((grant) => [grant.pluginId, new Set(grant.capabilities)]),
  );

  // 宿主项先准入，因此插件不能抢先占据内建项或改变其优先级。
  const ordered = [
    ...declarations.filter((definition) => definition.owner.kind === "host"),
    ...declarations.filter((definition) => definition.owner.kind === "plugin"),
  ];

  for (const definition of ordered) {
    if (
      !definition.id.trim() ||
      !definition.info.trim() ||
      (definition.match !== "exact" && definition.match !== "prefix") ||
      (definition.owner.kind === "plugin" && !definition.owner.pluginId.trim())
    ) {
      refusals.push(refusal(definition, "invalid_declaration"));
      continue;
    }

    const normalized: FenceRendererDef = {
      ...definition,
      info: definition.caseSensitive
        ? definition.info.trim()
        : definition.info.trim().toLowerCase(),
    };

    if (definition.owner.kind === "plugin") {
      const pluginId = definition.owner.pluginId;
      if (!enabled.has(pluginId)) {
        refusals.push(refusal(definition, "plugin_disabled"));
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
  admission: FencePluginAdmission = EMPTY_ADMISSION,
): FenceRendererRegistry {
  return admitDeclarations([...BUILTIN_FENCE_RENDERERS, ...contributions], admission);
}

const builtinRegistry = admitDeclarations(BUILTIN_FENCE_RENDERERS, EMPTY_ADMISSION);
if (builtinRegistry.refusals.length > 0) {
  // 内建项是随程序发布的声明；缺项或冲突属于开发缺陷，不能悄悄变成代码块。
  throw new Error(
    `内建围栏渲染器声明无效：${builtinRegistry.refusals
      .map((item) => `${item.rendererId ?? "?"}:${item.reason}`)
      .join(", ")}`,
  );
}

export const FENCE_RENDERERS: readonly FenceRendererDef[] = builtinRegistry.renderers;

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

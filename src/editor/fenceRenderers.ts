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
// 已知分叉（不在本批修，记 A73）：IR（Rust `syntax/build.rs` 与 TS `ir.ts`）对 mermaid 用
// **全等**，` ```mermaid foo ` 在 IR 里是 `code_fenced`、在编辑器与导出里按 mermaid 处理。

export type FenceRendererId = "mermaid" | "iris";

export interface FenceRendererDef {
  id: FenceRendererId;
  /** info string 键（小写）。 */
  info: string;
  /** exact = trim 后全等；prefix = trim 后前缀匹配（均按 matchCaseSensitive 决定大小写）。 */
  match: "exact" | "prefix";
  caseSensitive: boolean;
}

export const FENCE_RENDERERS: readonly FenceRendererDef[] = [
  { id: "mermaid", info: "mermaid", match: "prefix", caseSensitive: false },
  { id: "iris", info: "iris", match: "exact", caseSensitive: true },
];

/** 按 info string 取渲染器；未知 info string 返回 null（退化代码块）。 */
export function fenceRendererFor(info: string): FenceRendererDef | null {
  const trimmed = info.trim();
  for (const def of FENCE_RENDERERS) {
    const key = def.caseSensitive ? trimmed : trimmed.toLowerCase();
    const hit = def.match === "exact" ? key === def.info : key.startsWith(def.info);
    if (hit) return def;
  }
  return null;
}

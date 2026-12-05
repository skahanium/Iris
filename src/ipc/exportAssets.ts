// M3 S3：导出 SVG 预渲染通道（spec §2.8 / commands.md M3 冻结）。
//
// 外壳按导出请求渲染 mermaid → SVG，经 `assets` 资源通道交给内核嵌入；
// 渲染失败显式中断（不静默降级为空图/代码块）。资源与块的对应关系用
// 块地址 key（来自 export_assets_get），不靠文本匹配。

import { exportAssetsGet, type ExportAsset } from "./commands";
import { renderMermaidSvg, type MermaidRenderResult } from "../editor/renderMermaid";

export type { ExportAsset };

export type CollectAssetsResult =
  | { ok: true; assets: ExportAsset[] }
  | { ok: false; message: string };

type MermaidRenderer = (source: string) => Promise<MermaidRenderResult>;

/** 组装一次导出的 mermaid 资源（默认用真实渲染器；测试可注入 mock）。 */
export async function collectExportAssets(
  relPath: string,
  render: MermaidRenderer = renderMermaidSvg,
  list: (doc: string) => Promise<Array<{ key: string; source: string }>> = exportAssetsGet,
): Promise<CollectAssetsResult> {
  let sources: Array<{ key: string; source: string }>;
  try {
    sources = await list(relPath);
  } catch (e) {
    // 清单读取失败同样显式中断（不静默产出缺图导出）
    const detail = e instanceof Error ? e.message : String(e);
    return { ok: false, message: `读取导出资源清单失败：${detail}` };
  }
  const assets: ExportAsset[] = [];
  for (const { key, source } of sources) {
    const r = await render(source);
    if (!r.ok) {
      return { ok: false, message: `mermaid 渲染失败（${key}）：${r.message}` };
    }
    if (!r.svg.trimStart().startsWith("<svg")) {
      return { ok: false, message: `mermaid 产出非 SVG（${key}）` };
    }
    assets.push({ key, svg: r.svg });
  }
  return { ok: true, assets };
}

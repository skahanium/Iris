// M3 S3：导出 SVG 预渲染通道（spec §2.8 / commands.md M3 冻结）。
//
// 外壳按导出请求渲染 mermaid → SVG，经 `assets` 资源通道交给内核嵌入；
// 渲染失败显式中断（不静默降级为空图/代码块）。资源与块的对应关系用
// 块地址 key（来自 export_assets_get），不靠文本匹配。

import { exportAssetsGet, type ExportAsset } from "./commands";

export type { ExportAsset };

export type CollectAssetsResult =
  | { ok: true; assets: ExportAsset[] }
  | { ok: false; message: string };

/**
 * mermaid 渲染结果与渲染器（architecture §3 外壳模块边界）：ipc 不 import editor 的
 * 值；结构上等同 `editor/renderMermaid` 的 `MermaidRenderResult`，由 App 注入实现。
 */
export type MermaidRenderResult =
  | { ok: true; svg: string }
  | { ok: false; message: string };

export type MermaidRenderer = (source: string) => Promise<MermaidRenderResult>;

/**
 * 导出用 SVG 改写：mermaid 11 的标签是零尺寸 `foreignObject`（浏览器照常渲染），
 * 而 Typst 对含 foreignObject 的 SVG 出告警并按失败处理（spec §2.8）；且该
 * foreignObject 里的标签在 Typst 里根本不绘制——导出侧改写为纯 `<text>`。
 * 编辑器显示仍用原始 SVG，只影响随 `assets` 提交的导出资源。
 *
 * S7 DoD 首验：同一改写还要处理**居中**。mermaid 把标签组放在 `translate(-w/2,-h/2)`，
 * 原实现只给 `<tspan x="0">`，文字会落到标签框左上角并溢出（S6 的彩排 PDF 已有此
 * 观感缺陷，文本层对拍照常掩盖）。foreignObject 带正尺寸时，以 `width/2`、
 * `height/2` 为锚点居中；无尺寸（旧夹具/边标签）保持原退化形态。
 */
export const EXPORT_INK = "#1b1a18"; // = tokens.css 浅色 --ink（对拍见规则 1b）

export function sanitizeMermaidSvgForExport(svg: string): string {
  return svg.replace(
    /<foreignObject[^>]*>([\s\S]*?)<\/foreignObject>/gi,
    (whole, inner: string) => {
      const paraTexts = [...inner.matchAll(/<p[^>]*>([\s\S]*?)<\/p>/gi)].map((m) =>
        decodeSvgEntities(stripSvgTags(m[1])).trim(),
      );
      const lines = paraTexts.filter((t) => t !== "");
      const texts =
        lines.length > 0 ? lines : [decodeSvgEntities(stripSvgTags(inner)).trim()];
      const width = numberAttr(whole, "width");
      const height = numberAttr(whole, "height");
      if (width > 0 && height > 0) {
        // 13px 是 mermaid 的标签字号；基线偏移取 0.35em 近似垂直居中。
        const font = 13;
        const lineHeight = font * 1.2;
        const firstBaseline = height / 2 - ((texts.length - 1) * lineHeight) / 2 + font * 0.35;
        const spans = texts
          .map(
            (t, i) =>
              `<tspan x="${width / 2}" y="${firstBaseline + i * lineHeight}">${escapeSvgText(t)}</tspan>`,
          )
          .join("");
        // 显式墨色 + 无描边：Typst 不消费 mermaid 的 CSS 类（`.label text { fill: … }`），
        // 且会把祖先的 stroke 继承到 text；两者都会让纸色底上的文字偏淡。
        // v0.10.2：导出恒为浅色纸面（docx / PDF 不跟随应用深色主题），故这里固定用
        // **浅色 `--ink`**，不能读运行时 token（深色下会得到暖白字）。数值由
        // check-design-consistency.sh 对拍 tokens.css 浅色块（此前是 #2b2c2e，已漂移）。
        return `<text text-anchor="middle" font-size="${font}" fill="${EXPORT_INK}" stroke="none">${spans}</text>`;
      }
      const spans = texts
        .map((t, i) => `<tspan x="0"${i === 0 ? "" : ' dy="1.2em"'}>${escapeSvgText(t)}</tspan>`)
        .join("");
      return `<text text-anchor="middle" y="0.35em">${spans}</text>`;
    },
  );
}

function numberAttr(tag: string, name: string): number {
  const m = new RegExp(`\\b${name}\\s*=\\s*["']([0-9.]+)(?:px)?["']`, "i").exec(tag);
  return m ? Number.parseFloat(m[1]) : 0;
}

function stripSvgTags(s: string): string {
  return s.replace(/<[^>]*>/g, "");
}

function decodeSvgEntities(s: string): string {
  return s
    .replace(/&lt;/g, "<")
    .replace(/&gt;/g, ">")
    .replace(/&quot;/g, '"')
    .replace(/&#39;/g, "'")
    .replace(/&amp;/g, "&");
}

function escapeSvgText(s: string): string {
  return s
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;");
}

/**
 * 组装一次导出的 mermaid 资源。`render` 由 App 注入真实渲染器（测试可注入 mock）——
 * ipc 不直接 import editor 的值（architecture §3 外壳模块边界）。
 */
export async function collectExportAssets(
  relPath: string,
  render: MermaidRenderer,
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
    const svg = sanitizeMermaidSvgForExport(r.svg);
    if (svg.includes("foreignObject")) {
      // 防线：改写后不得残留 foreignObject（Typst 会拒收）
      return { ok: false, message: `mermaid SVG 含 foreignObject，无法导出（${key}）` };
    }
    assets.push({ key, svg });
  }
  return { ok: true, assets };
}

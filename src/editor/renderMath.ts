// M3 S3：KaTeX 渲染封装（编辑器与导出共用同一语义——导出侧只走文本，
// 本模块服务编辑器 widget）。失败返回可展示原因，调用方就地显示原文。
//
// KaTeX 无 CDN：依赖走打包（katex/dist/katex.min.css 由 Vite 处理字体引用）。
// 信任策略：KaTeX 默认 trust:false（`\htmlClass` 等被禁用），用户内容安全。

import katex from "katex";
import "katex/dist/katex.min.css";

export type MathRenderResult =
  | { ok: true; html: string }
  | { ok: false; message: string };

/** 渲染 TeX → HTML。解析失败不抛出（spec §3.1：就地显示原文 + 轻提示）。 */
export function renderMathTex(
  tex: string,
  display: boolean,
): MathRenderResult {
  try {
    const html = katex.renderToString(tex, {
      displayMode: display,
      throwOnError: true,
      strict: "ignore",
      output: "html",
    });
    return { ok: true, html };
  } catch (e) {
    return {
      ok: false,
      message: e instanceof Error ? e.message : String(e),
    };
  }
}

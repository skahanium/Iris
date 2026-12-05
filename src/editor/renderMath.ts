// M3 S3：KaTeX 渲染封装（编辑器与导出共用同一语义——导出侧只走文本，
// 本模块服务编辑器 widget）。失败返回可展示原因，调用方就地显示原文。
//
// KaTeX 无 CDN：依赖走打包；渲染器与样式（含字体，只保留 woff2，见
// vite.config.ts）动态加载，不进首屏 chunk。widget 先占位再填充。
// 信任策略：KaTeX 默认 trust:false（`\htmlClass` 等被禁用），用户内容安全。

export type MathRenderResult =
  | { ok: true; html: string }
  | { ok: false; message: string };

type KatexApi = (typeof import("katex"))["default"];

let katexModule: Promise<KatexApi> | null = null;

function loadKatex(): Promise<KatexApi> {
  katexModule ??= (async () => {
    const [mod] = await Promise.all([
      import("katex"),
      import("katex/dist/katex.min.css"),
    ]);
    return mod.default;
  })();
  return katexModule;
}

/** 首屏后空闲预加载 KaTeX（编辑器装配时调用）。 */
export function preloadMathRenderer(): Promise<void> {
  return loadKatex().then(() => undefined);
}

/** 渲染 TeX → HTML。解析失败不抛出（spec §3.1：就地显示原文 + 轻提示）。 */
export async function renderMathTex(
  tex: string,
  display: boolean,
): Promise<MathRenderResult> {
  try {
    const katex = await loadKatex();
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

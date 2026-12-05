// M3 S3：Mermaid 渲染封装（编辑器与导出预渲染共用——spec §2.8：编辑器
// WebView 用本地打包的 mermaid 渲染为 SVG，内核接收资源并嵌入；无网络、
// 不引入第二套 JS 引擎）。失败显式：渲染失败不落空图，由调用方决定
// （编辑器显示源码 + 提示；导出显式中断）。

import mermaid from "mermaid";

export type MermaidRenderResult =
  | { ok: true; svg: string }
  | { ok: false; message: string };

let initialized = false;
let seq = 0;

function ensureInit(): void {
  if (initialized) return;
  mermaid.initialize({
    startOnLoad: false,
    securityLevel: "strict",
    // 本地打包字体族（回退系统字体）；不请求任何网络资源
    fontFamily: '"Noto Sans CJK SC", "PingFang SC", sans-serif',
  });
  initialized = true;
}

const cache = new Map<string, Promise<MermaidRenderResult>>();

/** 渲染 mermaid 源码 → SVG 文本（同源缓存；防抖由调用方控制）。 */
export function renderMermaidSvg(
  source: string,
): Promise<MermaidRenderResult> {
  ensureInit();
  const key = source;
  const hit = cache.get(key);
  if (hit) return hit;
  const p = (async (): Promise<MermaidRenderResult> => {
    const id = `iris-mmd-${++seq}`;
    try {
      const { svg } = await mermaid.render(id, source);
      if (!svg.trimStart().startsWith("<svg")) {
        return { ok: false, message: "mermaid 产出非 SVG" };
      }
      return { ok: true, svg };
    } catch (e) {
      return {
        ok: false,
        message: e instanceof Error ? e.message : String(e),
      };
    } finally {
      // mermaid 失败时可能留下临时节点
      document.getElementById(id)?.remove();
      document.getElementById(`d${id}`)?.remove();
    }
  })();
  cache.set(key, p);
  return p;
}

/** 仅校验语法（测试/轻量场景用；不渲染）。 */
export async function validateMermaid(
  source: string,
): Promise<MermaidRenderResult> {
  ensureInit();
  try {
    await mermaid.parse(source);
    return { ok: true, svg: "" };
  } catch (e) {
    return {
      ok: false,
      message: e instanceof Error ? e.message : String(e),
    };
  }
}

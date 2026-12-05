// M3 S3：Mermaid 渲染封装（编辑器与导出预渲染共用——spec §2.8：编辑器
// WebView 用本地打包的 mermaid 渲染为 SVG，内核接收资源并嵌入；无网络、
// 不引入第二套 JS 引擎）。失败显式：渲染失败不落空图，由调用方决定
// （编辑器显示源码 + 提示；导出显式中断）。
//
// 三条硬约束：
// 1. 长度前置检查——mermaid.render 对超长源码不抛错，而是把源码换成
//    「Maximum text size in diagram exceeded」占位图并成功返回。入口拦截 +
//    initialize 显式 maxTextSize，保证永远走不到那个静默分支。
// 2. 指令拒绝——图内 `%%{init}%%` / `%%{initialize}%%` 可覆盖安全级别等配置。
//    含受保护键（mermaid secure 列表）的指令一律显式失败，不静默剥离：
//    文件是真相，静默改写会让渲染结果与文件内容分叉。
// 3. 缓存有上限（LRU）且失败不入缓存——瞬时失败可重试，内存不随文档增长。

import { LONGFORM_COPY } from "./copy";

export type MermaidRenderResult =
  | { ok: true; svg: string }
  | { ok: false; message: string };

/** 源码长度硬上限（与 initialize 的 maxTextSize 同值）。 */
export const MERMAID_MAX_TEXT_SIZE = 50_000;

/** 同源缓存条数上限（LRU 淘汰最久未用）。 */
const CACHE_LIMIT = 64;

/**
 * 图内指令禁止覆盖的配置键（与 mermaid 默认 secure 列表一致）。
 * securityLevel/secure 决定 SVG 是否过 DOMPurify 与 click 回调；
 * maxTextSize/suppressErrorRendering 会把失败变成静默成功。
 */
const PROTECTED_DIRECTIVE_KEYS = [
  "securityLevel",
  "secure",
  "startOnLoad",
  "maxTextSize",
  "suppressErrorRendering",
  "maxEdges",
] as const;

const DIRECTIVE_BLOCK = /%%\{[\s\S]*?(?:\}%%|$)/g;
const PROTECTED_KEY = new RegExp(
  `["']?\\b(${PROTECTED_DIRECTIVE_KEYS.join("|")})\\b["']?\\s*:`,
  "i",
);

type MermaidApi = (typeof import("mermaid"))["default"];

let mermaidModule: Promise<MermaidApi> | null = null;
let initializedTheme: string | null = null;
let seq = 0;

class LruCache<K, V> {
  private readonly map = new Map<K, V>();
  constructor(private readonly limit: number) {}

  get(key: K): V | undefined {
    const value = this.map.get(key);
    if (value === undefined) return undefined;
    this.map.delete(key);
    this.map.set(key, value);
    return value;
  }

  set(key: K, value: V): void {
    this.map.delete(key);
    this.map.set(key, value);
    if (this.map.size <= this.limit) return;
    const oldest = this.map.keys().next().value;
    if (oldest !== undefined) this.map.delete(oldest);
  }

  delete(key: K): void {
    this.map.delete(key);
  }

  clear(): void {
    this.map.clear();
  }
}

const cache = new LruCache<string, Promise<MermaidRenderResult>>(CACHE_LIMIT);

/** 应用主题 → mermaid 主题（深色下默认主题的深色字在暗底不可读）。 */
export function currentMermaidTheme(): "dark" | "default" {
  return document.documentElement.dataset.theme === "dark" ? "dark" : "default";
}

function loadMermaid(): Promise<MermaidApi> {
  mermaidModule ??= import("mermaid").then((m) => m.default);
  return mermaidModule;
}

function ensureInit(mermaid: MermaidApi, theme: "dark" | "default"): void {
  if (initializedTheme === theme) return;
  mermaid.initialize({
    startOnLoad: false,
    securityLevel: "strict",
    // 纵深防御：即使指令绕过前置检查，mermaid 自身也会丢弃这些键
    secure: [...PROTECTED_DIRECTIVE_KEYS],
    maxTextSize: MERMAID_MAX_TEXT_SIZE,
    theme,
    // 本地打包字体族（回退系统字体）；不请求任何网络资源
    fontFamily: '"Noto Sans CJK SC", "PingFang SC", sans-serif',
  });
  initializedTheme = theme;
}

/** 图内指令命中的受保护键；无则 null。 */
function protectedDirectiveKey(source: string): string | null {
  for (const block of source.matchAll(DIRECTIVE_BLOCK)) {
    const hit = PROTECTED_KEY.exec(block[0]);
    if (hit) return hit[1];
  }
  return null;
}

/** 入口前置检查：返回拒绝原因即不进入渲染；null 表示可渲染。 */
export function mermaidSourceRejection(source: string): string | null {
  const key = protectedDirectiveKey(source);
  if (key !== null) return LONGFORM_COPY.mermaidDirectiveDenied(key);
  if (source.length > MERMAID_MAX_TEXT_SIZE) {
    return LONGFORM_COPY.mermaidTooLong(source.length, MERMAID_MAX_TEXT_SIZE);
  }
  return null;
}

/** 渲染 mermaid 源码 → SVG 文本（同源缓存；防抖由调用方控制）。 */
export function renderMermaidSvg(
  source: string,
): Promise<MermaidRenderResult> {
  const rejected = mermaidSourceRejection(source);
  if (rejected !== null) return Promise.resolve({ ok: false, message: rejected });
  const theme = currentMermaidTheme();
  const key = `${theme}\u0000${source}`;
  const hit = cache.get(key);
  if (hit) return hit;
  const pending = (async (): Promise<MermaidRenderResult> => {
    const id = `iris-mmd-${++seq}`;
    try {
      const mermaid = await loadMermaid();
      ensureInit(mermaid, theme);
      const { svg } = await mermaid.render(id, source);
      if (!svg.trimStart().startsWith("<svg")) {
        return { ok: false, message: LONGFORM_COPY.mermaidNotSvg };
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
  cache.set(key, pending);
  return pending.then((result) => {
    // 失败不入缓存：瞬时失败（渲染器加载、DOM 测量）下次可重试
    if (!result.ok) cache.delete(key);
    return result;
  });
}

/** 清空渲染缓存并让下次渲染重新 initialize（主题切换时调用）。 */
export function clearMermaidCache(): void {
  cache.clear();
  initializedTheme = null;
}

/** 首屏后空闲预加载 mermaid 核心（不进首屏 chunk）。 */
export function preloadMermaidRenderer(): Promise<void> {
  return loadMermaid().then(() => undefined);
}

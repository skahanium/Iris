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
  // htmlLabels 交给 mermaid 默认值，图内 init 指令不得改写：实测关掉它会把根 SVG
  // 的 height 从 0 改成 54（几何变化使 3 个视觉基线转红），开回来则与导出侧
  // sanitizeMermaidSvgForExport 的前提不一致。两种漂移都从这里挡掉。
  "htmlLabels",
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

/** 应用主题（缓存键与重初始化键；mermaid 侧恒用 base + themeVariables）。 */
export function currentMermaidTheme(): "light" | "dark" {
  return document.documentElement.dataset.theme === "dark" ? "dark" : "light";
}

/**
 * jsdom / 无样式环境的 token 兜底（必须与 tokens.css 浅色值一致）。
 *
 * 真实应用里 tokens.css 已加载，getComputedStyle 能解析自定义属性；jsdom 不解析
 * 自定义属性，缺兜底会让 themeVariables 出现空串。`mermaidTheme.test.ts` 逐项对拍
 * tokens.css，防止这张表与 token 漂移。
 */
export const MERMAID_TOKEN_FALLBACK: Readonly<Record<string, string>> = {
  "--paper": "#f7f4ee",
  "--shell": "#eae7e0",
  "--ink": "#2b2c2e",
  "--text-secondary": "#5f5b55",
  "--hairline": "rgba(43, 44, 46, 0.2)",
  "--fs-md": "13px",
  "--font-ui":
    '-apple-system, "PingFang SC", "Segoe UI", "Microsoft YaHei", system-ui, sans-serif',
};

function readToken(name: string): string {
  if (typeof document === "undefined") return MERMAID_TOKEN_FALLBACK[name] ?? "";
  const value = getComputedStyle(document.documentElement)
    .getPropertyValue(name)
    .trim();
  return value !== "" ? value : (MERMAID_TOKEN_FALLBACK[name] ?? "");
}

/**
 * mermaid themeVariables：把「砚」的墨/纸/发丝映射进去。
 *
 * 此前用 mermaid 内置 `default`/`dark` 主题，其调色板是淡紫 #ECECFF / 中紫 #9370DB /
 * 纯黄 #fff400——全应用唯一一处紫色，违反 spec §3.5「唯一强调色朱砂」。改用 `base`
 * 主题（完全由 themeVariables 驱动）后，图与正文同族：节点无填充（纸色）、描边用
 * 可读次要色、连线同色，深浅主题自动跟随 token。
 */
export function mermaidThemeVariables(): Record<string, string> {
  const paper = readToken("--paper");
  const shell = readToken("--shell");
  const ink = readToken("--ink");
  const line = readToken("--text-secondary");
  const hairline = readToken("--hairline");
  return {
    background: paper,
    fontFamily: readToken("--font-ui"),
    fontSize: readToken("--fs-md"),
    // 节点：无填充（纸色）+ 可读描边
    primaryColor: paper,
    primaryTextColor: ink,
    primaryBorderColor: line,
    secondaryColor: paper,
    secondaryTextColor: ink,
    secondaryBorderColor: line,
    tertiaryColor: paper,
    tertiaryTextColor: ink,
    tertiaryBorderColor: line,
    mainBkg: paper,
    nodeBorder: line,
    // 分组：凹底 + 发丝描边
    clusterBkg: shell,
    clusterBorder: hairline,
    altBackground: shell,
    // 连线与标签
    lineColor: line,
    defaultLinkColor: line,
    textColor: ink,
    titleColor: ink,
    edgeLabelBackground: paper,
    labelBackground: paper,
    // 注释
    noteBkgColor: shell,
    noteBorderColor: line,
    noteTextColor: ink,
    // 时序图
    actorBkg: paper,
    actorBorder: line,
    actorTextColor: ink,
    actorLineColor: line,
    signalColor: ink,
    signalTextColor: ink,
  };
}

function loadMermaid(): Promise<MermaidApi> {
  mermaidModule ??= import("mermaid").then((m) => m.default);
  return mermaidModule;
}

function ensureInit(mermaid: MermaidApi, theme: "light" | "dark"): void {
  if (initializedTheme === theme) return;
  mermaid.initialize({
    startOnLoad: false,
    securityLevel: "strict",
    // 纵深防御：即使指令绕过前置检查，mermaid 自身也会丢弃这些键
    secure: [...PROTECTED_DIRECTIVE_KEYS],
    maxTextSize: MERMAID_MAX_TEXT_SIZE,
    // 不设 flowchart.htmlLabels。
    //
    // S6 曾设 `flowchart: { htmlLabels: false }`，提交信息称「标签走 SVG <text>
    // 而非 foreignObject」「编辑器渲染不变」。实测两者都不成立：同一张 flowchart
    // 在 true / false 两种模式下节点标签都是 32×24 / 27.92×24 的**正尺寸**
    // foreignObject，该开关只移除了 0×0 的 labelBkg，并把根 SVG 的 height 从 `0`
    // 改成 `54`——那 1px 几何变化正是 23/24/25 三个视觉基线转红的原因（基线最后
    // 更新于 S5 的 1173d1b，早于 S6 的 e95ec19）。
    //
    // 导出侧 Typst 对 foreignObject 出告警的问题由 sanitizeMermaidSvgForExport
    // 解决（改写为 text/tspan，含 0×0 的退化分支），不需要在编辑器侧关标签。
    // base 主题完全由 themeVariables 驱动；深浅差异只体现在 token 值上
    theme: "base",
    themeVariables: mermaidThemeVariables(),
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

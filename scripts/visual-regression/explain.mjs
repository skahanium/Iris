// 视觉差异归因（v0.13.1 / M6-4）：把「哪一层、哪个 token、哪一行」变成可读报告。
//
// 三层（见 docs/design/README.md 视觉回归节「差异报告」）：
//   1. 像素层：变化比例 + bbox（png.mjs::diffPng 已返回）；
//   2. 几何层：与 bbox 相交的元素（稳定选择器路径 + 整数化 box，按相交面积从小到大取前 N）；
//   3. 样式层：对候选元素取命中规则，含 var(--x) 的声明报 token 名 + tokens.css 定义行 +
//      规则来源文件与行号；headless 下取不到规则来源时降级为「不可得」并标注。
//
// 结论二选一：可解释 / 不可解释。同帧稳定性自检：两次几何签名不一致 → 标注「页面不稳定」。
//
// 零新增依赖：CDP 走既有 cdp 对象；tokens.css 用纯文本正则解析（不引 CSS 解析库）。

/**
 * 解析 tokens.css：token 名 → { line, value }（行号 1-based）。
 * 只认 `--name: value;` 形态；`:root,[data-theme="light"]` 块归 light，`[data-theme="dark"]` 归 dark。
 * @param {string} css
 * @returns {{ light: Map<string, { line: number, value: string }>, dark: Map<string, { line: number, value: string }> }}
 */
export function parseTokensCss(css) {
  const light = new Map();
  const dark = new Map();
  const lines = css.split("\n");
  let block = "light";
  for (let i = 0; i < lines.length; i += 1) {
    const line = lines[i];
    const trimmed = line.trim();
    if (trimmed.startsWith("/*") || trimmed.startsWith("*") || trimmed.startsWith("//")) continue;
    if (trimmed.includes("[data-theme=\"dark\"]")) block = "dark";
    else if (trimmed.includes(":root") || trimmed.includes("[data-theme=\"light\"]")) block = "light";
    const m = /^\s*(--[a-z0-9-]+)\s*:\s*([^;]+);/.exec(line);
    if (!m) continue;
    const target = block === "dark" ? dark : light;
    if (!target.has(m[1])) target.set(m[1], { line: i + 1, value: m[2].trim() });
  }
  return { light, dark };
}

/** 取一段 CSS 值里出现的 `var(--x)` token 名（按出现顺序，去重）。 */
export function tokenNamesIn(value) {
  const out = [];
  const re = /var\(\s*(--[a-z0-9-]+)/gi;
  let m;
  while ((m = re.exec(value))) {
    if (!out.includes(m[1])) out.push(m[1]);
  }
  return out;
}

/** 页面内：稳定选择器路径（tag + #id 或 tag + 前两个 class + nth-of-type）。 */
export const PATH_OF_SOURCE = `
function __vrPathOf(el) {
  const esc = (s) => (window.CSS && CSS.escape ? CSS.escape(s) : s);
  if (el === document.body) return "body";
  if (el === document.documentElement) return "html";
  const parts = [];
  let n = el;
  while (n && n.nodeType === 1 && n !== document.documentElement && n !== document.body) {
    const tag = n.tagName.toLowerCase();
    if (n.id) {
      parts.unshift(tag + "#" + esc(n.id));
      break;
    }
    let part = tag;
    const cls = Array.from(n.classList).slice(0, 2).map((c) => "." + esc(c)).join("");
    part += cls;
    const parent = n.parentElement;
    if (parent) {
      const sibs = Array.from(parent.children).filter((s) => s.tagName === n.tagName);
      if (sibs.length > 1) part += ":nth-of-type(" + (sibs.indexOf(n) + 1) + ")";
    }
    parts.unshift(part);
    n = n.parentElement;
  }
  return parts.join(" > ");
}
`;

/**
 * 页面内几何采集：与 bbox 相交的元素（bbox 为 CSS 像素，已除 deviceScaleFactor）。
 * 返回 [{ path, box:{x,y,w,h}, area, depth }]，按相交面积从小到大（最具体优先）取前 limit。
 */
export function geometryScript(cssBbox, limit) {
  return `(() => {
    ${PATH_OF_SOURCE}
    const bbox = ${JSON.stringify(cssBbox)};
    const limit = ${limit};
    const out = [];
    const all = [document.body, ...document.querySelectorAll("body *")];
    for (const el of all) {
      const r = el.getBoundingClientRect();
      if (r.width <= 0 || r.height <= 0) continue;
      const ix = Math.max(0, Math.min(bbox.x + bbox.w, r.right) - Math.max(bbox.x, r.left));
      const iy = Math.max(0, Math.min(bbox.y + bbox.h, r.bottom) - Math.max(bbox.y, r.top));
      if (ix <= 0 || iy <= 0) continue;
      let depth = 0;
      for (let p = el; p && p !== document.body; p = p.parentElement) depth += 1;
      out.push({
        path: __vrPathOf(el),
        box: { x: Math.round(r.left), y: Math.round(r.top), w: Math.round(r.width), h: Math.round(r.height) },
        area: Math.round(ix * iy),
        depth,
      });
    }
    // 排序：先按「覆盖 bbox 的比例」降序（整块变色的元素优先），同覆盖率再取更深的
    // 叶子（局部文字变化时叶子比 body 更具体）。这样大范围描边/背景能命中 body，
    // 局部文字变化能命中具体节点，两种情形都能解释。
    const bboxArea = Math.max(1, bbox.w * bbox.h);
    for (const o of out) o.coverage = o.area / bboxArea;
    out.sort((a, b) => b.coverage - a.coverage || b.depth - a.depth);
    return out.slice(0, limit);
  })()`;
}

/** 同帧稳定性自检用的几何签名：候选路径 + box 的稳定串。 */
export function geometrySignature(candidates) {
  return candidates.map((c) => `${c.path}@${c.box.x},${c.box.y},${c.box.w},${c.box.h}`).join("|");
}

/**
 * 页面内 DOM 结构签名：全量元素的 tag + class 列表 + 子元素数的稳定串（djb2 哈希）。
 * 不读文本内容（文本变化由像素层承担），只看结构是否在同一帧内漂移。
 */
export const DOM_SIGNATURE_SCRIPT = `(() => {
  let h = 5381;
  const els = document.querySelectorAll("body *");
  for (const el of els) {
    const s = el.tagName + "." + Array.from(el.classList).join(".") + ":" + el.children.length;
    for (let i = 0; i < s.length; i += 1) h = ((h << 5) + h + s.charCodeAt(i)) >>> 0;
  }
  return { count: els.length, hash: h };
})()`;

/**
 * 归因一帧。
 *
 * @param {object} p
 * @param {{ send: Function, on: Function }} p.cdp
 * @param {string} p.sessionId
 * @param {{ x: number, y: number, w: number, h: number }} p.bbox 截图像素坐标
 * @param {number} p.deviceScaleFactor
 * @param {string} p.theme
 * @param {{ light: Map<string, { line: number, value: string }>, dark: Map<string, { line: number, value: string }> }} p.tokens
 * @param {number} [p.limit] 候选元素上限（默认 12）
 * @param {Function} [p.evaluate] 页面内求值函数（主脚本传入）
 */
export async function explainFrame({ cdp, sessionId, bbox, deviceScaleFactor, theme, tokens, limit = 12, evaluate }) {
  const dsf = deviceScaleFactor || 1;
  const cssBbox = {
    x: bbox.x / dsf,
    y: bbox.y / dsf,
    w: bbox.w / dsf,
    h: bbox.h / dsf,
  };
  const ev = evaluate ?? (async (cdpArg, sid, expression) => {
    const res = await cdpArg.send(
      "Runtime.evaluate",
      { expression, returnByValue: true, awaitPromise: true },
      sid,
    );
    if (res.exceptionDetails) {
      throw new Error(`页面内求值失败：${res.exceptionDetails.exception?.description ?? res.exceptionDetails.text}`);
    }
    return res.result.value;
  });

  const candidates = await ev(cdp, sessionId, geometryScript(cssBbox, limit));
  // 同帧稳定性自检：两次 DOM / 几何签名不一致 → 页面不稳定（动画 / 异步未落定），
  // 不引入新失败判据，只在报告里标注。
  const sig1 = geometrySignature(candidates);
  const dom1 = await ev(cdp, sessionId, DOM_SIGNATURE_SCRIPT);
  await new Promise((r) => setTimeout(r, 120));
  const candidates2 = await ev(cdp, sessionId, geometryScript(cssBbox, limit));
  const dom2 = await ev(cdp, sessionId, DOM_SIGNATURE_SCRIPT);
  const geometryStable = geometrySignature(candidates2) === sig1;
  const domStable = dom1?.hash === dom2?.hash && dom1?.count === dom2?.count;
  const stable = geometryStable && domStable;

  // 样式层：CDP DOM + CSS 域取命中规则。取不到时降级（不抛）。
  let ruleInfo = null;
  try {
    ruleInfo = await collectMatchedRules(cdp, sessionId, candidates.map((c) => c.path), ev);
  } catch (err) {
    ruleInfo = { unavailable: String(err?.message ?? err), nodes: {} };
  }

  const themeMap = theme === "dark" ? tokens.dark : tokens.light;
  const tokenDefs = new Map();
  const addToken = (name) => {
    if (tokenDefs.has(name)) return tokenDefs.get(name);
    const hit = themeMap.get(name) ?? tokens.light.get(name);
    const def = hit ? { name, line: hit.line, value: hit.value } : { name, line: null, value: null };
    tokenDefs.set(name, def);
    return def;
  };

  const enriched = candidates.map((c) => {
    const node = ruleInfo?.nodes?.[c.path];
    const tokensFound = [];
    const rules = [];
    if (node) {
      for (const decl of node.declarations ?? []) {
        for (const t of tokenNamesIn(decl.value)) {
          const def = addToken(t);
          tokensFound.push({ ...def, via: decl.name, source: decl.source ?? null });
        }
        if (decl.source) rules.push(decl);
      }
    }
    return { ...c, tokens: tokensFound, rules };
  });

  const anyTokenLine = enriched.some((c) => c.tokens.some((t) => t.line !== null));
  const anyRuleSource = enriched.some((c) => c.rules.length > 0);
  const explained = enriched.length > 0 && (anyTokenLine || anyRuleSource);
  const reasons = [];
  if (enriched.length === 0) reasons.push("bbox 与任何可见元素不相交（可能是滚动条 / 合成层 / 字体光栅化）");
  if (!anyTokenLine && !anyRuleSource && enriched.length > 0) {
    reasons.push("命中元素没有可归因的 token 声明或规则来源（降级：样式来源不可得）");
  }
  if (ruleInfo?.unavailable) reasons.push(`样式域不可用：${ruleInfo.unavailable}`);

  return {
    pixel: { bbox, ratio: null },
    // DOM 签名与几何签名（v0.13.1 / M6-4）：把「结构差异」与「几何差异」从像素差异里分离出来。
    // 两者都只用于报告与同帧稳定性自检，不新增失败判据。
    domSignature: dom1 ?? null,
    geometrySignature: sig1,
    stable,
    stability: { geometry: geometryStable, dom: domStable, domElements: dom1?.count ?? null },
    conclusion: explained ? "explained" : "unexplained",
    reasons,
    candidates: enriched,
    tokens: [...tokenDefs.values()],
    sourceNote: ruleInfo?.unavailable ? "样式域不可用（降级）" : ruleInfo?.sourceNote ?? null,
  };
}

/**
 * 收集候选元素的命中规则（CSS.getMatchedStylesForNode）。
 * 返回 { nodes: { [path]: { declarations: [{name, value, source: {file, line} | null}] } }, sourceNote }
 */
async function collectMatchedRules(cdp, sessionId, paths, ev) {
  const sheets = new Map();
  cdp.on(sessionId, "CSS.styleSheetAdded", (p) => {
    if (p?.header?.styleSheetId) sheets.set(p.header.styleSheetId, p.header);
  });
  await cdp.send("DOM.enable", {}, sessionId);
  await cdp.send("CSS.enable", {}, sessionId);
  // 让 CSS.styleSheetAdded 事件先到齐（事件在 enable 之后异步派发）。
  await new Promise((r) => setTimeout(r, 150));
  // Vite dev 下样式以 <style data-vite-dev-id> 注入，CDP 的 header 没有 sourceURL。
  // 用「文本长度 + 开头片段」把 styleSheetId 对回源文件路径（dev id 即文件绝对路径）。
  let devStyles = [];
  try {
    devStyles = await ev(
      cdp,
      sessionId,
      `Array.from(document.querySelectorAll("style[data-vite-dev-id]")).map((s) => {
        const t = s.textContent || "";
        return { id: s.getAttribute("data-vite-dev-id"), len: t.length, head: t.slice(0, 80) };
      })`,
    );
  } catch {
    devStyles = [];
  }
  const sheetTextCache = new Map();
  const devIdForSheet = async (styleSheetId) => {
    if (sheetTextCache.has(styleSheetId)) return sheetTextCache.get(styleSheetId);
    let devId;
    try {
      const { text } = await cdp.send("CSS.getStyleSheetText", { styleSheetId }, sessionId);
      const head = text.slice(0, 80);
      const hit = devStyles.find((d) => d.len === text.length && d.head === head);
      devId = hit?.id ?? null;
    } catch {
      devId = null;
    }
    sheetTextCache.set(styleSheetId, devId);
    return devId;
  };
  const { root } = await cdp.send("DOM.getDocument", { depth: 1 }, sessionId);
  const nodes = {};
  let sourceNote = null;
  for (const path of paths) {
    let ids;
    try {
      const r = await cdp.send("DOM.querySelectorAll", { nodeId: root.nodeId, selector: path }, sessionId);
      ids = r.nodeIds ?? [];
    } catch {
      continue;
    }
    if (!ids || ids.length === 0) continue;
    let matched;
    try {
      matched = await cdp.send("CSS.getMatchedStylesForNode", { nodeId: ids[0] }, sessionId);
    } catch (err) {
      sourceNote = String(err?.message ?? err);
      continue;
    }
    const declarations = [];
    const pushProps = async (props, selector, styleSheetId) => {
      for (const p of props ?? []) {
        // `--x: …` 是 token 的**定义**，不是消费点：只报真正用 var() 的声明。
        if (p.name && p.name.startsWith("--")) continue;
        if (!/var\(/i.test(p.value ?? "")) continue;
        // 注意：CSSProperty 没有 styleSheetId（那是 CSSStyle 的字段），必须由调用方传进来。
        let source = null;
        if (p.range && styleSheetId) {
          const header = sheets.get(styleSheetId);
          if (header) {
            source = {
              file: header.sourceURL || (await devIdForSheet(styleSheetId)) || null,
              line: (header.startLine ?? 0) + (p.range.startLine ?? 0) + 1,
            };
          }
        }
        declarations.push({ name: p.name, value: p.value, selector: selector ?? null, source });
      }
    };
    await pushProps(matched.inlineStyle?.cssProperties, "inline", matched.inlineStyle?.styleSheetId);
    for (const m of matched.matchedCSSRules ?? []) {
      await pushProps(
        m.rule?.style?.cssProperties,
        m.rule?.selectorList?.text ?? null,
        m.rule?.style?.styleSheetId,
      );
    }
    if (declarations.length > 0) {
      nodes[path] = { declarations };
    }
  }
  if (!sourceNote) {
    const anySheet = [...sheets.values()].some((h) => h.sourceURL);
    sourceNote = anySheet
      ? null
      : `规则来源：Vite dev 的 style[data-vite-dev-id] 映射（收到 ${sheets.size} 张表）`;
  }
  return { nodes, sourceNote };
}

/** 一帧的报告摘要（控制台一行）。 */
export function summarizeFrame(label, report) {
  const parts = [`${label}：${report.conclusion === "explained" ? "可解释" : "不可解释"}`];
  if (report.stable === false) parts.push("页面不稳定");
  if (report.tokens?.length) parts.push(`token: ${report.tokens.map((t) => `${t.name}${t.line ? `@${t.line}` : ""}`).join(", ")}`);
  const top = report.candidates?.[0];
  if (top) parts.push(`候选 ${top.path}`);
  return parts.join("；");
}

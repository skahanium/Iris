// 模糊评分（S4 §4.2）：子序列匹配 + 命中/连续/基名/词边界加分 + 跨度惩罚。
// 查询与候选均 NFC + 小写；词边界含 `/ - _ 空格` 与驼峰（基于原始串）。
// 评分纯函数、无 DOM 依赖，供 ⌘P 与 ⌘K 复用。

export interface FuzzyMatch {
  score: number;
  /** 命中下标（针对候选串，用于高亮） */
  indices: number[];
}

const BOUNDARY_CHARS = new Set(["/", "-", "_", " "]);

/**
 * 字素簇分段器单例（v0.11.12）。
 *
 * 构造参数是常量，而 `fuzzyFilter` 每击键对**每个候选**各调一次 `normalizeWithMap`
 * （2 万篇文档 = 2 万次构造）。提到模块级即可，无参数变化需要重新构造。
 */
const GRAPHEME_SEGMENTER =
  typeof Intl !== "undefined" && "Segmenter" in Intl
    ? new Intl.Segmenter(undefined, { granularity: "grapheme" })
    : null;

function normalize(s: string): string {
  return s.normalize("NFC").toLowerCase();
}

/**
 * 归一化并记录映射：normalized 第 i 字符 → 原串下标 map[i]。
 * 以「码位 + 组合符」为簇整体 NFC/小写，簇内字符都映射到簇首——高亮据此回到原串。
 */
function normalizeWithMap(s: string): { text: string; map: number[] } {
  const text = normalize(s);
  const map: number[] = [];
  // 整串归一化（希腊词尾 sigma、韩文 jamo 组合都依赖上下文），
  // 再用字素簇把归一位置映射回原串，供高亮使用。
  const segmenter = GRAPHEME_SEGMENTER;
  if (segmenter) {
    let pos = 0;
    for (const { segment, index } of segmenter.segment(s)) {
      const partLen = segment.normalize("NFC").toLowerCase().length;
      for (let k = 0; k < partLen && pos < text.length; k += 1) {
        map.push(index);
        pos += 1;
      }
    }
    while (pos < text.length) {
      map.push(Math.max(s.length - 1, 0));
      pos += 1;
    }
  } else {
    for (let i = 0; i < text.length; i += 1) map.push(Math.min(i, s.length - 1));
  }
  return { text, map };
}

/** 小写 NFC 子序列匹配（⌘K 用；不排序、不计分）。 */
export function isSubsequence(query: string, candidate: string): boolean {
  const q = [...normalize(query)];
  const c = normalize(candidate);
  let i = 0;
  for (const ch of c) {
    if (i < q.length && q[i] === ch) i += 1;
  }
  return i === q.length;
}

function isWordBoundary(original: string, idx: number): boolean {
  if (idx === 0) return true;
  const prev = original[idx - 1];
  const cur = original[idx];
  if (BOUNDARY_CHARS.has(prev)) return true;
  // 驼峰：前一小写/数字 → 当前大写
  if (cur !== undefined && cur === cur.toUpperCase() && cur !== cur.toLowerCase()) {
    return prev === prev.toLowerCase() && prev !== prev.toUpperCase() || /[0-9]/.test(prev);
  }
  return false;
}

/**
 * 候选评分。查询为空时视为全命中但无加分（由调用方决定排序，如最近打开）。
 * 无子序列匹配返回 null。
 */
export function fuzzyScore(query: string, candidate: string): FuzzyMatch | null {
  const original = candidate;
  const q = normalize(query);
  const { text: c, map } = normalizeWithMap(candidate);
  if (q.length === 0) {
    return { score: 0, indices: [] };
  }

  // 归一空间的命中位置（评分与连续性按归一空间计算）
  const positions: number[] = [];
  let ci = 0;
  for (const qch of q) {
    const found = c.indexOf(qch, ci);
    if (found === -1) return null;
    positions.push(found);
    ci = found + 1;
  }

  // 基名区间（基于原始串最后一个 `/`）；词边界按原串对应下标判断
  const basenameStart = original.lastIndexOf("/") + 1;

  let score = 0;
  for (let i = 0; i < positions.length; i += 1) {
    const pos = positions[i];
    const idx = map[pos];
    score += 2; // 命中
    if (i > 0 && pos === positions[i - 1] + 1) score += 3; // 连续
    if (idx >= basenameStart) score += 2; // 基名
    if (isWordBoundary(original, idx)) score += 3; // 词边界
  }
  const span = positions[positions.length - 1] - positions[0] + 1;
  score -= span - positions.length; // 跨度内跳过字符
  // 高亮返回原串下标
  return { score, indices: positions.map((pos) => map[pos]) };
}

export interface FuzzyResult<T> {
  item: T;
  score: number;
  indices: number[];
}

/**
 * 对候选项评分并排序：分数降序；同分候选越短优先；再按原序稳定。
 * 返回前 limit 条（默认 50）。
 */
export function fuzzyFilter<T>(
  query: string,
  items: T[],
  textOf: (item: T) => string,
  limit = 50,
): Array<FuzzyResult<T>> {
  const scored: Array<FuzzyResult<T> & { order: number; length: number }> = [];
  items.forEach((item, order) => {
    const text = textOf(item);
    const match = fuzzyScore(query, text);
    if (match) {
      scored.push({ item, score: match.score, indices: match.indices, order, length: text.length });
    }
  });
  scored.sort((a, b) => b.score - a.score || a.length - b.length || a.order - b.order);
  return scored.slice(0, limit).map(({ item, score, indices }) => ({ item, score, indices }));
}

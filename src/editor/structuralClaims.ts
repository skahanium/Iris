// 模型层的结构占位区间（v0.12.19 B7b / A43、A45；v0.12.20 B7c 归一）。
//
// `markerHide.claimedRanges` 是**装饰层实际 replace 的区间**，依赖 field 更新顺序；
// 公式层 / linkDisplay 需要的是「表格块、表题注、HTML 块、frontmatter 这些结构性区间」，
// 无论对应层此刻是否已替换（例如光标进入表格、表格暂时显示源码）都必须让位。
// 这些区间在唯一 IR 模型里已有同源结果，直接取模型坐标，避免装饰层之间互相等待。
//
// v0.12.20：本 accessor 是**唯一**的模型层结构占位来源——linkDisplay 的方言 / 自动链接
// 分支、longformDecor 的公式过滤、longformViews 的图片让位都读它（不再分别用
// `claimedRanges` 或 `syntax.masks` 拼一套）。**markerHide 不消费它**：标记显隐按
// 「光标所在结构」判（spec §3.1 v0.44），表格不在该集合内。
//
// 坐标：`tableBlocks` / `tables` / `frontmatter` 是剥 BOM 坐标，加 `model.bom`；
// HTML 构造与 `syntax` 其余字段是 source 坐标。
//
// 返回数组按 `from` 升序、且已合并重叠区间（见 `mergeClaims`）：调用方用
// `overlapsStructural` 二分即可 O(log n) 判定，不再逐项 `.some(...)`。

import type { EditorModel } from "./editorModel";
import type { Span } from "./replacedRanges";

const cache = new WeakMap<EditorModel, Span[]>();

/** 合并按 `from` 升序的重叠区间（半开区间；相接但不重叠的不合并）。 */
function mergeClaims(sorted: Span[]): Span[] {
  const out: Span[] = [];
  for (const s of sorted) {
    const last = out[out.length - 1];
    if (last && s.from < last.to) {
      if (s.to > last.to) last.to = s.to;
    } else {
      out.push({ from: s.from, to: s.to });
    }
  }
  return out;
}

function compute(model: EditorModel): Span[] {
  const out: Span[] = [];
  const bom = model.bom;
  for (const b of model.tableBlocks) {
    out.push({ from: b.from + bom, to: b.to + bom });
  }
  // 表题注整行（`Table: … {#tbl:id}`）：由 longformViews 的 TableCaptionWidget 接管。
  // 缺了它，题注里的公式 / 链接 / 图片会被其它层再改写成嵌套 replace。
  for (const t of model.tables) {
    out.push({ from: t.from + bom, to: t.to + bom });
  }
  for (const c of model.syntax.constructs) {
    if (c.id === "html_block" || c.id === "html_table" || c.id === "html_comment") {
      out.push({ from: c.start_utf16, to: c.end_utf16 });
    }
  }
  if (model.frontmatter) {
    out.push({ from: model.frontmatter.from + bom, to: model.frontmatter.to + bom });
  }
  out.sort((a, b) => a.from - b.from || a.to - b.to);
  return mergeClaims(out);
}

/** 模型层结构占位区间（按 model 做 WeakMap 缓存；同一份模型只算一次）。 */
export function structuralClaimRanges(model: EditorModel): Span[] {
  const hit = cache.get(model);
  if (hit) return hit;
  const spans = compute(model);
  cache.set(model, spans);
  return spans;
}

/**
 * `[from, to)` 是否与已排序的模型层结构占位严格重叠（二分）。
 *
 * `claims` 必须来自 `structuralClaimRanges`（按 `from` 升序且互不重叠）。
 */
export function overlapsStructural(claims: readonly Span[], from: number, to: number): boolean {
  if (to <= from || claims.length === 0) return false;
  let lo = 0;
  let hi = claims.length - 1;
  let idx = -1;
  // 最后一个 `from < to` 的区间：只有它可能覆盖 `[from, to)`（互不重叠 + 升序）。
  while (lo <= hi) {
    const mid = (lo + hi) >> 1;
    if (claims[mid].from < to) {
      idx = mid;
      lo = mid + 1;
    } else {
      hi = mid - 1;
    }
  }
  return idx >= 0 && claims[idx].to > from;
}

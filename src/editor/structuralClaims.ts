// 模型层的结构占位区间（v0.12.19 B7b / A43、A45）。
//
// `markerHide.claimedRanges` 是**装饰层实际 replace 的区间**，依赖 field 更新顺序；
// 公式层 / linkDisplay 需要的是「表格块、HTML 块、frontmatter 这些结构性区间」，
// 无论对应层此刻是否已替换（例如光标进入表格、表格暂时显示源码）都必须让位。
// 这些区间在唯一 IR 模型里已有同源结果，直接取模型坐标，避免装饰层之间互相等待。
//
// 坐标：`tableBlocks` / `frontmatter` 是剥 BOM 坐标，加 `model.bom`；HTML 构造
// 与 `syntax` 其余字段是 source 坐标。

import type { EditorModel } from "./editorModel";
import type { Span } from "./replacedRanges";

export function structuralClaimRanges(model: EditorModel): Span[] {
  const out: Span[] = [];
  const bom = model.bom;
  for (const b of model.tableBlocks) {
    out.push({ from: b.from + bom, to: b.to + bom });
  }
  for (const c of model.syntax.constructs) {
    if (c.id === "html_block" || c.id === "html_table" || c.id === "html_comment") {
      out.push({ from: c.start_utf16, to: c.end_utf16 });
    }
  }
  if (model.frontmatter) {
    out.push({ from: model.frontmatter.from + bom, to: model.frontmatter.to + bom });
  }
  return out;
}

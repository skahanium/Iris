// 「实际被替换区间」的统一提取（v0.7.1 S3；spec §3.1 v0.44 让位规则）。
//
// v0.7.0 的让位规则 claim 了 7 个 dialect 数组的**整段**（callout 整块、脚注定义块
// 整块……），而各层实际替换的区间窄得多：callout 只替换每行 `> ` 前缀与首行
// `[!type]`；链接只替换 `[` 与 `](目标)`（label 是 mark）；脚注定义块光标在外才整块
// 折叠。结果 callout 正文 / 链接 label / 脚注正文里的标记永不隐身（违反 M3c DoD）。
//
// 本模块让各层从**自己的装饰集**里导出当前真正 replace 的区间，markerHide /
// htmlBlocks 据此让位——不再复制别层的判定规则，也不会随别层改动而漂移。

import type { DecorationSet } from "@codemirror/view";

export interface Span {
  from: number;
  to: number;
}

/**
 * 从装饰集里取出**实际被替换**的区间（`Decoration.replace`）。
 *
 * 判据：区间非空（`to > from`，排除 `Decoration.line` 与零长 `Decoration.widget`），
 * 且 spec 不是 mark——mark 一定带 `class` 或 `attributes`；replace 是 `widget` /
 * `block` / 空 spec（`Decoration.replace({})`）。
 */
export function replacedRangesOf(set: DecorationSet, docLength: number): Span[] {
  const out: Span[] = [];
  set.between(0, docLength, (from, to, value) => {
    if (to <= from) return;
    const spec = value.spec as {
      widget?: unknown;
      block?: boolean;
      class?: string;
      attributes?: unknown;
    };
    const isMark = spec.class !== undefined || spec.attributes !== undefined;
    const isReplace = spec.widget !== undefined || spec.block !== undefined || !isMark;
    if (isReplace) out.push({ from, to });
  });
  return out;
}

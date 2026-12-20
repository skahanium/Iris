// M3 S1 方言语义镜像（AGENTS 铁律 6）：与 `crates/iris-core/src/parser.rs` 的
// DialectDoc 对拍同一份 `tests/corpus/m3-dialect-structure.json`（编号/锚点/
// callout/脚注/交叉引用语义）。本模块是纯函数，不依赖 CM6；S3/S4 的装饰层
// 消费这里的识别结果。
//
// 与内核逐条对齐的口径（分歧一律以语料为准）：
// - 标题：顶层 ATX（≤3 空格前导、`#` 独占行）与顶层 Setext（段落 + `=`/`-` 下划线）
//   参与编号与 `{#sec:id}` 锚点；引用块与列表项内的标题两侧都不计（内核跳过引用块内
//   Heading 块，列表项内的标题本就不产块）。
// - 代码：围栏（按开栏完整定界串比较）与缩进代码（相对列表内容缩进 ≥4，且不能打断
//   段落）整段跳过；行内代码按等长空格掩码后再扫引用/脚注/图题注（掩码遵循 CommonMark：
//   N 个反引号开启、恰好 N 个反引号闭合，反斜杠转义的反引号不开片段）。
// - HTML 块：CommonMark 类型 1–7 的整块行不参与任何方言识别（comrak 的 HtmlBlock 内容
//   不是 inline 节点，内核看不到其中的图题注/交叉引用/脚注引用/标题/callout/表题注）。
// - 脚注：只有存在定义的引用才计号（comrak 不为无定义引用建节点）；定义块内的引用
//   不计号；未被引用的定义块整体不产生行内方言（comrak 丢弃该块）。
// - 图题注：alt 取源码原文（不解码实体/转义）；属性块内允许其它 token。
// - 表题注：题注行 + 下一非空行必须是真 GFM 表（表头含 `|` 且分隔行单元格数一致）
//   或 `<table` 开头的 HTML 块，且不在引用块/列表项内。
// - callout：引用块（任意嵌套深度）段落首行的 `[!type]`；列表项内的引用不算。

import type { LongformRange } from "./longform";
import {
  classifyLines,
  compareLabels,
  indentColumns,
  isTableStart,
  isThematicBreak,
  matchListMarker,
  scanFigures,
  type LineInfo,
} from "./dialectScan";
import {
  detectFrontmatter,
  inlineCodeRanges,
  isEscaped,
  maskInlineCode,
  splitTrailingAttrs,
  stripTrailingBlockId,
} from "./dialectText";
import type {
  CalloutDialect,
  CrossrefDialect,
  DialectStructure,
  FigureDialect,
  FootnoteDialect,
  FootnoteRefDialect,
  HeadingDialect,
  ImageDialect,
  TableBlockDialect,
  TableDialect,
} from "./dialectTypes";

export type {
  CalloutDialect,
  CrossrefDialect,
  DialectStructure,
  FigureDialect,
  FootnoteDialect,
  FootnoteRefDialect,
  HeadingDialect,
  ImageDialect,
  TableBlockDialect,
  TableDialect,
} from "./dialectTypes";
export {
  detectFrontmatter,
  htmlBlockStartType,
  inlineCodeRanges,
  splitTrailingAttrs,
  stripTrailingBlockId,
} from "./dialectText";


/** spec §2.7 callout 封闭类型清单（v0.32）。 */
export const CALLOUT_TYPES = ["note", "tip", "important", "warning", "caution", "quote"] as const;

const SEC_ID = /^#sec:([A-Za-z0-9_-]+)$/;
const TBL_ID = /^#tbl:([A-Za-z0-9_-]+)$/;
const CALLOUT_LINE = /^\[!([a-z0-9]+)\]([\s\S]*)$/;
const XREF = /\[@(fig|tbl|sec):([A-Za-z0-9_-]+)\]/g;
const FN_REF = /\[\^([^[\]]+)\]/g;

function parseSecAttrs(inner: string): { unnumbered: boolean; secId: string | null } {
  let unnumbered = false;
  let secId: string | null = null;
  let rest = inner.trim();
  if (rest.startsWith("-")) {
    unnumbered = true;
    rest = rest.slice(1).trimStart();
  }
  for (let tok of rest.split(/\s+/)) {
    if (tok.startsWith("-")) {
      unnumbered = true;
      tok = tok.slice(1);
    }
    const m = tok.match(SEC_ID);
    if (m) secId = m[1];
  }
  return { unnumbered, secId };
}


/** 标题显示文本：只剥行尾块 ID 与属性块（双向顺序），不剥 `#`（ATX 前缀已由调用方切出）。 */
function headingPlainText(content: string): string {
  const noId = stripTrailingBlockId(content);
  const { before } = splitTrailingAttrs(noId);
  return stripTrailingBlockId(before).trim();
}

/** 省略前导零分量（spec v0.33）：自 H2/H3 起笔首节为 1 而非 0.1。 */
function formatNumber(counters: number[], level: number): string {
  const slice = counters.slice(0, level);
  const start = slice.findIndex((c) => c !== 0);
  return slice.slice(start < 0 ? 0 : start).join(".");
}

export function analyzeDialect(
  source: string,
  precomputedMathRanges?: LongformRange[],
): DialectStructure {
  // `parse_doc` 的契约是「调用方已去 BOM / 归一 LF」（坐标按原文对拍，见 parser.rs::parse_doc）。
  // 编辑器缓冲可能带 BOM，这里做防御性剥离；语料不锁 BOM——那会与原文坐标契约冲突。
  const fm = detectFrontmatter(source);
  const text = fm.text;
  const lines = text.split("\n");
  const begin = fm.begin;
  const frontmatter = fm.range;
  const frontmatterUnclosed = fm.unclosed;

  const infos = classifyLines(lines, begin);

  // 公式区间（块级/行内/展示式）内的 `[@…]` / `[^…]` / `![…]` 不是方言：
  // 内核启用 comrak math 后 Math/MathBlock 节点不含 Text 子节点，这里必须同口径。
  // 只在文本含 `$` 时做整篇扫描，避免无公式文档的额外开销。
  // B2：`analyzeDialect` 不再自行 parse（R7 清零）；生产调用方 ir.ts / editorModel 总是
  // 传入同一次 parse 计算出的 math 区间。未传时视为无公式（仅测试的纯文本调用）。
  const mathRanges = precomputedMathRanges
    ? precomputedMathRanges.filter(
        (r) => r.kind === "math-inline" || r.kind === "math-display" || r.kind === "math-block",
      )
    : [];
  const inMath = (pos: number) =>
    mathRanges.some((r) => pos >= r.from && pos < r.to);

  const codeRanges = text.includes("`") ? inlineCodeRanges(text) : [];

  const headings: HeadingDialect[] = [];
  const tables: TableDialect[] = [];
  const callouts: CalloutDialect[] = [];
  const figItems: {
    figId: string | null;
    caption: string;
    src: string;
    defId: number | null;
    from: number;
    to: number;
  }[] = [];
  const xrefItems: {
    kind: "fig" | "tbl" | "sec";
    targetId: string;
    defId: number | null;
    from: number;
    to: number;
  }[] = [];
  const refItems: { label: string; defId: number | null; from: number; to: number }[] = [];
  const defItems: { label: string; defId: number; topLevel: boolean }[] = [];
  // 脚注定义块 span（渲染层放页边注 / 文末列表 / 跳转目标用）
  const defBlocks = new Map<
    number,
    {
      label: string;
      from: number;
      to: number;
      bodyFrom: number;
      bodyTo: number;
      quoteDepth: number;
      indent: number;
    }
  >();

  const counters = [0, 0, 0];

  const nextIsTable = (i: number): boolean => {
    let j = i + 1;
    while (j < lines.length && infos[j].blank) j += 1;
    if (j >= lines.length) return false;
    const head = infos[j];
    if (head.skip || head.code || head.quoteDepth !== 0 || head.inList || head.defId !== null) {
      return false;
    }
    // 只有「起始行」以 `<table` 开头的 HTML 块才算（内核要求下一块是 Table 或 `<table` HTML 块）。
    if (head.htmlStart) return /^<table/i.test(head.content);
    if (head.html) return false;
    const delim = infos[j + 1];
    if (!delim || delim.skip || delim.code || delim.html || delim.quoteDepth !== 0 || delim.inList) {
      return false;
    }
    if (delim.defId !== null) return false;
    return isTableStart(head.content, delim.content);
  };

  for (let i = begin; i < lines.length; i++) {
    const info = infos[i];
    // HTML 块内的行不参与任何方言识别（内核的 HtmlBlock 内容不是 inline 节点），
    // 但仍要推进定义块 span（定义体内可包含 HTML 块）。
    if (info.skip || info.code || info.html) {
      if (info.defId !== null) {
        const prev = defBlocks.get(info.defId);
        if (prev) {
          prev.to = info.offset + info.raw.length;
          prev.bodyTo = prev.to;
        }
      }
      continue;
    }

    // —— 标题（ATX / Setext）——
    if (info.atx || info.setext) {
      const level = info.atx ? info.atx.level : (info.setext?.level ?? 1);
      const body = info.atx ? info.atx.body : (info.setext?.text ?? "");
      const noId = stripTrailingBlockId(body);
      const { inner } = splitTrailingAttrs(noId);
      const { unnumbered, secId } = inner ? parseSecAttrs(inner) : { unnumbered: false, secId: null };
      let number: string | null = null;
      if (!unnumbered && level <= 3) {
        counters[level - 1] += 1;
        for (let k = level; k < 3; k++) counters[k] = 0;
        number = formatNumber(counters, level);
      }
      // Setext 的块 span 含下划线行；编号插入点在内容行首（ATX 在 `#` 前缀后）
      const isSetext = !info.atx;
      const to = isSetext
        ? Math.min(text.length, info.offset + info.raw.length + 1 + (lines[i + 1]?.length ?? 0))
        : info.offset + info.raw.length;
      const hashPrefix = info.atx ? info.content.match(/^(#{1,6})[ \t]*/)?.[0].length ?? 0 : 0;
      headings.push({
        text: headingPlainText(body),
        level,
        secId,
        unnumbered,
        number,
        from: info.offset,
        to,
        numberAt: info.contentOffset + hashPrefix,
      });
    }

    // —— 表题注：`Table: … {#tbl:id}` 且下一非空行是真表格 ——
    if (
      !info.atx &&
      !info.setext &&
      !info.inSetext &&
      info.quoteDepth === 0 &&
      !info.inList &&
      info.defId === null &&
      !info.blank &&
      !info.paraOpenBefore &&
      info.content.startsWith("Table:")
    ) {
      const { before, inner } = splitTrailingAttrs(info.content.slice("Table:".length));
      let tblId: string | null = null;
      if (inner) {
        for (const tok of inner.split(/\s+/)) {
          const m = tok.match(TBL_ID);
          if (m) tblId = m[1];
        }
      }
      const caption = before.trim();
      if (tblId && caption && nextIsTable(i)) {
        tables.push({
          tblId,
          caption,
          number: tables.length + 1,
          from: info.offset,
          to: info.offset + info.raw.length,
        });
      }
    }

    // —— callout：引用块段落首行 ——
    if (info.quoteParaStart) {
      const m = CALLOUT_LINE.exec(info.content);
      if (m) {
        const title = m[2].trim();
        // 区域 = 本行起到连续非空引用行止（与内核「QuoteParagraph 连续块合并」同口径）
        let regionTo = info.offset + info.raw.length;
        let k = i + 1;
        // 注：相邻 callout 标记（无空行）**不会**产生两个 callout——quoteParaStart
        // 要求 `!paraOpenBefore`（dialect.ts:751-752），同段落内的后续行不是段落起点，
        // 第二行只是第一个 callout 的正文。不同段落由空行分隔，而空行已经会终止
        // 这里的延伸。所以不存在「两个 callout 区域重叠」的情形。
        while (k < lines.length && infos[k].quoteDepth > 0 && !infos[k].blank) {
          regionTo = infos[k].offset + infos[k].raw.length;
          k += 1;
        }
        callouts.push({
          type: m[1],
          title: title === "" ? null : title,
          known: (CALLOUT_TYPES as readonly string[]).includes(m[1]),
          from: info.offset,
          to: regionTo,
        });
      }
    }

    // —— 行内：图题注 / 交叉引用 / 脚注引用（行内代码已掩码）——
    const masked = maskInlineCode(info.rest, info.restOffset, codeRanges);
    for (const f of scanFigures(masked, info.rest)) {
      if (inMath(info.restOffset + f.from)) continue;
      figItems.push({
        figId: f.figId,
        caption: f.caption,
        src: f.src,
        defId: info.defId,
        from: info.restOffset + f.from,
        to: info.restOffset + f.to,
      });
    }
    for (const m of masked.matchAll(XREF)) {
      const index = m.index ?? 0;
      if (isEscaped(masked, index)) continue;
      const at = info.restOffset + index;
      if (inMath(at)) continue;
      xrefItems.push({
        kind: m[1] as "fig" | "tbl" | "sec",
        targetId: m[2],
        defId: info.defId,
        from: at,
        to: at + m[0].length,
      });
    }
    for (const m of masked.matchAll(FN_REF)) {
      const index = m.index ?? 0;
      if (isEscaped(masked, index)) continue;
      const at = info.restOffset + index;
      if (inMath(at)) continue;
      refItems.push({ label: m[1], defId: info.defId, from: at, to: at + m[0].length });
    }
    if (info.defLabel !== null && info.defId !== null) {
      defItems.push({
        label: info.defLabel,
        defId: info.defId,
        topLevel: info.quoteDepth === 0 && !info.inList,
      });
      // 定义块 span：首行记 bodyFrom（`[^label]: ` 之后），后续行持续延展 to
      const marker = info.content.match(/^\[\^[^\]]+\]:[ \t]*/);
      const bodyFrom = info.contentOffset + (marker ? marker[0].length : 0);
      const prev = defBlocks.get(info.defId);
      if (!prev) {
        defBlocks.set(info.defId, {
          label: info.defLabel,
          from: info.contentOffset,
          to: info.offset + info.raw.length,
          bodyFrom,
          bodyTo: info.offset + info.raw.length,
          quoteDepth: info.quoteDepth,
          indent: indentColumns(info.rest),
        });
      } else {
        prev.to = info.offset + info.raw.length;
        prev.bodyTo = prev.to;
      }
    } else if (info.defId !== null) {
      // 定义块续行：延展 span
      const prev = defBlocks.get(info.defId);
      if (prev) {
        prev.to = info.offset + info.raw.length;
        prev.bodyTo = prev.to;
      }
    }
  }

  // —— 脚注定义块活性：comrak 只为「被引用」的定义的块建 AST ——
  const defLabels = new Set<string>(defItems.map((d) => d.label));
  const liveIds = new Set<number>();
  for (let changed = true; changed; ) {
    changed = false;
    for (const r of refItems) {
      if (r.defId !== null && !liveIds.has(r.defId)) continue;
      for (const d of defItems) {
        if (d.label === r.label && !liveIds.has(d.defId)) {
          liveIds.add(d.defId);
          changed = true;
        }
      }
    }
  }

  const live = (defId: number | null): boolean => defId === null || liveIds.has(defId);

  // —— 表格块（S5）：GFM 表 = 表头+分隔行起的连续行样行；HTML 块 = `<table` 起的
  // 连续 html 行。只取顶层（引用块/列表项内的表不进组件，与题注紧邻口径一致）。——
  const tableBlocks: TableBlockDialect[] = [];
  for (let i = begin; i < lines.length; i++) {
    const info = infos[i];
    if (info.skip || info.code) continue;
    if (info.htmlStart && /^<table/i.test(info.content)) {
      // 终止空行虽被分类器标 html（供脚注定义块推进状态用），但不属于表块区间——
      // 否则块 to 吞掉一个换行，改写表块会吃掉其后的空行
      let endLine = i;
      while (
        endLine + 1 < lines.length &&
        infos[endLine + 1].html &&
        !infos[endLine + 1].blank
      ) {
        endLine += 1;
      }
      tableBlocks.push({
        kind: "html",
        from: info.offset,
        to: infos[endLine].offset + infos[endLine].raw.length,
      });
      i = endLine;
      continue;
    }
    if (info.html || info.blank || info.quoteDepth > 0 || info.inList || info.defId !== null) {
      continue;
    }
    const delim = infos[i + 1];
    if (!delim || delim.skip || delim.code || delim.html || delim.quoteDepth !== 0 || delim.inList) {
      continue;
    }
    if (delim.defId !== null || !isTableStart(info.content, delim.content)) continue;
    // GFM 行样行：非空、非其它块起点（表在空行或块级结构开始处终止）
    const rowish = (inf: LineInfo): boolean =>
      !inf.blank &&
      !inf.skip &&
      !inf.code &&
      !inf.html &&
      inf.quoteDepth === 0 &&
      !inf.inList &&
      inf.defId === null &&
      !inf.atx &&
      !inf.setext &&
      !inf.inSetext &&
      !inf.htmlStart &&
      !inf.inList &&
      !isThematicBreak(inf.content) &&
      matchListMarker(inf.content) === null;
    let endLine = i + 1;
    while (endLine + 1 < lines.length && rowish(infos[endLine + 1])) endLine += 1;
    tableBlocks.push({
      kind: "gfm",
      from: info.offset,
      to: infos[endLine].offset + infos[endLine].raw.length,
    });
    i = endLine;
  }

  const images: ImageDialect[] = figItems
    .filter((f) => live(f.defId))
    .map((f) => ({
      alt: f.caption,
      src: f.src,
      figId: f.figId,
      from: f.from,
      to: f.to,
    }));

  const figures: FigureDialect[] = figItems
    .filter((f) => live(f.defId) && f.figId !== null)
    .map((f, idx) => ({
      figId: f.figId as string,
      caption: f.caption,
      number: idx + 1,
      from: f.from,
      to: f.to,
    }));

  // —— 脚注编号：首次引用顺序（定义块内的引用不计号）——
  const labelNumbers = new Map<string, number>();
  let nextFn = 1;
  for (const r of refItems) {
    if (r.defId !== null) continue;
    if (!defLabels.has(r.label)) continue;
    if (!labelNumbers.has(r.label)) labelNumbers.set(r.label, nextFn++);
  }
  // 清单只收「内核能看见的定义」：顶层定义行（未被引用也在），或引用块/列表项内已被
  // 引用（comrak 才建 FootnoteDefinition 块）的定义。
  const countedLabels = new Set<string>();
  for (const d of defItems) {
    if (d.topLevel || liveIds.has(d.defId)) countedLabels.add(d.label);
  }
  const footnotes: FootnoteDialect[] = [...countedLabels]
    .sort(compareLabels)
    .map((label) => {
      const blk = [...defBlocks.values()].find((d) => d.label === label);
      return {
        label,
        number: labelNumbers.get(label) ?? null,
        from: blk?.from ?? 0,
        to: blk?.to ?? 0,
        bodyFrom: blk?.bodyFrom ?? 0,
        bodyTo: blk?.bodyTo ?? 0,
        quoteDepth: blk?.quoteDepth ?? 0,
        indent: blk?.indent ?? 0,
      };
    });

  // 脚注引用（渲染层放上标标记）：定义块内引用不计号、无定义的引用不识别（与内核同口径）
  const footnoteRefs: FootnoteRefDialect[] = refItems
    .filter((r) => r.defId === null && defLabels.has(r.label))
    .map((r) => ({
      label: r.label,
      number: labelNumbers.get(r.label) ?? null,
      from: r.from,
      to: r.to,
    }));

  // —— 交叉引用解析（重复 ID 取首个——与内核 or_insert 同口径）——
  const figMap = new Map<string, FigureDialect>();
  for (const f of figures) if (!figMap.has(f.figId)) figMap.set(f.figId, f);
  const tblMap = new Map<string, TableDialect>();
  for (const t of tables) if (!tblMap.has(t.tblId)) tblMap.set(t.tblId, t);
  const secMap = new Map<string, HeadingDialect>();
  for (const h of headings) if (h.secId && !secMap.has(h.secId)) secMap.set(h.secId, h);

  const crossrefs: CrossrefDialect[] = xrefItems
    .filter((x) => live(x.defId))
    .map((r) => {
      const hit =
        r.kind === "fig"
          ? figMap.get(r.targetId)
          : r.kind === "tbl"
            ? tblMap.get(r.targetId)
            : secMap.get(r.targetId);
      if (!hit)
        return {
          kind: r.kind,
          targetId: r.targetId,
          numberLabel: null,
          dangling: true,
          from: r.from,
          to: r.to,
        };
      const numberLabel =
        r.kind === "fig"
          ? `图 ${(hit as FigureDialect).number}`
          : r.kind === "tbl"
            ? `表 ${(hit as TableDialect).number}`
            : (hit as HeadingDialect).number; // `{-}` 目标为 null、非悬空
      return {
        kind: r.kind,
        targetId: r.targetId,
        numberLabel,
        dangling: false,
        from: r.from,
        to: r.to,
      };
    });

  return {
    headings,
    images,
    figures,
    tables,
    tableBlocks,
    callouts,
    footnotes,
    footnoteRefs,
    crossrefs,
    frontmatter,
    frontmatterUnclosed,
  };
}

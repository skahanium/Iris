// M3 S1 方言语义镜像（AGENTS 铁律 6）：与 `crates/iris-core/src/parser.rs` 的
// DialectDoc 对拍同一份 `tests/corpus/m3-dialect-structure.json`（编号/锚点/
// callout/脚注/交叉引用语义）。本模块是纯函数，不依赖 CM6；S3/S4 的装饰层
// 消费这里的识别结果。
//
// 边界（语料同此边界）：行级实现只覆盖 ATX 标题；Setext 标题不参与本模块的
// 编号与锚点识别（Rust 侧支持，语料不测；装饰层若需覆盖再扩展）。
// 围栏代码整段跳过；行内代码先剥离再扫引用/脚注/图题注。

export interface HeadingDialect {
  text: string;
  level: number;
  secId: string | null;
  unnumbered: boolean;
  number: string | null;
}

export interface FigureDialect {
  figId: string;
  caption: string;
  number: number;
}

export interface TableDialect {
  tblId: string;
  caption: string;
  number: number;
}

export interface CalloutDialect {
  type: string;
  title: string | null;
  known: boolean;
}

export interface FootnoteDialect {
  label: string;
  number: number | null;
}

export interface CrossrefDialect {
  kind: "fig" | "tbl" | "sec";
  targetId: string;
  numberLabel: string | null;
  dangling: boolean;
}

export interface DialectStructure {
  headings: HeadingDialect[];
  figures: FigureDialect[];
  tables: TableDialect[];
  callouts: CalloutDialect[];
  footnotes: FootnoteDialect[];
  crossrefs: CrossrefDialect[];
}

/** spec §2.7 callout 封闭类型清单（v0.32）。 */
export const CALLOUT_TYPES = ["note", "tip", "important", "warning", "caution", "quote"] as const;

const ID_TOKEN = /\^[a-z0-9]{5}$/;
const SEC_ID = /^#sec:([A-Za-z0-9_-]+)$/;
const TBL_ID = /^#tbl:([A-Za-z0-9_-]+)$/;

function splitTrailingAttrs(s: string): { before: string; inner: string | null } {
  const trimmed = s.replace(/[\s]+$/, "");
  const open = trimmed.lastIndexOf("{");
  if (!trimmed.endsWith("}") || open < 0) return { before: trimmed, inner: null };
  if (open > 0 && !/[\s\n]/.test(trimmed[open - 1])) return { before: trimmed, inner: null };
  const inner = trimmed.slice(open + 1, -1);
  if (/[{}\n]/.test(inner)) return { before: trimmed, inner: null };
  return { before: trimmed.slice(0, open).replace(/[\s]+$/, ""), inner };
}

function stripTrailingBlockId(s: string): string {
  const trimmed = s.replace(/[\s]+$/, "");
  const idm = trimmed.match(/^(.*\s)(\^[a-z0-9]{5})$/);
  if (idm && ID_TOKEN.test(idm[2])) return idm[1].replace(/[\s]+$/, "");
  return trimmed;
}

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

function headingPlainText(content: string): string {
  // content 已不含 `#` 级别前缀（ATX 正则切出）；只剥块 ID 与属性块
  // （双向顺序），不得再剥 `#`——标题本身以 `#` 开头时必须保留。
  const noId = stripTrailingBlockId(content);
  const { before } = splitTrailingAttrs(noId);
  return stripTrailingBlockId(before).trim();
}

function stripInlineCode(line: string): string {
  return line.replace(/`[^`]*`/g, " ");
}

/** 省略前导零分量（spec v0.33）：自 H2/H3 起笔首节为 1 而非 0.1。 */
function formatNumber(counters: number[], level: number): string {
  const slice = counters.slice(0, level);
  const start = slice.findIndex((c) => c !== 0);
  return slice.slice(start < 0 ? 0 : start).join(".");
}

export function analyzeDialect(source: string): DialectStructure {
  const lines = source.split("\n");
  // 剥 frontmatter（spec §2.5 定界；无闭合则整篇按正文——与内核一致）
  let begin = 0;
  if (lines[0]?.trimEnd() === "---") {
    for (let i = 1; i < lines.length; i++) {
      const t = lines[i].trimEnd();
      if (t === "---" || t === "...") {
        begin = i + 1;
        break;
      }
    }
    if (begin === 1 && !lines.slice(1).some((l) => ["---", "..."].includes(l.trimEnd()))) {
      begin = 0; // 未闭合：整篇按正文
    }
  }

  const headings: HeadingDialect[] = [];
  const figures: FigureDialect[] = [];
  const tables: TableDialect[] = [];
  const callouts: CalloutDialect[] = [];
  const crossrefs: CrossrefDialect[] = [];
  const refLabels: string[] = [];
  const defLabels = new Set<string>();

  const counters = [0, 0, 0];
  let inFence = false;
  let fenceMark = "";

  for (let i = begin; i < lines.length; i++) {
    const rawLine = lines[i];
    const fence = rawLine.match(/^\s*(```|~~~)/);
    if (fence) {
      if (!inFence) {
        inFence = true;
        fenceMark = fence[1];
      } else if (fence[1] === fenceMark) {
        inFence = false;
      }
      continue;
    }
    if (inFence) continue;

    // 脚注定义行：记 label；定义内的脚注引用不计号（脚注套脚注不做，
    // 与内核同口径），但定义行上的图题注/交叉引用照常识别。
    const def = rawLine.match(/^\s*\[\^([^\]]+)\]:/);
    const isDef = def !== null;
    if (def) defLabels.add(def[1]);

    const line = stripInlineCode(rawLine);

    // ATX 标题
    const h = line.match(/^(#{1,6})[ \t]+(.*?)[ \t]*$/);
    if (h) {
      const level = h[1].length;
      const content = h[2];
      const noId = stripTrailingBlockId(content);
      const { before, inner } = splitTrailingAttrs(noId);
      const { unnumbered, secId } = inner ? parseSecAttrs(inner) : { unnumbered: false, secId: null };
      let number: string | null = null;
      if (!unnumbered && level <= 3) {
        counters[level - 1] += 1;
        for (let k = level; k < 3; k++) counters[k] = 0;
        number = formatNumber(counters, level);
      }
      headings.push({
        text: headingPlainText(content),
        level,
        secId,
        unnumbered,
        number,
      });
      void before;
      continue;
    }

    // 表题注：`Table: … {#tbl:id}` 且下一非空行为表格
    const tc = line.trim().match(/^Table:(.*)$/);
    if (tc) {
      const { before, inner } = splitTrailingAttrs(tc[1]);
      let tblId: string | null = null;
      if (inner) {
        for (const tok of inner.split(/\s+/)) {
          const m = tok.match(TBL_ID);
          if (m) tblId = m[1];
        }
      }
      const caption = before.trim();
      let j = i + 1;
      while (j < lines.length && lines[j].trim() === "") j++;
      const next = lines[j] ?? "";
      const nextIsTable =
        next.trimStart().startsWith("|") || /^\s*<table/i.test(next);
      if (tblId && caption && nextIsTable) {
        tables.push({ tblId, caption, number: tables.length + 1 });
      }
    }

    // callout：`> [!type] 标题`（引用块首行；`>` 后任意空白）
    const co = line.match(/^\s*>\s*\[!([a-z0-9]+)\]([^\n]*)$/);
    if (co) {
      const title = co[2].trim();
      callouts.push({
        type: co[1],
        title: title === "" ? null : title,
        known: (CALLOUT_TYPES as readonly string[]).includes(co[1]),
      });
    }

    // 图题注：`![alt](src){#fig:id}`
    const imgRe = /!\[([^\]]*)\]\(([^)]*)\)\s*\{#fig:([A-Za-z0-9_-]+)\}/g;
    let m: RegExpExecArray | null;
    while ((m = imgRe.exec(line)) !== null) {
      figures.push({ figId: m[3], caption: m[1].trim(), number: figures.length + 1 });
    }

    // 交叉引用
    const xrRe = /\[@(fig|tbl|sec):([A-Za-z0-9_-]+)\]/g;
    while ((m = xrRe.exec(line)) !== null) {
      crossrefs.push({
        kind: m[1] as "fig" | "tbl" | "sec",
        targetId: m[2],
        numberLabel: null,
        dangling: false,
      });
    }

    // 脚注引用（定义行不计号——脚注套脚注不做，与内核同口径）
    if (!isDef) {
      const fnRe = /\[\^([^\]]+)\](?!:)/g;
      while ((m = fnRe.exec(line)) !== null) {
        refLabels.push(m[1]);
      }
    }
  }

  // 脚注编号：首次引用顺序，重复同号
  const labelNumbers = new Map<string, number>();
  let nextFn = 1;
  for (const label of refLabels) {
    if (!labelNumbers.has(label)) labelNumbers.set(label, nextFn++);
  }
  const footnotes: FootnoteDialect[] = [
    ...new Set([...defLabels, ...labelNumbers.keys()]),
  ]
    .sort()
    .map((label) => ({ label, number: labelNumbers.get(label) ?? null }));

  // 交叉引用解析（重复 ID 取首个——与内核 or_insert 同口径）
  const figMap = new Map<string, FigureDialect>();
  for (const f of figures) if (!figMap.has(f.figId)) figMap.set(f.figId, f);
  const tblMap = new Map<string, TableDialect>();
  for (const t of tables) if (!tblMap.has(t.tblId)) tblMap.set(t.tblId, t);
  const secMap = new Map<string, HeadingDialect>();
  for (const h of headings) if (h.secId && !secMap.has(h.secId)) secMap.set(h.secId, h);
  for (const r of crossrefs) {
    const hit =
      r.kind === "fig" ? figMap.get(r.targetId) : r.kind === "tbl" ? tblMap.get(r.targetId) : secMap.get(r.targetId);
    if (!hit) {
      r.dangling = true;
      r.numberLabel = null;
    } else if (r.kind === "fig") {
      r.numberLabel = `图 ${(hit as FigureDialect).number}`;
    } else if (r.kind === "tbl") {
      r.numberLabel = `表 ${(hit as TableDialect).number}`;
    } else {
      r.numberLabel = (hit as HeadingDialect).number; // `{-}` 目标为 null、非悬空
    }
  }

  return { headings, figures, tables, callouts, footnotes, crossrefs };
}

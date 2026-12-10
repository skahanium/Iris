#!/usr/bin/env node
// 生成性能基线 vault（v0.11.7 重写）。
//
// 用法：node scripts/gen-vault.mjs [输出目录] [--notes N] [--long N] [--long-chars N]
//   缺省 2000 篇（spec §4.1「2k 笔记」口径），其中 10 篇 3 万字长文。
//
// **为什么重写**：v0.11.6 及之前的版本只生成「标题 + 重复段落」——零 frontmatter、
// 零链接、零块 ID、零表格、零公式、零 mermaid。于是链接解析（resolver）、属性
// （properties）、块身份（parser 的 ID 落点）三条最贵的路径从未进过任何 perf 夹具，
// 而 spec §4.1 的输入延迟预算写的却是「3 万字、含公式表格」。本脚本按真实文献库
// 的形状生成，两侧口径才对得上。
//
// 形状（每篇）：
//   - frontmatter：8 个属性，含 note_ref（related）与 note_refs（refs）
//   - 正文链接：5–8 条，指向库内真实文档；含块引用 `#^id` 与 `{.embed}`；每 10 篇 1 条悬空
//   - 块 ID：每篇 1 个定义（5 位小写字母数字，库内唯一）+ 若干引用
//   - GFM 表格（单元格含 `$…$`）、行内公式、块级公式
//   - 每 3 篇 1 个 callout、每 4 篇 1 个脚注、每 25 篇 1 个 mermaid 围栏
//
// 确定性：全部由下标推导，无随机数——两次生成的 vault 逐字节相同，基线才可比。
// 链接目标用「库内真实存在的路径」，让反链/改链走命中路径而非空表。

import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";

// ── 参数 ──────────────────────────────────────────────────────────────────
const argv = process.argv.slice(2);
let out = "/tmp/iris-perf-vault";
let NOTES = 2000;
let LONG_DOCS = 10;
let LONG_CHARS = 30000;
/**
 * 链接密度档位。
 *
 * 链接数是索引体积与链接解析成本的主导项（`links` 表每行存 `raw` + `snapshot` 两份，
 * 另有 3 个索引），所以密度必须是一个**显式参数**而不是写死在语料里：
 *   sparse（缺省）—— 对齐真实语料。`dogfood/m3` 实测 0.23 链接/KB 均值、0.71 最密。
 *   dense          —— 约 3 链接/KB，测敏感度用；不冒充现实。
 * 预算（索引体积 < 文本 ×3）应按 sparse 判，dense 只用来看趋势。
 */
let LINKS = "sparse";
for (let i = 0; i < argv.length; i += 1) {
  const a = argv[i];
  if (a === "--notes") NOTES = Number.parseInt(argv[++i], 10);
  else if (a === "--long") LONG_DOCS = Number.parseInt(argv[++i], 10);
  else if (a === "--long-chars") LONG_CHARS = Number.parseInt(argv[++i], 10);
  else if (a === "--links") LINKS = argv[++i];
  else if (!a.startsWith("--")) out = a;
  else {
    console.error(`未知参数：${a}`);
    process.exit(2);
  }
}
if (LINKS !== "sparse" && LINKS !== "dense") {
  console.error("--links 只接受 sparse | dense");
  process.exit(2);
}
if (!Number.isFinite(NOTES) || NOTES < 2) {
  console.error("--notes 至少为 2（链接需要目标）");
  process.exit(2);
}
LONG_DOCS = Math.min(LONG_DOCS, NOTES);

mkdirSync(out, { recursive: true });

// ── 确定性工具 ────────────────────────────────────────────────────────────
const ALNUM = "0123456789abcdefghijklmnopqrstuvwxyz";

/** 块 ID：恰 5 位小写字母数字（`parser.rs::valid_id_token` 与 `blockIds.ts::ID_RE` 同口径）。 */
function blockId(n) {
  let x = n;
  let s = "";
  for (let i = 0; i < 5; i += 1) {
    s = ALNUM[x % 36] + s;
    x = Math.floor(x / 36);
  }
  return s;
}

/**
 * 库内唯一的 ID 槽位。
 *
 * 步长 128 保证跨篇不撞：两篇的槽位相等需 `|i - i'| * 128 == |k - k'|`，而 k 恒小于
 * 128，所以只有同一篇同一节才相等（早期用 31 步长时，篇 i 的第 0 节会与篇 i-1 的
 * 第 31 节撞号——长文有 40+ 节，那是一个真实的重复 ID）。
 * 导语占 k=127，节占 k=0..126。
 */
const ID_STRIDE = 128;
const ID_INTRO = 127;
const idOf = (i, k) => blockId(i * ID_STRIDE + k);

/** 库内相对路径（下标 → 路径），与写入循环同源，保证链接目标真实存在。 */
function relPathOf(i) {
  const dir = i < LONG_DOCS ? "长文" : `分类${String(i % 20).padStart(2, "0")}/${i % 3}`;
  return `${dir}/note-${String(i).padStart(4, "0")}.md`;
}

/** 伪随机但确定的「另一个下标」：用互质步长遍历，避免自环与成团。 */
function other(i, salt, span) {
  const n = Math.max(1, Math.min(span, NOTES));
  let j = (i * 7 + salt * 13 + 5) % n;
  if (j === i) j = (j + 1) % n;
  return j;
}

/**
 * 从源文档所在目录到目标文档的相对路径。
 *
 * `resolver.rs::resolve_relative_path` 先弹出源文件名留下目录，再逐段走目标路径
 * （`..` 回退一层），所以链接必须相对**源文档目录**而非 vault 根。v0.11.7 的第一版
 * 写成根相对，200 篇语料实测 5065/5265 条链接被判 `dangling`——正是这一条。
 */
function relativeLink(fromRel, toRel) {
  const fromDir = fromRel.split("/").slice(0, -1);
  const toParts = toRel.split("/");
  let common = 0;
  while (common < fromDir.length && common < toParts.length - 1 && fromDir[common] === toParts[common]) {
    common += 1;
  }
  const ups = fromDir.length - common;
  return [...Array(ups).fill(".."), ...toParts.slice(common)].join("/");
}

// ── 正文片段 ──────────────────────────────────────────────────────────────
const TOPICS = ["文献", "实验", "会议", "review", "draft", "notes", "读书", "idea"];
const STATUS = ["待读", "在读", "已读"];

const PARA =
  "本篇梳理该方向的关键结论与证据链，中英混合 mixed content with emoji \u{1f600}。" +
  "关键句：把文件夹当数据库使用。Keyword: local-first, plain-text, block-addressable。";

const TABLE = [
  "| 设计 | 每头 K/V | 复杂度 |",
  "|---|---|---|",
  "| MHA | 各头独立 | $O(n^2 d)$ |",
  "| MQA | 全部共享 | $O(n^2 d)$ |",
  "| GQA | 组内共享 | $O(n^2 d)$ |",
  "",
].join("\n");

const MERMAID = ["```mermaid", "flowchart LR", "  A[输入] --> B[编码] --> C[输出]", "```", ""].join(
  "\n",
);

/**
 * 一节内容：标题 + **一段**含内联链接的正文 + 可选富元素。
 *
 * 链接内联在正文里（真实写作形态），不是一行一条——v0.11.7 第一版一行一条，
 * 2KB 的短文因此产生 25 个块（12 块/KB），而真实 dogfood 是 3.84–9.56 块/KB；
 * 索引体积比被推到 4.40×（预算 3.0×）。内联后回到真实密度。
 */
function section(i, k, links, rich) {
  const parts = [`## ${TOPICS[(i + k) % TOPICS.length]} 小节 ${k} {#sec:${idOf(i, k)}}`, ""];
  // 正文段落：内联链接 + 行内公式，块 ID 必须是行尾最后一个 token。
  parts.push(`${PARA}${links.inline}行内公式 $\\sqrt{d_k}$ 与注意力权重 $O(n^2 d)$。  ^${idOf(i, k)}`, "");
  // 嵌入必须独占段落（parser.rs:358 的 standalone 判据）。
  for (const e of links.embeds) parts.push(e, "");
  if (rich.table) parts.push(TABLE);
  if (rich.math) {
    parts.push("$$", "\\mathrm{Attention}(Q,K,V)=\\mathrm{softmax}\\left(\\frac{QK^{T}}{\\sqrt{d_k}}\\right)V", "$$", "");
  }
  if (rich.callout) {
    parts.push("> [!note] 交叉引用", `> 本节与 [@sec:${idOf(i, k)}] 同源，见上。`, "");
  }
  if (rich.footnote) {
    parts.push(`正文带脚注[^fn${i}_${k}]。`, "");
  }
  if (rich.mermaid) parts.push(MERMAID);
  return parts.join("\n");
}

/**
 * 本节的链接：内联部分（普通链接 + 块引用 + 悬空）与独占段落的嵌入。
 *
 * 密度由 `--links` 档位决定（见参数段）。块引用的目标 ID 必须在目标文档里真实存在：
 * 短文只有导语（ID_INTRO）与第 0 节，所以只在两者间取——早期按 `n % 3` 取到第 1 节，
 * 实测 3540 条块引用全部 dangling。
 */
function linkLines(i, k) {
  const span = Math.min(NOTES, 2000);
  const from = relPathOf(i);
  const at = (n) => {
    const t = other(i, k * 5 + n, span);
    const slot = n % 2 === 0 ? ID_INTRO : 0;
    return { target: relativeLink(from, relPathOf(t)), tid: idOf(t, slot) };
  };
  const dense = LINKS === "dense";
  // sparse：每 3 节 1 条文档链接、每 6 节 1 条块引用；dense：每节都带。
  const wantDoc = dense || (i + k) % 3 === 0;
  const wantBlock = dense ? (i + k) % 2 === 0 : (i + k) % 6 === 0;
  const wantEmbed = dense ? (i + k) % 4 === 0 : (i + k) % 8 === 0;
  const wantBlockEmbed = dense ? (i + k) % 8 === 0 : (i + k) % 16 === 0;

  let inline = "";
  if (wantDoc) inline += `参见 [相邻条目](${at(0).target})。`;
  if (wantBlock) {
    const b = at(1);
    inline += `块引用 [第 1 块](${b.target}#^${b.tid})。`;
  }
  // 每 10 篇 1 条悬空链接：让 dangling 判定路径也被覆盖（resolver 的悬空分支）。
  if (i % 10 === 0 && k === 0) {
    inline += `悬空引用 [不存在](${relativeLink(from, "分类99/9/note-9999.md")})。`;
  }
  const embeds = [];
  if (wantEmbed) embeds.push(`[摘录 ${k}](${at(2).target}){.embed}`);
  if (wantBlockEmbed) {
    const e = at(3);
    embeds.push(`[块摘录 ${k}](${e.target}#^${e.tid}){.embed}`);
  }
  return { inline, embeds };
}

function frontmatter(i) {
  const lines = [
    "---",
    "type: source",
    `title: 文献 ${i}`,
    `year: 20${String(i % 100).padStart(2, "0")}`,
    `rating: ${i % 6}`,
    `status: ${STATUS[i % 3]}`,
    `tags: [t${i % 10}, t${i % 7}]`,
  ];
  // 每 5 篇 1 篇持有 note_ref / note_refs（与 view_perf.rs 的语料同密度）。
  if (i % 5 === 0) {
    lines.push(`related: ${relPathOf(other(i, 1, Math.min(NOTES, 2000)))}`);
    const a = relPathOf(other(i, 2, Math.min(NOTES, 2000)));
    const b = relPathOf(other(i, 3, Math.min(NOTES, 2000)));
    lines.push(i % 10 === 0 ? `refs: ["${a}", "${b}"]` : `refs: ["${a}"]`);
  }
  lines.push("---", "");
  return lines.join("\n");
}

function noteBody(i, long) {
  const parts = [frontmatter(i), `# ${TOPICS[i % TOPICS.length]}-${i}`, ""];
  // 导语：正文 + 自引用内联，块 ID 在行尾。块 ID 每篇都有（块引用的目标），自引用
  // 链接按密度档位稀疏出现。
  const selfRef =
    LINKS === "dense" || i % 2 === 0
      ? `自引用 [本块](#^${idOf(i, ID_INTRO)})。`
      : "";
  parts.push(`${PARA}本篇 ID 为 ^${idOf(i, ID_INTRO)}。${selfRef}  ^${idOf(i, ID_INTRO)}`, "");

  const rich0 = {
    table: i % 2 === 0,
    math: i % 2 === 0,
    callout: i % 3 === 0,
    footnote: i % 4 === 0,
    mermaid: i % 25 === 0,
  };
  parts.push(section(i, 0, linkLines(i, 0), rich0));

  if (!long) {
    // 短文只带 1 节：真实 2–3KB 的笔记不会分两节。
    // 表格/公式/callout/脚注按上面的模数稀疏出现，整体块密度回到真实区间。
  } else {
    // 长文：重复富元素节直到 LONG_CHARS。节内容随 k 变化，链接与 ID 都不重复。
    // k 必须留在 ID_INTRO 之下——越过就会与导语的 ID 撞号（见 idOf 的步长说明）。
    let k = 1;
    let size = parts.join("\n").length;
    while (size < LONG_CHARS && k < ID_INTRO) {
      const rich = {
        table: k % 2 === 0,
        math: k % 3 === 0,
        callout: k % 4 === 0,
        footnote: k % 5 === 0,
        mermaid: k % 20 === 0,
      };
      const sec = section(i, k, linkLines(i, k), rich);
      parts.push(sec);
      size += sec.length;
      k += 1;
    }
    if (size < LONG_CHARS) {
      console.error(
        `警告：长文 ${i} 在 k=${k} 处触及 ID 槽位上限（${ID_INTRO}），` +
          `实际 ${size} 字 < 目标 ${LONG_CHARS} 字；调大 --long-chars 的同时需调大 ID_STRIDE`,
      );
    }
  }

  // 脚注定义放在文末（comrak 的脚注定义可后置）。
  const defs = [];
  for (let k = 0; k < (long ? 40 : 2); k += 1) {
    if (long || k === 0) {
      if (long ? k % 5 === 0 : i % 4 === 0) {
        defs.push(`[^fn${i}_${k}]: 第 ${k} 节的补充说明，编号按首次引用顺序。`);
      }
    }
  }
  if (defs.length) parts.push("", ...defs, "");

  return parts.join("\n");
}

// ── 注册表 ────────────────────────────────────────────────────────────────
// 与 `crates/iris-core/tests/view_perf.rs` 的 REGISTRY 同口径：属性类型决定
// properties 索引的 type 列，note_ref / note_refs 决定 note_ref_links 表的入链。
const REGISTRY = `dialect: 1
types:
  source:
    properties:
      title: { type: text, label: 标题 }
      year: { type: number, label: 年份 }
      rating: { type: number, label: 评分 }
      status: { type: select, label: 状态, options: [待读, 在读, 已读] }
      tags: { type: multi_select, label: 标签 }
      related: { type: note_ref, label: 关联 }
      refs: { type: note_refs, label: 引用 }
plugins:
  enabled: []
`;
writeFileSync(join(out, "iris.yaml"), REGISTRY, "utf-8");

// ── 写入 ──────────────────────────────────────────────────────────────────
const stats = { notes: 0, long: 0, links: 0, blockIds: 0, tables: 0, math: 0, mermaid: 0, callouts: 0, footnotes: 0, dangling: 0, bytes: 0 };

for (let i = 0; i < NOTES; i += 1) {
  const rel = relPathOf(i);
  const abs = join(out, rel);
  mkdirSync(join(abs, ".."), { recursive: true });
  const long = i < LONG_DOCS;
  const text = noteBody(i, long);
  writeFileSync(abs, text, "utf-8");

  stats.notes += 1;
  if (long) stats.long += 1;
  stats.bytes += Buffer.byteLength(text, "utf-8");
  stats.links += (text.match(/\]\([^)]+\.md/g) ?? []).length;
  stats.blockIds += (text.match(/ \^[0-9a-z]{5}$/gm) ?? []).length;
  stats.tables += (text.match(/^\| 设计 \|/gm) ?? []).length;
  stats.math += (text.match(/\$/g) ?? []).length;
  stats.mermaid += (text.match(/^```mermaid$/gm) ?? []).length;
  stats.callouts += (text.match(/^> \[!/gm) ?? []).length;
  stats.footnotes += (text.match(/\[\^fn/g) ?? []).length;
  stats.dangling += (text.match(/note-9999\.md/g) ?? []).length;
}

console.log(`已生成 ${stats.notes} 篇到 ${out}`);
console.log(`  长文 ${stats.long} 篇（各约 ${LONG_CHARS} 字）`);
console.log(`  总字节 ${stats.bytes}`);
console.log(`  正文链接 ${stats.links}（含悬空 ${stats.dangling}）`);
console.log(`  块 ID 定义 ${stats.blockIds}`);
console.log(`  表格 ${stats.tables} · 公式定界符 ${stats.math} · mermaid ${stats.mermaid} · callout ${stats.callouts} · 脚注引用 ${stats.footnotes}`);

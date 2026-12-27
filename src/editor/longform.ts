import type { WalkableNode, WalkableTree } from "./structure";
import { FENCE_RENDERERS, fenceRendererFor, type FenceRendererDef } from "./fenceRenderers";
import { inlineCodeRanges } from "./dialect";

// M3 S3：长文组件（公式 / mermaid）的区间识别（编辑器装饰层共用）。
//
// 与内核语义同口径（spec §2.7）：围栏代码整体跳过（mermaid 围栏除外——
// 它本身就是要渲染的对象，但其内部对数学扫描不可见）；行内代码内的
// `$…$` 不解析（等长掩码保偏移）。行内数学定界规则：`$` 后不得为空白、
// `$` 前不得为空白、内容非空、不跨行（`$5 与 $10` 不会误判）；被未转义
// 反斜杠转义的 `\$` 是字面量。围栏闭合要求定界串完全相同（开 ``` 不被
// ```` 闭合）。
//
// 文件是真相：这里只做识别，不改任何文档字节。

export type LongformRange =
  | { kind: "math-inline"; from: number; to: number; tex: string; closed?: boolean }
  | { kind: "math-display"; from: number; to: number; tex: string; closed?: boolean }
  | { kind: "math-block"; from: number; to: number; tex: string; closed?: boolean }
  | { kind: "mermaid"; from: number; to: number; source: string }
  // M6-8G：插件围栏渲染器（`docs/plugins.md` §6）。`info` 是 trim 后的原始 info string
  // （大小写保留，交插件自行判断）；`source` 是围栏内容（去首尾空白，与 mermaid 同口径）。
  | {
      kind: "plugin-fence";
      from: number;
      to: number;
      rendererId: string;
      pluginId: string;
      info: string;
      source: string;
    };

/** 等长掩码：把 [start,end) 换成空格（保留换行），偏移不漂移。 */
function maskRange(chars: string[], start: number, end: number): void {
  for (let i = start; i < end && i < chars.length; i++) {
    if (chars[i] !== "\n") chars[i] = " ";
  }
}

/** 行首缩进列（tab 按 4 对齐；与 dialect.ts 同口径）。 */
function indentColumns(s: string): number {
  let n = 0;
  for (const ch of s) {
    if (ch === " ") n += 1;
    else if (ch === "\t") n += 4 - (n % 4);
    else break;
  }
  return n;
}

/** 该位置是否被未转义的反斜杠转义（前面连续反斜杠个数为奇数）。 */
function isEscaped(text: string, index: number): boolean {
  let backslashes = 0;
  for (let i = index - 1; i >= 0 && text[i] === "\\"; i--) backslashes += 1;
  return backslashes % 2 === 1;
}

/**
 * 是否需要跑长文扫描（`$` 公式、或任何围栏行）。没有 `$` 且没有围栏行的文档
 * 一定没有任何长文区间——门控让它免于全文多遍扫描。
 *
 * `$$` 也是一段围栏以外的块级公式（`includes("$")` 已覆盖）；反引号 / 波浪线
 * 围栏在渲染器为空时也不会产出区间，因此这里只看「有没有围栏候选」。
 */
export function hasLongformCandidates(
  text: string,
  renderers: readonly FenceRendererDef[] = FENCE_RENDERERS,
): boolean {
  if (text.includes("$")) return true;
  if (!renderers.some((r) => r.id === "mermaid" || r.owner.kind === "plugin")) return false;
  return text.includes("```") || text.includes("~~~");
}

/**
 * 识别公式 / mermaid / 插件围栏区间（按文档顺序）。
 * math-block / mermaid / plugin-fence 的 from/to 为整行区间（块级 widget 需块对齐）。
 *
 * `renderers` 是围栏渲染器注册表（spec §2.7.2）：缺省内建项。插件项只在
 * `owner.kind === "plugin"` 时产出 `plugin-fence` 区间——内建 `iris` 仍由
 * irisBlockDecor 接管，`mermaid` 维持既有的 `mermaid` 区间。
 */
export function findLongformRanges<N extends WalkableNode = WalkableNode>(
  text: string,
  parsedTree: WalkableTree<N> | null,
  renderers: readonly FenceRendererDef[] = FENCE_RENDERERS,
): LongformRange[] {
  const chars = text.split("");
  const out: LongformRange[] = [];
  // 唯一解析入口是 editor/ir.ts：本函数不再自行 parse。调用方传入同一次 parse 的树；
  // 纯 mermaid 文档也由调用方决定是否传树（B2 editorModel 总是传）。
  const tree = parsedTree;
  const paragraphs: Array<{ from: number; to: number }> = [];
  const blockquotes: Array<{ from: number; to: number }> = [];
  const listItems: Array<{ from: number; to: number }> = [];
  const codeBlocks: Array<[number, number]> = [];
  const inlineCode: Array<[number, number]> = [];
  if (tree) {
    tree.iterate({
      enter: (node) => {
        if (node.name === "Paragraph") paragraphs.push({ from: node.from, to: node.to });
        else if (node.name === "Blockquote") blockquotes.push({ from: node.from, to: node.to });
        else if (node.name === "ListItem") listItems.push({ from: node.from, to: node.to });
        else if (node.name === "InlineCode") inlineCode.push([node.from, node.to]);
        else if (
          node.name === "FencedCode" ||
          node.name === "CodeBlock" ||
          node.name === "HTMLBlock" ||
          node.name === "CommentBlock" ||
          node.name === "ProcessingInstructionBlock"
        ) {
          codeBlocks.push([node.from, node.to]);
        }
      },
    });
  }

  // —— 第一遍：围栏。mermaid / 插件渲染器收集区间并对内掩码；其余整段掩码 ——
  {
    /*
     * v0.15.0（M-12）：围栏改由语法树的 `FencedCode` 节点 + 首 / 末 `CodeMark` 定位，
     * 不再按行文本正则扫——旧实现有三处误判：
     * - 引用内围栏（`> ```mermaid`）行首是 `>`，正则扫不到 → 扫描不到渲染器；
     * - 四反引号围栏里的 ```` ```js ```` 内容行会被当成新围栏；
     * - 未闭合围栏的末行若形似围栏会被当成闭栏。
     * 树缺席（极简测试组合）时退回既有的行文本扫描。
     */
    const fences: Array<{
      from: number;
      to: number;
      contentFrom: number;
      contentTo: number;
      info: string;
      closed: boolean;
    }> = [];
    if (tree) {
      tree.iterate({
        enter: (node) => {
          if (node.name !== "FencedCode") return;
          let open: { from: number; to: number } | null = null;
          let close: { from: number; to: number } | null = null;
          let info = "";
          for (let c = node.node.firstChild; c; c = c.nextSibling) {
            if (c.name === "CodeMark") {
              if (!open) open = { from: c.from, to: c.to };
              else close = { from: c.from, to: c.to };
            } else if (c.name === "CodeInfo") {
              info = text.slice(c.from, c.to).trim();
            }
          }
          if (!open) return;
          const openLineStart = text.lastIndexOf("\n", open.from - 1) + 1;
          const openLineEnd = text.indexOf("\n", open.to);
          const contentFrom = openLineEnd < 0 ? text.length : openLineEnd + 1;
          if (close) {
            const closeLineStart = text.lastIndexOf("\n", close.from - 1) + 1;
            const closeLineEnd = text.indexOf("\n", close.to);
            fences.push({
              from: openLineStart,
              to: closeLineEnd < 0 ? text.length : closeLineEnd,
              contentFrom,
              contentTo: closeLineStart,
              info,
              closed: true,
            });
          } else {
            fences.push({
              from: openLineStart,
              to: text.length,
              contentFrom,
              contentTo: text.length,
              info,
              closed: false,
            });
          }
        },
      });
    } else {
      const lines = text.split("\n");
      let lineStart = 0;
      let open: { mark: string; from: number; contentFrom: number } | null = null;
      for (const line of lines) {
        const trimmed = line.trimStart();
        const indent = indentColumns(line.slice(0, line.length - trimmed.length));
        const fenceMark = /^(?:`{3,}|~{3,})/.exec(trimmed)?.[0];
        // A47：围栏起始缩进 < 4；≥4 是缩进代码块，不能在这里渲染成 mermaid。
        if (fenceMark && indent < 4) {
          const mark = fenceMark;
          const rawInfo = trimmed.slice(mark.length).trim();
          if (!open) {
            open = { mark, from: lineStart, contentFrom: lineStart + line.length + 1 };
            fences.push({
              from: lineStart,
              to: text.length,
              contentFrom: open.contentFrom,
              contentTo: text.length,
              info: rawInfo,
              closed: false,
            });
          } else if (
            mark[0] === open.mark[0] &&
            mark.length >= open.mark.length &&
            rawInfo === ""
          ) {
            const last = fences[fences.length - 1];
            last.to = lineStart + line.length;
            last.contentTo = lineStart;
            last.closed = true;
            open = null;
          }
        }
        lineStart += line.length + 1;
      }
    }
    for (const fence of fences) {
      // 围栏渲染器注册表（spec §2.7.2）：按 info string 分派。传原始 trim 后的 info
      // （`fenceRendererFor` 自按 caseSensitive 折大小写，调用方不得先 lower）。
      const def = fenceRendererFor(fence.info, renderers);
      if (fence.closed) {
        // 容器内围栏（`> ```mermaid`）的内容行带引用前缀，剥掉后再交给渲染器。
        const source = text
          .slice(fence.contentFrom, fence.contentTo)
          .split("\n")
          .map((l) => l.replace(/^(?:[ \t]*>[ \t]?)+/, ""))
          .join("\n")
          .trim();
        // 内建 mermaid 前缀匹配，与导出侧同口径。
        if (def?.id === "mermaid" && def.owner.kind === "host") {
          out.push({ kind: "mermaid", from: fence.from, to: fence.to, source });
        } else if (def && def.owner.kind === "plugin") {
          // M6-8G：只对插件贡献产出 plugin-fence；内建 iris 由 irisBlockDecor 接管。
          out.push({
            kind: "plugin-fence",
            from: fence.from,
            to: fence.to,
            rendererId: def.id,
            pluginId: def.owner.pluginId,
            info: fence.info,
            source,
          });
        }
      }
      // 围栏内一律对数学/行内代码扫描不可见（未闭合围栏按源码处理）
      maskRange(chars, fence.from, fence.to);
    }
  }

  // 代码块（围栏 / 缩进）对数学扫描不可见；用 GFM 树的真实 CodeBlock 区间，
  // 不再用“4 空格”启发式（缩进代码不能打断段落，见 v0.11.23 复审）。
  for (const [from, to] of codeBlocks) maskRange(chars, from, to);

  // A40：行内代码掩码取 GFM 树的 InlineCode 区间——块边界由树决定（标题 / 列表 /
  // 引用不会互配）；树缺席时退回 dialect 的全文状态机（测试夹具路径）。
  if (tree) {
    for (const [from, to] of inlineCode) maskRange(chars, from, to);
  } else {
    for (const [from, to] of inlineCodeRanges(chars.join(""))) maskRange(chars, from, to);
  }

  let unclosedMath: LongformRange | null = null;
  // —— 第二遍：块级/行内展示公式（掩码文本上定位，回原文取 tex）——
  const masked1 = chars.join("");
  {
    const lines = masked1.split("\n");
    let lineStart = 0;
    let open: { from: number; contentFrom: number } | null = null;
    for (let idx = 0; idx < lines.length; idx += 1) {
      const line = lines[idx];
      const rawLine = text.slice(lineStart, lineStart + line.length);
      const trimmed = line.trim();
      const lead = line.length - line.trimStart().length;
      const indent = indentColumns(line.slice(0, lead));
      if (open) {
        // comrak 的闭合 fence：单独一行 `$$`（缩进 ≤3、其后只有空白）。
        if (indent <= 3 && trimmed === "$$") {
          const to = lineStart + line.length;
          const contentTo = lineStart + line.lastIndexOf("$$");
          out.push({
            kind: "math-block",
            from: open.from,
            to,
            tex: text.slice(open.contentFrom, contentTo).trim(),
          });
          maskRange(chars, open.from, to);
          open = null;
        }
        lineStart += line.length + 1;
        continue;
      }
      if (indent <= 3 && trimmed.startsWith("$$")) {
        const inner = trimmed.slice(2, -2);
        const singleLine =
          trimmed.length > 4 &&
          trimmed.endsWith("$$") &&
          trimmed[2] !== "$" &&
          trimmed[trimmed.length - 3] !== "$" &&
          !inner.includes("$$");
        const fence = trimmed === "$$";
        if (singleLine) {
          // v0.11.23 A3：用 GFM 树的真实 Paragraph 边界判断「独占一个段落」
          // （可带行尾 `^id`）。启发式的前后行正则无法表达 Setext/分隔线/
          // lazy continuation，复审用 593 个上下文组合抓到了 70 个回归。
          const contentFrom = lineStart + lead;
          const lineTo = lineStart + rawLine.trimEnd().length;
          const para = paragraphs.find((p) => p.from === contentFrom && p.to >= lineTo);
          const rest = para ? text.slice(lineTo, para.to).trim() : null;
          const isFootnoteDef = (lineText: string): boolean =>
            /^ {0,3}\[\^[^\]]+\]:/.test(lineText);
          const prevIsFootnote = idx > 0 && isFootnoteDef(lines[idx - 1]);
          const restIsFootnote = rest !== null && isFootnoteDef(rest);
          const standalone =
            para !== undefined &&
            !prevIsFootnote &&
            (rest === "" || /^\^[a-z0-9]{5}$/.test(rest ?? "") || restIsFootnote);
          if (standalone) {
            // 无 trailer 时内核 Math 含尾随空白；有 trailer 时到内容末。
            const to = rest === "" || restIsFootnote ? lineStart + rawLine.length : lineTo;
            out.push({
              kind: "math-block",
              from: contentFrom,
              to,
              tex: text.slice(lineStart + line.indexOf("$$") + 2, lineStart + line.lastIndexOf("$$")).trim(),
            });
            maskRange(chars, contentFrom, to);
          }
        } else if (fence) {
          open = {
            // 缩进 fence 的块起点跟内核一致取首非空字符，而不是行首。
            from: lineStart + lead,
            contentFrom: lineStart + line.indexOf("$$") + 2,
          };
        }
      }
      lineStart += line.length + 1;
    }
    if (open) {
      // 未闭合块级公式：按源码处理（A39：IR 发 closed:false 的 Math，装饰层跳过它）。
      // 候选延后加：若已被段落级块（列表 / 引用）覆盖则不重复。
      maskRange(chars, open.from, text.length);
      const to = text.trimEnd().length;
      if (to > open.from) {
        unclosedMath = {
          kind: "math-block",
          from: open.from,
          to,
          tex: text.slice(open.contentFrom, to).trim(),
          closed: false,
        };
      }
    }
  }

  // A39 / A41 复检：容器（引用块 / 列表项）内**整行 `$$`** 的块级公式，含未闭合与跨块形态。
  // comrak 实测口径（150 例双侧对拍）：
  // - 整行 `$$`（去容器前缀后 trim 恰为 `$$`）开块，`$$x` / `$$ x` 不开块；
  // - 其后**带容器前缀**的整行 `$$` 闭合——闭合行可以在后面的兄弟块里，也可以落在
  //   math 起点之后才开的围栏里（math 块把围栏当内容）；
  // - 未闭合时：其后各行都带容器前缀 → 跨到容器内容末；出现无前缀（lazy 续行）→ 只到该行末；
  // - 开块行若落在掩码区（围栏 / 缩进代码 / 行内代码）内则不算——旧实现按裸文本扫，会在
  //   `> ```\n> $$\n> ``` ` 这类引用块围栏里误报一个 closed:false 的 Math。
  for (const p of paragraphs) {
    const quotes = blockquotes.filter((q) => q.from <= p.from && p.to <= q.to);
    const items = listItems.filter((li) => li.from <= p.from && p.to <= li.to);
    if (quotes.length === 0 && items.length === 0) continue;
    const needQuote = quotes.length > 0;
    const needList = items.length > 0;
    const containerEnd = Math.min(...quotes.map((q) => q.to), ...items.map((li) => li.to));
    const lineInfo = (ls: number, raw: string, isFirst: boolean) => {
      const inContainer =
        isFirst ||
        ((!needQuote || /^[ \t]*>/.test(raw)) && (!needList || /^[ \t]+/.test(raw)));
      const stripped = needQuote ? raw.replace(/^(?:[ \t]*>[ \t]?)+/, "") : raw;
      return { inContainer, content: stripped.trim(), dollar: ls + raw.indexOf("$$") };
    };
    const lines: Array<{ start: number; end: number; raw: string; inContainer: boolean; content: string; dollar: number }> = [];
    let ls = p.from;
    for (const [i, raw] of text.slice(p.from, p.to).split("\n").entries()) {
      lines.push({ start: ls, end: ls + raw.length, raw, ...lineInfo(ls, raw, i === 0) });
      ls += raw.length + 1;
    }
    for (let i = 0; i < lines.length; i += 1) {
      const open = lines[i];
      if (!open.inContainer || open.content !== "$$") continue;
      const from = open.dollar;
      if (from < 0 || chars[from] !== "$" || chars[from + 1] !== "$") continue;
      if (out.some((r) => r.from <= from && from < r.to)) continue;
      // 闭合行：从开块行之后一直扫到容器末（跨段落 / 跨围栏都算内容）。
      let closeStart = -1;
      let closeEnd = -1;
      let closeDollar = -1;
      let allIn = true;
      // 未闭合时跨到「最后一个有内容的容器行」——尾随的空引用行（`> `）不算内容
      // （comrak：`> x\n> $$\n> y\n> \n` 的 Math 到 `y` 行末，不是容器末）。
      let lastContentEnd = open.end;
      let cursor = open.end + 1;
      while (cursor <= containerEnd) {
        const nl = text.indexOf("\n", cursor);
        const end = nl < 0 || nl > containerEnd ? containerEnd : nl;
        const raw = text.slice(cursor, end);
        const info = lineInfo(cursor, raw, false);
        if (!info.inContainer) allIn = false;
        else if (closeStart < 0 && info.content === "$$") {
          closeStart = cursor;
          closeEnd = end;
          closeDollar = info.dollar;
        } else if (info.content !== "") {
          lastContentEnd = end;
        }
        cursor = end + 1;
      }
      let to: number;
      let innerTo: number;
      const closed = closeStart >= 0;
      if (closed) {
        to = closeEnd;
        innerTo = closeDollar;
      } else if (allIn) {
        to = lastContentEnd;
        innerTo = to;
      } else {
        to = open.end;
        innerTo = to;
      }
      if (out.some((r) => r.from < to && from < r.to)) continue;
      const tex = text
        .slice(from + 2, innerTo)
        .split("\n")
        .map((l) => (needQuote ? l.replace(/^(?:[ \t]*>[ \t]?)+/, "") : l.replace(/^[ \t]+/, "")))
        .join("\n")
        .trim();
      out.push({ kind: "math-block", from, to, tex, closed });
      maskRange(chars, from, to);
    }
  }

  // A39 容器内 Math（列表缩进）：ListItem 里的段落以 `$$` 起止 → 块级公式
  // （tree 的 Paragraph 已剥掉列表标记与续行缩进；顶层同形已由上一遍消费，故按重叠跳过）。
  for (const p of paragraphs) {
    if (!listItems.some((li) => li.from <= p.from && p.to <= li.to)) continue;
    if (out.some((r) => r.from < p.to && p.from < r.to)) continue;
    const seg = text.slice(p.from, p.to).trimEnd();
    if (!seg.startsWith("$$") || !seg.endsWith("$$") || seg.length < 4) continue;
    if (seg.startsWith("$$$")) continue;
    const inner = seg.slice(2, seg.length - 2);
    if (inner.includes("$$")) continue;
    out.push({ kind: "math-block", from: p.from, to: p.from + seg.length, tex: inner.trim() });
    maskRange(chars, p.from, p.from + seg.length);
  }

  // —— 第三遍：行内公式（按 comrak `handle_dollars` 的规则，v0.11.23）——
  //
  // comrak 的实际规则（`parser/inlines.rs::scan_to_closing_dollar`）：
  // - **开** `$` 的 run 长度 > 2 → 整段字面量，不从第二个 `$` 开始切；
  // - 只有单 `$` 才检查「开 `$` 后 / 闭 `$` 前不得空白」「闭 `$` 后不得是数字」；
  // - 闭合 run 取前 n 个 `$`（`$x$$` / `$x$$$` 在第一个 `$` 闭合并留下其余）。
  // 整行 `$$…$$` 已在第二遍作为块级消费并掩码；这里只处理行内形态。
  const masked = chars.join("");
  function scanInlineMath(): void {
    let i = 0;
    while (i < masked.length) {
      if (masked[i] !== "$" || isEscaped(masked, i)) {
        i += 1;
        continue;
      }
      let n = 0;
      while (masked[i + n] === "$") n += 1;
      if (n > 2) {
        // 整个 run 是字面量；不能从内部再切一个 `$`。
        i += n;
        continue;
      }
      if (n === 1) {
        const afterOpen = masked[i + 1];
        if (afterOpen === undefined || /\s/.test(afterOpen)) {
          i += 1;
          continue;
        }
      }
      let j = i + n;
      let closed = -1;
      let aborted = false;
      // A39：行内公式可跨行，但不得跨段落（comrak 的 inline 解析在段落内进行）。
      const para = paragraphs.find((q) => q.from <= i && i < q.to);
      const paraEnd = para ? para.to : -1;
      while (j < masked.length) {
        if (masked[j] === "\n") {
          if (paraEnd < 0 || j >= paraEnd) break;
          j += 1;
          continue;
        }
        if (masked[j] !== "$") {
          j += 1;
          continue;
        }
        if (isEscaped(masked, j)) {
          j += 1;
          continue;
        }
        let run = 0;
        while (masked[j + run] === "$") run += 1;
        if (n === 1 && /\s/.test(masked[j - 1])) {
          aborted = true;
          break;
        }
        if (run < n) {
          j += run;
          continue;
        }
        // comrak 只取前 n 个闭合 `$`，run 多出来的留给后续。
        if (n === 1) {
          const afterClose = masked[j + 1];
          if (afterClose !== undefined && /\d/.test(afterClose)) {
            aborted = true;
            break;
          }
        }
        if (j + n - i >= 2 * n + 1) {
          closed = j + n;
          break;
        }
        j += n;
      }
      if (aborted || closed < 0) {
        i += n;
        continue;
      }
      let kind: LongformRange["kind"] = n === 1 ? "math-inline" : "math-display";
      let tex = text.slice(i + n, closed - n).trim();
      // A39 容器内 Math：引用块里的多行 `$$…$$` 是块级；tex 取内容时要剥掉每行的 `>` 前缀
      // （comrak 给的是 Math 2..13 closed:true，内容 "x"）。
      if (n === 2 && tex.includes("\n") && blockquotes.some((q) => q.from <= i && closed <= q.to)) {
        tex = tex
          .split("\n")
          .map((l) => l.replace(/^(?:[ \t]*>[ \t]?)+/, ""))
          .join("\n")
          .trim();
        kind = "math-block";
      }
      out.push({ kind, from: i, to: closed, tex });
      i = closed;
    }
  }
  scanInlineMath();

  if (unclosedMath && !out.some((r) => r.from < unclosedMath!.to && unclosedMath!.from < r.to)) {
    out.push(unclosedMath);
  }
  out.sort((a, b) => a.from - b.from || a.to - b.to);
  // 排除重叠（块级公式区间内的行内误报已被掩码链路排除；此处兜底）
  const merged: LongformRange[] = [];
  for (const r of out) {
    const prev = merged[merged.length - 1];
    if (prev && r.from < prev.to) continue;
    merged.push(r);
  }
  return merged;
}

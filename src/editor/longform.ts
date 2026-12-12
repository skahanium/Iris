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
  | { kind: "math-inline"; from: number; to: number; tex: string }
  | { kind: "math-display"; from: number; to: number; tex: string }
  | { kind: "math-block"; from: number; to: number; tex: string }
  | { kind: "mermaid"; from: number; to: number; source: string };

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

/** 行内代码 `…` 掩码（支持多反引号定界）。 */
function maskInlineCode(chars: string[], text: string): void {
  const re = /(`+)([^`]|[^`][\s\S]*?[^`])\1(?!`)/g;
  let m: RegExpExecArray | null;
  while ((m = re.exec(text)) !== null) {
    maskRange(chars, m.index, m.index + m[0].length);
  }
}

/**
 * 识别公式与 mermaid 区间（按文档顺序）。
 * math-block / mermaid 的 from/to 为整行区间（块级 widget 需块对齐）。
 */
export function findLongformRanges(text: string): LongformRange[] {
  const chars = text.split("");
  const out: LongformRange[] = [];

  // —— 第一遍：围栏。mermaid 收集区间并对内掩码；其余整段掩码 ——
  {
    const lines = text.split("\n");
    let lineStart = 0;
    let fence: { mark: string; from: number; contentFrom: number; mermaid: boolean } | null =
      null;
    for (const line of lines) {
      const trimmed = line.trimStart();
      const fenceMark = /^(?:`{3,}|~{3,})/.exec(trimmed)?.[0];
      if (fenceMark) {
        const mark = fenceMark;
        const info = trimmed.slice(mark.length).trim().toLowerCase();
        if (!fence) {
          fence = {
            mark,
            from: lineStart,
            contentFrom: lineStart + line.length + 1,
            mermaid: info.startsWith("mermaid"),
          };
        } else if (
          mark[0] === fence.mark[0] &&
          mark.length >= fence.mark.length &&
          info === ""
        ) {
          const to = lineStart + line.length;
          if (fence.mermaid) {
            out.push({
              kind: "mermaid",
              from: fence.from,
              to,
              source: text.slice(fence.contentFrom, lineStart).trim(),
            });
          }
          // 围栏内一律对数学/行内代码扫描不可见
          maskRange(chars, fence.from, to);
          fence = null;
        }
        lineStart += line.length + 1;
        continue;
      }
      lineStart += line.length + 1;
    }
    if (fence) {
      // 未闭合围栏：按源码处理，内部不解析
      maskRange(chars, fence.from, text.length);
    }
  }

  // 缩进代码块（4 空格 / tab，起始于空行或文首）对数学扫描不可见。
  // v0.11.23：此前 `    $$ x $$` 会被第三遍当成行内 display；comrak 是 CodeBlock。
  {
    const lines = text.split("\n");
    let offset = 0;
    let inCode = false;
    for (const line of lines) {
      const blank = line.trim() === "";
      const indent = indentColumns(line.slice(0, line.length - line.trimStart().length));
      if (!inCode) {
        if (!blank && indent >= 4) inCode = true;
      }
      if (inCode) {
        if (blank || indent >= 4) {
          maskRange(chars, offset, offset + line.length);
        } else {
          inCode = false;
        }
      }
      offset += line.length + 1;
    }
  }

  maskInlineCode(chars, text);

  // —— 第二遍：块级/行内展示公式（掩码文本上定位，回原文取 tex）——
  const masked1 = chars.join("");
  {
    const lines = masked1.split("\n");
    let lineStart = 0;
    let open: { from: number; contentFrom: number } | null = null;
    const startsBlock = (line: string): boolean =>
      /^(#{1,6}(?:\s|$)|[-*+]\s|\d+[.)]\s|>|```|~~~|\||<)/.test(line.trim());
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
          // v0.11.23 A3：只有「独占一个段落」的一行展示式才是 Math 块。
          // `foo\n$$x$$\nbar` / `$$a$$ text $$b$$` 交给第三遍按 display 行内处理。
          const prev = lines[idx - 1];
          const next = lines[idx + 1];
          const prevBoundary = idx === 0 || prev.trim() === "" || startsBlock(prev);
          const nextTrim = next?.trim() ?? "";
          const nextBoundary =
            idx === lines.length - 1 ||
            nextTrim === "" ||
            startsBlock(next) ||
            /^\^[a-z0-9]{5}$/.test(nextTrim);
          if (prevBoundary && nextBoundary) {
            const from = lineStart;
            const to = lineStart + rawLine.length;
            out.push({
              kind: "math-block",
              from,
              to,
              tex: text.slice(lineStart + line.indexOf("$$") + 2, lineStart + line.lastIndexOf("$$")).trim(),
            });
            maskRange(chars, from, to);
          }
        } else if (fence) {
          open = {
            from: lineStart,
            contentFrom: lineStart + line.indexOf("$$") + 2,
          };
        }
      }
      lineStart += line.length + 1;
    }
    if (open) {
      // 未闭合块级公式：按源码处理
      maskRange(chars, open.from, text.length);
    }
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
      while (j < masked.length) {
        if (masked[j] === "\n") break; // 编辑器不支持跨行行内公式（见下方契约）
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
      out.push({
        kind: n === 1 ? "math-inline" : "math-display",
        from: i,
        to: closed,
        tex: text.slice(i + n, closed - n).trim(),
      });
      i = closed;
    }
  }
  scanInlineMath();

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

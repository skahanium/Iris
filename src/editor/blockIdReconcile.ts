// 块身份仲裁的纯文本层：ID token 增删、行级 diff、受影响块推导、修正 ChangeSet。
// 不依赖 CM6 视图（ChangeSet / EditorSelection 来自 @codemirror/state 的数据层）；
// 由 blockIds.ts 门面 re-export 既有导出，对外路径不变。

import { ChangeSet, EditorSelection, Annotation } from "@codemirror/state";
import { EditorView } from "@codemirror/view";
import { buildEditorModel } from "./editorModel";
import { isBlankLine } from "./blankLine";
import {
  findTerminalId,
  lineStarts,
  type BlockScan,
  type TextBlock,
} from "./blockScan";

/** 行内是否含指定 ID token（`^id` 前必须是行首或空白）。 */
function hasIdToken(line: string, id: string): boolean {
  const token = `^${id}`;
  let from = 0;
  while (from <= line.length - token.length) {
    const at = line.indexOf(token, from);
    if (at < 0) return false;
    if (at === 0 || line[at - 1] === " " || line[at - 1] === "\t") return true;
    from = at + 1;
  }
  return false;
}

/** 删除行内第一个指定 ID token；行尾 token 连同前置空白一起删除。 */
function removeIdToken(line: string, id: string): string {
  const token = `^${id}`;
  let from = 0;
  while (from <= line.length - token.length) {
    const at = line.indexOf(token, from);
    if (at < 0) return line;
    if (at > 0 && line[at - 1] !== " " && line[at - 1] !== "\t") {
      from = at + 1;
      continue;
    }
    const end = at + token.length;
    if (isBlankLine(line.slice(end))) {
      let cut = at;
      if (cut > 0) cut -= 1; // token 前必有空白
      return (line.slice(0, cut) + line.slice(end)).replace(/[ \t]+$/, "");
    }
    // 非行尾：保留分词空格；两侧都是空白时折叠一个。
    const before = line.slice(0, at);
    let after = line.slice(end);
    if (/[ \t]$/.test(before) && /^[ \t]/.test(after)) after = after.slice(1);
    return before + after;
  }
  return line;
}

function removeAllIdTokens(line: string, id: string): string {
  let next = removeIdToken(line, id);
  while (next !== line) {
    line = next;
    next = removeIdToken(line, id);
  }
  return line;
}

/** 删除行尾 ID（含前置分隔空白）。 */
function removeTerminalId(line: string): string {
  const found = findTerminalId(line);
  if (!found) return line;
  let cut = found.start;
  if (cut > 0) cut -= 1;
  return (line.slice(0, cut) + line.slice(found.end)).replace(/[ \t]+$/, "");
}

/** 把 ID 放回行尾；空行保留为一个带前导空格的行，避免拆分时丢 ID。 */
function withTerminalId(line: string, id: string): string {
  const body = removeTerminalId(line).replace(/[ \t]+$/, "");
  if (!body.trim()) return ` ^${id}`;
  return `${body} ^${id}`;
}

/** 文本块表 + trailer 落点（B2：经唯一 IR 构建器，一次 parse 产出模型）。 */
export function scanBlocks(text: string): BlockScan {
  return buildEditorModel(text).blockScan;
}

type Hunk = {
  bStart: number;
  bEnd: number;
  aStart: number;
  aEnd: number;
};

type LineDiff = {
  /** 内容相同且位置对齐的行：旧行号 → 新行号 */
  oldToNew: Map<number, number>;
  hunks: Hunk[];
};

/**
 * 行级 LCS。只在中段做；超过上限时退化为「按索引配对」，
 * 保证大段选择替换不会因 O(n·m) 拖慢输入，也不会让存活 ID 被整段吞掉。
 */
function lcsPairs(
  b: string[],
  b0: number,
  b1: number,
  a: string[],
  a0: number,
  a1: number,
): Array<[number, number]> {
  const n = b1 - b0;
  const m = a1 - a0;
  if (n === 0 || m === 0) return [];
  if (n * m > 250_000) {
    // 大段替换的保守 fallback：按区域内行号一一配对。前缀/后缀已经匹配过，
    // 这里只处理中段；相比返回空配对，能保留逐行移动的 ID。
    const count = Math.min(n, m);
    const pairs: Array<[number, number]> = Array.from(
      { length: count },
      (_, index) => [b0 + index, a0 + index],
    );
    return pairs;
  }
  const width = m + 1;
  const dp = new Int32Array((n + 1) * width);
  for (let i = n - 1; i >= 0; i -= 1) {
    for (let j = m - 1; j >= 0; j -= 1) {
      dp[i * width + j] =
        b[b0 + i] === a[a0 + j]
          ? dp[(i + 1) * width + j + 1] + 1
          : Math.max(dp[(i + 1) * width + j], dp[i * width + j + 1]);
    }
  }
  const pairs: Array<[number, number]> = [];
  let i = 0;
  let j = 0;
  while (i < n && j < m) {
    if (b[b0 + i] === a[a0 + j]) {
      pairs.push([b0 + i, a0 + j]);
      i += 1;
      j += 1;
    } else if (dp[i * width + j + 1] >= dp[(i + 1) * width + j]) {
      // 平手时优先跳过「新」行，让重复的空行匹配尽量靠前的旧行，
      // 避免跨块配对把两个旧块的编辑吞进同一个 hunk。
      j += 1;
    } else {
      i += 1;
    }
  }
  return pairs;
}

function diffLines(b: string[], a: string[]): LineDiff {
  const oldToNew = new Map<number, number>();
  let prefix = 0;
  while (prefix < b.length && prefix < a.length && b[prefix] === a[prefix]) {
    oldToNew.set(prefix, prefix);
    prefix += 1;
  }
  let suffix = 0;
  while (
    suffix < b.length - prefix &&
    suffix < a.length - prefix &&
    b[b.length - 1 - suffix] === a[a.length - 1 - suffix]
  ) {
    oldToNew.set(b.length - 1 - suffix, a.length - 1 - suffix);
    suffix += 1;
  }
  const bEnd = b.length - suffix;
  const aEnd = a.length - suffix;
  const pairs = lcsPairs(b, prefix, bEnd, a, prefix, aEnd);
  for (const [oldLine, newLine] of pairs) oldToNew.set(oldLine, newLine);

  const hunks: Hunk[] = [];
  let bi = prefix;
  let ai = prefix;
  for (const [mb, ma] of pairs) {
    if (mb > bi || ma > ai) hunks.push({ bStart: bi, bEnd: mb, aStart: ai, aEnd: ma });
    bi = mb + 1;
    ai = ma + 1;
  }
  if (bi < bEnd || ai < aEnd) hunks.push({ bStart: bi, bEnd, aStart: ai, aEnd });
  return { oldToNew, hunks };
}


function affectedBlocks(blocks: TextBlock[], hunks: Hunk[]): TextBlock[] {
  return blocks.filter((block) =>
    hunks.some((hunk) => {
      const start = Math.max(0, hunk.bStart - 1);
      const end = hunk.bEnd;
      return block.startLine <= end && block.endLine >= start;
    }),
  );
}

function successorLine(block: TextBlock, diff: LineDiff): number | null {
  const direct = diff.oldToNew.get(block.startLine);
  if (direct !== undefined) return direct;
  const atStart = diff.hunks.find(
    (hunk) => block.startLine >= hunk.bStart && block.startLine < hunk.bEnd,
  );
  if (atStart && atStart.aStart < atStart.aEnd) return atStart.aStart;
  for (let line = block.startLine + 1; line <= block.endLine; line += 1) {
    const mapped = diff.oldToNew.get(line);
    if (mapped !== undefined) return mapped;
  }
  const overlapping = diff.hunks.find(
    (hunk) => hunk.bStart <= block.endLine && hunk.bEnd > block.startLine,
  );
  return overlapping && overlapping.aStart < overlapping.aEnd ? overlapping.aStart : null;
}

function derivedRegionEnd(block: TextBlock, diff: LineDiff): number {
  let end = block.endLine;
  for (let line = block.startLine; line <= block.endLine; line += 1) {
    const mapped = diff.oldToNew.get(line);
    if (mapped !== undefined) end = Math.max(end, mapped);
  }
  for (const hunk of diff.hunks) {
    if (hunk.bStart <= block.endLine && hunk.bEnd > block.startLine && hunk.aEnd > hunk.aStart) {
      end = Math.max(end, hunk.aEnd - 1);
    }
  }
  return end;
}

function blockTouchesHunks(block: TextBlock, hunks: Hunk[]): boolean {
  return hunks.some(
    (hunk) =>
      hunk.aEnd > hunk.aStart && hunk.aStart <= block.endLine && hunk.aEnd > block.startLine,
  );
}

/**
 * 一次文本变化后的 ID 仲裁（纯函数）。
 *
 * 返回修正后的 `after`；只移动/删除 ID token，不重写无 ID 的行。
 */

export function reconcileAfterEdit(before: string, after: string): string {
  if (before === after) return after;
  const b = before.split("\n");
  const a = after.split("\n");
  const oldBlocks = buildEditorModel(before).blockScan.blocks;
  const oldHasIds = oldBlocks.some((block) => block.id !== null);
  // 旧文档没有 ID 时仍要去重「粘贴进来的」重复 ID；但完全没有 ID 时直接返回。
  if (!oldHasIds && !a.some((line) => findTerminalId(line) !== null)) return after;
  const diff = diffLines(b, a);
  if (diff.hunks.length === 0) return after;
  const newBlocks = buildEditorModel(after).blockScan.blocks;
  const affected = affectedBlocks(oldBlocks, diff.hunks);

  const out = a.slice();
  const touched = new Set<TextBlock>();
  const assignments = new Map<TextBlock, Array<{ id: string; oldStart: number }>>();

  for (const block of affected) {
    const id = block.id;
    if (!id) continue;
    const successorAt = successorLine(block, diff);
    if (successorAt === null) continue;
    const regionEnd = derivedRegionEnd(block, diff);
    if (regionEnd < successorAt) continue;
    const tokenSurvived = a
      .slice(successorAt, regionEnd + 1)
      .some((line) => hasIdToken(line, id));
    if (!tokenSurvived) continue;
    const successor = newBlocks.find(
      (candidate) => candidate.endLine >= successorAt && candidate.startLine <= regionEnd,
    );
    if (!successor) continue;

    const list = assignments.get(successor) ?? [];
    list.push({ id, oldStart: block.startLine });
    assignments.set(successor, list);

    // 同一旧块的 ID 可能因拆分出现在多个新块：全部删除，稍后只放到首块。
    for (const candidate of newBlocks) {
      if (candidate.endLine < successorAt || candidate.startLine > regionEnd) continue;
      touched.add(candidate);
      for (let line = candidate.startLine; line <= candidate.endLine; line += 1) {
        if (!out[line].includes(`^${id}`)) continue;
        const next = removeAllIdTokens(out[line], id);
        if (next !== out[line]) out[line] = next;
      }
    }
  }

  // 合并时保留最早的旧块 ID；拆分时首块拿到 ID。
  for (const [block, list] of assignments) {
    list.sort((x, y) => x.oldStart - y.oldStart);
    const winner = list[0].id;
    const next = withTerminalId(out[block.idLine], winner);
    if (next !== out[block.idLine]) out[block.idLine] = next;
    touched.add(block);
  }

  // 全库唯一：原有块（未触及 / 有血缘）先占位，粘贴内容按文档顺序保留首个。
  // 这样「粘贴一份重复 ID 到原文之前」也不会把原文的 ID 挤掉。
  const reserved = new Set<string>();
  for (const block of newBlocks) {
    if (touched.has(block) || blockTouchesHunks(block, diff.hunks)) continue;
    const found = findTerminalId(out[block.idLine] ?? "");
    if (found) reserved.add(found.id);
  }
  for (const block of assignments.keys()) {
    const found = findTerminalId(out[block.idLine] ?? "");
    if (found) reserved.add(found.id);
  }
  for (const block of newBlocks) {
    if (assignments.has(block)) continue;
    if (!touched.has(block) && !blockTouchesHunks(block, diff.hunks)) continue;
    const found = findTerminalId(out[block.idLine] ?? "");
    if (!found) continue;
    if (reserved.has(found.id)) {
      const next = removeTerminalId(out[block.idLine]);
      if (next !== out[block.idLine]) out[block.idLine] = next;
    } else {
      reserved.add(found.id);
    }
  }

  return out.join("\n");
}


/** 兜底：行数不一致时的最小前后缀替换（正常仲裁不会走到）。 */
function coarseCorrection(rawAfter: string, corrected: string): ChangeSet {
  const max = Math.min(rawAfter.length, corrected.length);
  let prefix = 0;
  while (prefix < max && rawAfter.charCodeAt(prefix) === corrected.charCodeAt(prefix)) {
    prefix += 1;
  }
  let suffix = 0;
  while (
    suffix < max - prefix &&
    rawAfter.charCodeAt(rawAfter.length - 1 - suffix) ===
      corrected.charCodeAt(corrected.length - 1 - suffix)
  ) {
    suffix += 1;
  }
  const isHigh = (code: number) => code >= 0xd800 && code <= 0xdbff;
  const isLow = (code: number) => code >= 0xdc00 && code <= 0xdfff;
  if (prefix > 0 && isHigh(rawAfter.charCodeAt(prefix - 1)) && isLow(rawAfter.charCodeAt(prefix))) {
    prefix -= 1;
  }
  const rawBoundary = rawAfter.length - suffix;
  if (rawBoundary > 0 && rawBoundary < rawAfter.length) {
    if (isHigh(rawAfter.charCodeAt(rawBoundary - 1)) && isLow(rawAfter.charCodeAt(rawBoundary))) {
      suffix -= 1;
    }
  }
  return ChangeSet.of(
    {
      from: prefix,
      to: rawAfter.length - suffix,
      insert: corrected.slice(prefix, corrected.length - suffix),
    },
    rawAfter.length,
  );
}

/**
 * rawAfter → corrected 的 ChangeSet。
 *
 * 仲裁只移动/删除行内 ID token，不增删换行；因此逐行比较，只替换内容变化的行
 * （不含行分隔符）。这样：
 * - 光标在块边界（Enter 拆分、粘贴换行）时能落到正确一侧；
 * - 不会因整段替换/误匹配空行产生多余空行；
 * - 仍是局部 change，不是全量替换。
 */
export function correctionChanges(rawAfter: string, corrected: string): ChangeSet {
  const rawLines = rawAfter.split("\n");
  const corrLines = corrected.split("\n");
  if (rawLines.length !== corrLines.length) return coarseCorrection(rawAfter, corrected);
  const starts = lineStarts(rawAfter);
  const changes: Array<{ from: number; to: number; insert: string }> = [];
  for (let i = 0; i < rawLines.length; i += 1) {
    if (rawLines[i] === corrLines[i]) continue;
    const from = starts[i];
    changes.push({ from, to: from + rawLines[i].length, insert: corrLines[i] });
  }
  if (changes.length === 0) return ChangeSet.empty(rawAfter.length);
  return ChangeSet.of(changes, rawAfter.length);
}

export function lineAt(text: string, pos: number): { from: number; text: string } {
  const from = pos === 0 ? 0 : text.lastIndexOf("\n", pos - 1) + 1;
  const end = text.indexOf("\n", pos);
  return { from, text: text.slice(from, end < 0 ? text.length : end) };
}

/** 修正后的位置不能停在徽记内部或之后：夹到正文末尾（ID 前空白之前）。 */
function clampPosition(text: string, pos: number): number {
  const line = lineAt(text, pos);
  const found = findTerminalId(line.text);
  if (!found) return pos;
  const idStart = line.from + found.start;
  return pos < idStart ? pos : Math.max(line.from, idStart - 1);
}

export function clampCursor(text: string, selection: EditorSelection): EditorSelection {
  let changed = false;
  const ranges = selection.ranges.map((range) => {
    const anchor = clampPosition(text, range.anchor);
    const head = clampPosition(text, range.head);
    if (anchor === range.anchor && head === range.head) return range;
    changed = true;
    return EditorSelection.range(anchor, head);
  });
  return changed ? EditorSelection.create(ranges) : selection;
}

/** 组合结束后补一次仲裁：组合事务本身不重写，终态再统一整理 ID。 */
export function reconcileComposition(view: EditorView, before: string): boolean {
  const rawAfter = view.state.doc.toString();
  const corrected = reconcileAfterEdit(before, rawAfter);
  if (corrected === rawAfter) return false;
  const correction = correctionChanges(rawAfter, corrected);
  const selection = clampCursor(corrected, view.state.selection.map(correction));
  view.dispatch({ changes: correction, selection });
  return true;
}

/**
 * 合并块时把光标锚在「前块正文之后」：修正后整行可能被重写，
 * 仅靠位置映射会把光标甩到行首/行尾。
 */
export const caretAfterText = Annotation.define<string>();

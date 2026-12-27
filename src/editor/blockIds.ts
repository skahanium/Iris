// R1：块身份的徽记与全量文本变化仲裁。
//
// 文件是真相：ID 是块末尾的 `^xxxxx`。这里只负责显示与把任意一次事务的文本
// 变化整理回 spec §2.3 的规则，不写入第二份状态，也不全量替换文档。
//
// 关键语义：块 = Markdown 块（段落/标题/列表项段/引用段），不是行。
// - 段落内的单个换行是软换行，仍属同一块，ID 必须留在块末（最后一行）；
// - 空行才分隔块；Enter 在普通段落里写入块分隔，Backspace 在块首删除分隔；
// - 拆分：ID 留给第一段；合并：保留前块 ID，删除后块 ID；
// - 粘贴带入的 ID 保留；与文档其它块重复时删除后出现的那个；
// - 纯删除：ID 随文本消失，不自动补写。
//
// 块边界使用与编辑器同一套 Markdown 解析器（Lezer），避免行级启发式与
// Rust parser 的块语义漂移（AGENTS 规则 6 / architecture R2）。
//
// 本文件是门面：纯文本仲裁在 blockIdReconcile.ts，受控键位命令在 blockIdCommands.ts；
// 既有导出（含 findTerminalId 等 re-export）路径不变。

import {
  Annotation,
  EditorSelection,
  EditorState,
  Facet,
  Prec,
  RangeSetBuilder,
  StateEffect,
  StateField,
  Transaction,
  type Extension,
} from "@codemirror/state";
import { isolateHistory } from "@codemirror/commands";
import { buildEditorModel, editorModelField } from "./editorModel";
import { Decoration, EditorView, WidgetType, keymap, type DecorationSet } from "@codemirror/view";
import { replacedRangesOf, type Span } from "./replacedRanges";

// R7：块扫描的解析入口已收归唯一 IR 构建器（editor/ir.ts）。本模块消费
// `editorModelField`（一个 doc 版本一次模型），不再调用 gfmParser.parse / syntaxTree。
import {
  findTerminalId,
  findTrailerId,
  isValidBlockId,
  scanBlocksFromTree,
  type BlockScan,
  type TerminalId,
  type TextBlock,
  type TrailerId,
} from "./blockScan";
import {
  caretAfterText,
  clampCursor,
  correctionChanges,
  lineAt,
  reconcileAfterEdit,
} from "./blockIdReconcile";
import { insertBlockBreak, insertSoftBreak, mergeBlockBackward } from "./blockIdCommands";

export { findTerminalId, findTrailerId, isValidBlockId, scanBlocksFromTree };
export type { BlockScan, TerminalId, TextBlock, TrailerId };
export { reconcileAfterEdit, reconcileComposition } from "./blockIdReconcile";
export { scanBlocks } from "./blockIdReconcile";
export { insertBlockBreak, insertSoftBreak, mergeBlockBackward } from "./blockIdCommands";


/** 程序化换文（外部载入/文档切换）不参与仲裁。 */
export const programmaticEdit = Annotation.define<boolean>();

/** 源码模式：只改装饰，不改文档。 */
export const sourceMode = Facet.define<boolean, boolean>({
  combine: (values) => values.some(Boolean),
});

/**
 * 章节编号（v0.8.0，spec §2.7 / §3.5）：是否渲染解析层算出的标题编号。
 *
 * 默认 false（偏好默认关）。**解析层照常计数**（`dialect.ts` 不变），本 facet 只决定
 * 呈现：`longformViews` 不插入 `HeadingNumberWidget`，且 `[@sec:id]` 走「标题文字」
 * 分支（与 `{-}` 目标同一口径）。只作用于章编号线，图/表题注编号不受影响。
 */
export const headingNumbering = Facet.define<boolean, boolean>({
  combine: (values) => values.some(Boolean),
});

/** 搬运过滤后仍需保留的核心注解（撤销分组、用户事件、来源标记）。 */
export function carryAnnotations(
  tr: Transaction,
): Array<Annotation<number> | Annotation<string> | Annotation<boolean> | Annotation<null>> {
  const out: Array<Annotation<number> | Annotation<string> | Annotation<boolean> | Annotation<null>> = [];
  const time = tr.annotation(Transaction.time);
  if (time !== undefined) out.push(Transaction.time.of(time));
  const userEvent = tr.annotation(Transaction.userEvent);
  if (userEvent !== undefined) out.push(Transaction.userEvent.of(userEvent));
  const addToHistory = tr.annotation(Transaction.addToHistory);
  if (addToHistory !== undefined) out.push(Transaction.addToHistory.of(addToHistory));
  const remote = tr.annotation(Transaction.remote);
  if (remote !== undefined) out.push(Transaction.remote.of(remote));
  const isolate = tr.annotation(isolateHistory);
  if (isolate !== undefined) out.push(isolateHistory.of(isolate));
  return out;
}

/**
 * 全量仲裁：把原始事务的 changes 与修正 changes 合成一次提交，
 * 保留撤销栈、注释与 effects；不使用「全量替换 + 光标跳尾」。
 */
const idArbiter = EditorState.transactionFilter.of((tr: Transaction) => {
  if (!tr.docChanged) return tr;
  if (tr.annotation(programmaticEdit)) return tr;
  if (tr.annotation(Transaction.addToHistory) === false) return tr;
  // IME 组合态不重写：组合串中途改文档会破坏输入法会话（S6 再收口）。
  if (tr.isUserEvent("input.type.compose")) return tr;

  const before = tr.startState.doc.toString();
  const rawAfter = tr.newDoc.toString();
  const corrected = reconcileAfterEdit(before, rawAfter);
  if (corrected === rawAfter) return tr;

  const correction = correctionChanges(rawAfter, corrected);
  const composed = tr.changes.compose(correction);
  const mapped = tr.newSelection.map(correction);
  let selection = clampCursor(corrected, mapped);
  const caretHint = tr.annotation(caretAfterText);
  if (caretHint && selection.ranges.length === 1 && selection.main.empty) {
    const line = lineAt(corrected, selection.main.head);
    const at = line.text.indexOf(caretHint);
    if (at >= 0) {
      selection = EditorSelection.single(line.from + at + caretHint.length);
    }
  }
  return {
    changes: composed,
    selection,
    effects: StateEffect.mapEffects(tr.effects, correction),
    annotations: carryAnnotations(tr),
    scrollIntoView: tr.scrollIntoView,
  };
});


class BlockIdBadge extends WidgetType {
  constructor(
    readonly id: string,
    readonly onCopyLink?: (id: string) => void,
  ) {
    super();
  }

  eq(other: BlockIdBadge): boolean {
    return other.id === this.id;
  }

  /** 让 widget 接收点击，而不是被编辑器忽略。 */
  ignoreEvent(): boolean {
    return false;
  }

  toDOM(): HTMLElement {
    const span = document.createElement("span");
    span.className = "cm-block-id";
    span.textContent = `^${this.id}`;
    span.title = `块身份 ^${this.id} · 点击复制同文档块链接`;
    span.setAttribute("role", "button");
    span.setAttribute("tabindex", "0");
    span.setAttribute("aria-label", `复制同文档块链接 ^${this.id}`);
    const copy = () => this.onCopyLink?.(this.id);
    span.addEventListener("mousedown", (event) => {
      // 只复制，不移动光标。
      event.preventDefault();
      event.stopPropagation();
      copy();
    });
    span.addEventListener("keydown", (event) => {
      if (event.key !== "Enter" && event.key !== " ") return;
      event.preventDefault();
      event.stopPropagation();
      copy();
    });
    return span;
  }
}


function buildDecorations(
  state: EditorState,
  onCopyLink?: (id: string) => void,
): DecorationSet {
  const source = state.facet(sourceMode);
  // v0.12.20：模型字段缺席（极简测试组合）时现场构建，不抛错。生产路径上
  // `blockIdExtension` 总是先装 editorModelField，读到的仍是同一次 parse 的模型。
  const scan = (state.field(editorModelField, false) ?? buildEditorModel(state.doc.toString()))
    .blockScan;
  // 文本块 ID 与非文本块 trailer ID 都要画徽记，且 RangeSetBuilder 要求按位置升序
  // 添加——先收集再排序，不能分两趟 add。
  const ranges: Array<{ from: number; to: number; id: string }> = [];
  for (const block of scan.blocks) {
    if (!block.id) continue;
    const line = state.doc.line(block.idLine + 1);
    const found = findTerminalId(line.text);
    if (!found) continue;
    ranges.push({ from: line.from + found.start, to: line.from + found.end, id: found.id });
  }
  for (const trailer of scan.trailers) {
    const line = state.doc.line(trailer.idLine + 1);
    const found = findTrailerId(line.text);
    if (!found) continue;
    ranges.push({ from: line.from + found.start, to: line.from + found.end, id: found.id });
  }
  ranges.sort((a, b) => a.from - b.from || a.to - b.to);
  const builder = new RangeSetBuilder<Decoration>();
  for (const range of ranges) {
    if (source) {
      builder.add(range.from, range.to, Decoration.mark({ class: "cm-block-id-source" }));
    } else {
      builder.add(
        range.from,
        range.to,
        Decoration.replace({ widget: new BlockIdBadge(range.id, onCopyLink) }),
      );
    }
  }
  return builder.finish();
}


/**
 * A46：当前被块 ID 徽记替换的区间（供 markerHide / htmlBlocks 让位）。
 *
 * v0.12.20：优先复用 `blockIdField` 已建好的 DecorationSet——此前每次调用都重跑
 * `buildDecorations`（遍历全部 blocks / trailers + 逐块 `state.doc.line` + 排序 +
 * RangeSetBuilder），而本 accessor 被 `markerHide.claimedRanges` 引用，任何选区变化
 * 都会让 markerHide 与 htmlBlocks 各多出一次全文档块装饰重建。仅在 field 缺失的
 * 极简测试组合里回退现场构建。
 */
export function blockIdsReplacedRanges(state: EditorState): Span[] {
  const decos = state.field(blockIdField, false) ?? buildDecorations(state);
  return replacedRangesOf(decos, state.doc.length);
}


/** `blockIdExtension(options)` 的 onCopyLink 配置入口（模块级 field 读它）。 */
const blockIdCopyLink = Facet.define<
  ((id: string) => void) | undefined,
  ((id: string) => void) | undefined
>({
  combine: (values) => values.find((v) => v !== undefined),
});


/**
 * 块 ID 徽记的装饰集（模块级 field：`blockIdsReplacedRanges` 要读已建好的实例）。
 * 回调经 `blockIdCopyLink` facet 注入，避免每个扩展实例各建一个 field。
 */
const blockIdField = StateField.define<DecorationSet>({
  create: (state) => buildDecorations(state, state.facet(blockIdCopyLink)),
  update: (value, tr) => {
    // P2-3：重扫触发条件——docChanged / sourceMode 切换。
    //
    // v0.11.4：不按语法树身份变化触发重建（本层从不读增量树）。
    // B2：buildDecorations 读 EditorModel.blockScan（唯一一次 parse 的产物）；
    // docChanged 为 false 时文档文本不变 → 同一份 blocks → 重建出的 DecorationSet
    // 内容等价（BlockIdBadge.eq 只比 id），不白重建。
    return tr.docChanged || tr.startState.facet(sourceMode) !== tr.state.facet(sourceMode)
      ? buildDecorations(tr.state, tr.state.facet(blockIdCopyLink))
      : value;
  },
});


/** CM6 扩展：隐藏块末徽记、阻止光标进入，并仲裁全部文本变化。 */
export function blockIdExtension(options: {
  onCopyLink?: (id: string) => void;
} = {}): Extension {
  return [
    editorModelField,
    blockIdCopyLink.of(options.onCopyLink),
    idArbiter,
    Prec.highest(
      keymap.of([
        { key: "Enter", run: insertBlockBreak },
        // v0.15.0（spec §3.1「拆分 / 合并」）：Shift+Enter 写段内单换行 `\n`（soft_break），
        // 不产生新块、不产生段距；`defaultKeymap` 的 `insertNewlineAndIndent` 会按缩进
        // 服务补缩进，与「恰好一个换行」的契约不符，故显式接管。
        { key: "Shift-Enter", run: insertSoftBreak },
        { key: "Backspace", run: mergeBlockBackward },
      ]),
    ),
    blockIdField,
    EditorView.decorations.from(blockIdField),
    EditorView.atomicRanges.of((view) => view.state.field(blockIdField)),
  ];
}

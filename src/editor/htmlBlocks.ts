// HTML 注释折叠与原生 HTML 标注（v0.7.0 S3；v0.15.2 步骤 09；spec §3.1 v0.61 / §2.7.1）。
//
// 契约：
// - HTML 注释**不进入正文呈现**：折叠为一行「注释 · 首行预览」徽记（超长截断，
//   不占正文排版）；点击展开多行纯文本预览（不可编辑），预览内「编辑」入口进入
//   源码编辑，再点收起；光标进入或源码模式 / `preserveRaw` 下展开原文；导出不含注释。
// - 原生 HTML 块按原文显示并标注为「原生 HTML」：不渲染为 DOM、不执行、
//   不套用正文排版类。
// - 让位：dialect 识别为表格块的 HTML table 交由 tableViews，本层不碰。
//
// 实现约束：块级替换装饰必须来自 StateField；区间只在 docChanged / 模式切换时重扫
// 语法树，选区变化只重排既有区间（与 markerHide / longformDecor 同口径）。

import {
  EditorState,
  StateField,
  type Extension,
  type Range,
} from "@codemirror/state";
import {
  Decoration,
  EditorView,
  WidgetType,
  type DecorationSet,
} from "@codemirror/view";
import { sourceMode } from "./blockIds";
import { preserveRaw } from "./linkDisplay";
import { claimedRanges, makeClaimedBy } from "./markerHide";
import { editorModelField, editorModelOf, type EditorModel } from "./editorModel";
import { createCommentNode } from "./commentPreview";

/** 折叠后的注释徽记：显示「注释 · 首行预览」，点击展开预览，预览内「编辑」进源码。 */
class CommentBadge extends WidgetType {
  constructor(
    readonly raw: string,
    readonly block: boolean,
  ) {
    super();
  }

  eq(other: CommentBadge): boolean {
    return other.block === this.block && other.raw === this.raw;
  }

  ignoreEvent(): boolean {
    return true; // 点按 / 键盘自持处理（展开预览、进入源码）
  }

  toDOM(view: EditorView): HTMLElement {
    const node = createCommentNode(this.raw, {
      // 只读态（冲突 / 文件缺失 / 属性写入 / navLock）不给「编辑」入口：点了也不能输入，
      // 是死控件。状态由 StateField 观察 readOnly 变化后重建（见 update）。
      onEdit: view.state.readOnly
        ? undefined
        : () => {
            const pos = view.posAtDOM(node);
            const item = pickComment(view.state, pos);
            if (!item) return;
            view.dispatch({
              selection: { anchor: Math.min(item.from + 1, item.to - 1) },
            });
            // 徽记 button 被事务移除后焦点会掉到 body：不显式聚焦，用户点完「编辑」
            // 直接打字或 Cmd+Z 都不生效。键盘激活同理需要显式聚焦。
            view.focus();
          },
    });
    return node;
  }
}

/** 原生 HTML 块的行首标注（不改变原文内容）。 */
class HtmlLabel extends WidgetType {
  eq(): boolean {
    return true;
  }

  ignoreEvent(): boolean {
    return false;
  }

  toDOM(): HTMLElement {
    const span = document.createElement("span");
    span.className = "cm-ink-html-label";
    span.textContent = "原生 HTML";
    span.title = "原生 HTML 块：按原文显示，不渲染为 DOM、不执行";
    return span;
  }
}

interface Item {
  kind: "comment" | "html";
  from: number;
  to: number;
  /** 块级（CommentBlock / HTMLBlock）还是行内（段落内的 Comment）。 */
  block: boolean;
}

interface HtmlState {
  items: Item[];
  decos: DecorationSet;
  atomic: DecorationSet;
}

/**
 * 从 EditorModel（唯一 IR 构建器一次 parse 的产物）收集 HTML 注释与 HTML 块。
 * B2：不再自行 ensureSyntaxTree。`html_comment` 的 payload 区分块级 / 行内；
 * `html_table` 是 IR 里 `<table` HTML 块的 id（原 HTMLBlock，仍由 tableViews 接管让位）。
 */
function collect(model: EditorModel): Item[] {
  // 让位判定放在 `build()`（与 markerHide 同口径与同理由）：让位区间随选区变化，
  // 收集期过滤会让「光标进入被替换区间后」本该出现的注释永远缺席。
  const out: Item[] = [];
  for (const c of model.syntax.constructs) {
    if (c.id !== "html_comment" && c.id !== "html_block" && c.id !== "html_table") continue;
    if (c.payload.type !== "html_block" && c.payload.type !== "html_inline") continue;
    if (c.id === "html_block") {
      // 旧 collect 只认 HTMLBlock / CommentBlock / Comment；ProcessingInstructionBlock
      // 不是标注对象。IR 把它也归到 html_block，这里按原文前缀还原旧口径。
      const head = model.raw.slice(c.start_utf16, c.end_utf16).trimStart();
      if (head.startsWith("<?")) continue;
    }
    const block = c.payload.type === "html_block";
    out.push({
      kind: c.id === "html_comment" ? "comment" : "html",
      from: c.start_utf16,
      to: c.end_utf16,
      block,
    });
  }
  return out;
}

function entered(state: EditorState, item: Item): boolean {
  for (const r of state.selection.ranges) {
    if (r.from < item.to && r.to > item.from) return true;
  }
  return false;
}

function build(state: EditorState, items: Item[]): HtmlState {
  if (state.facet(sourceMode) || state.facet(preserveRaw)) {
    return { items, decos: Decoration.none, atomic: Decoration.none };
  }
  // 让位：其它层当前实际替换的区间（v0.7.1 S3）+ frontmatter 区间。
  // 与 markerHide 共用同一份 `claimedRanges` / 游标判定（此前这里是逐字复制 + 逐 item
  // 线性扫）。`collect` 按语法树文档序产出 items，`from` 升序，游标单向前进成立。
  const claimedBy = makeClaimedBy(claimedRanges(state));
  const decos: Array<Range<Decoration>> = [];
  const atomic: Array<Range<Decoration>> = [];
  const doc = state.doc;
  for (const item of items) {
    if (claimedBy(item.from, item.to)) continue;
    if (item.kind === "comment") {
      if (entered(state, item)) continue;
      const deco = Decoration.replace({
        widget: new CommentBadge(doc.sliceString(item.from, item.to), item.block),
        block: item.block,
      });
      decos.push(deco.range(item.from, item.to));
      atomic.push(deco.range(item.from, item.to));
      continue;
    }
    // 原生 HTML：整块按原文显示，只加行类与行首标注。
    let pos = item.from;
    while (pos <= item.to) {
      const line = doc.lineAt(pos);
      decos.push(
        Decoration.line({ attributes: { class: "cm-ink-html" } }).range(line.from),
      );
      if (line.to >= item.to) break;
      pos = line.to + 1;
    }
    decos.push(
      Decoration.widget({ widget: new HtmlLabel(), side: -1 }).range(item.from),
    );
  }
  return {
    items,
    decos: Decoration.set(decos, true),
    atomic: Decoration.set(atomic, true),
  };
}

const htmlField = StateField.define<HtmlState>({
  create: (state) => build(state, collect(editorModelOf(state))),
  update: (value, tr) => {
    const modeToggled =
      tr.startState.facet(sourceMode) !== tr.state.facet(sourceMode) ||
      tr.startState.facet(preserveRaw) !== tr.state.facet(preserveRaw);
    // 只读态切换影响「编辑」入口是否可用（死控件规避），同样需要重建 widget。
    const readOnlyToggled = tr.startState.readOnly !== tr.state.readOnly;
    // 模型随 docChanged 同步重建（无后台 parse 完成事件）；模型身份变化也重扫。
    if (
      tr.docChanged ||
      modeToggled ||
      readOnlyToggled ||
      tr.startState.field(editorModelField, false) !== tr.state.field(editorModelField, false)
    ) {
      return build(tr.state, collect(editorModelOf(tr.state)));
    }
    if (!tr.startState.selection.eq(tr.state.selection)) {
      return build(tr.state, value.items);
    }
    return value;
  },
});

/**
 * 相邻行内注释的命中：区间取**半开**（`from <= pos < to`）并优先精确 `from` 命中——
 * 闭区间 + `find()` 取第一个会让「点第二个徽记展开第一个」。
 */
function pickComment(state: EditorState, pos: number): Item | undefined {
  const items = state.field(htmlField).items;
  const exact = items.find((i) => i.kind === "comment" && pos === i.from);
  return exact ?? items.find((i) => i.kind === "comment" && pos >= i.from && pos < i.to);
}

/** HTML 注释折叠 + 原生 HTML 标注扩展（DocEditor 装配）。 */
export function htmlBlocksExtension(): Extension {
  return [
    editorModelField,
    htmlField,
    EditorView.decorations.from(htmlField, (value) => value.decos),
    EditorView.atomicRanges.of((view) => view.state.field(htmlField).atomic),
  ];
}

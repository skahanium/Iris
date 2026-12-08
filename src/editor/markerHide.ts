// 语法标记显隐（v0.7.0 S1；spec §3.1 v0.43 / ADR-0027）。
//
// 契约要点（逐条对应 spec §3.1 的可实现口径）：
// - 覆盖标记：ATX 标题的 `#`（H1–H6）、Setext 下划线行、强调符 `*` / `_`（含 `**` / `__`）、
//   行内代码反引号、围栏 ```` ``` ```` 与 info string、引用 `>`、列表标记、分割线。
// - 不隐藏：硬换行（行尾两空格 / 反斜杠）、转义符与实体——隐藏会让所见与保存字节不一致，
//   或让 `\*` 与 `*` 无法区分。
// - 判据：**严格 overlap**（选区与标记所属结构有交集才算进入；边界相接不算，
//   方向键经过不塌陷）。进入后展开该结构的全部标记，离开即隐身。
// - 源码模式（`sourceMode`）与索引不可用逃生舱（`preserveRaw`）：一律原文。
// - 让位：表格块 / 表题注 / 脚注定义块 / callout / 图片 / 交叉引用 / 脚注引用（dialect）
//   与公式 / mermaid（longform）已由既有 widget 替换，本层不叠加装饰，避免同一区间被
//   两个 replace 装饰覆盖。
// - 原子性：隐身标记进 `atomicRanges`，光标不可落入。
// - 性能：标记区间只在 docChanged / 模式切换时重扫语法树；选区变化只重排既有区间，
//   不重新解析全文（与 longformDecor / tableViews 的三阶段口径一致）。
//
// 实现约束：CM6 规定 block 级替换装饰必须来自 StateField；本层的替换都是行内区间
// （整行内容的分割线 / Setext 下划线也保留行本身），但仍用 StateField 以便
// `atomicRanges` 能读到同一份区间。

import { ensureSyntaxTree, syntaxTree } from "@codemirror/language";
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
import { dialectField } from "./dialectField";
import { longformRangesOf } from "./longformDecor";
import { decodeEntity } from "./tableCellInline";
import { frontmatterRangeOf } from "./frontmatterFold";

/** 语法树节点类型：从 syntaxTree 推断，不引 `@lezer/common`（isolated 下非直接依赖不可解析）。 */
type SyntaxNode = ReturnType<ReturnType<typeof syntaxTree>["resolveInner"]>;

/** 需要显隐的标记节点。 */
const MARKER_NAMES: ReadonlySet<string> = new Set([
  "HeaderMark",
  "EmphasisMark",
  "CodeMark",
  "CodeInfo",
  "QuoteMark",
  "ListMark",
  "StrikethroughMark",
]);

/** 「光标所在结构」：标记的显隐以这些节点为判据。 */
const OWNER_NAMES: ReadonlySet<string> = new Set([
  "ATXHeading1",
  "ATXHeading2",
  "ATXHeading3",
  "ATXHeading4",
  "ATXHeading5",
  "ATXHeading6",
  "SetextHeading1",
  "SetextHeading2",
  "Emphasis",
  "StrongEmphasis",
  "Strikethrough",
  "InlineCode",
  "FencedCode",
  "CodeBlock",
  "Blockquote",
  "ListItem",
]);

/** 链接 / 图片语法由 linkDisplay 与 longformViews 负责，本层不碰。 */
const SKIP_ANCESTORS: ReadonlySet<string> = new Set(["Link", "Image"]);

interface Marker {
  from: number;
  to: number;
  /** 所属结构区间（光标进入判据）。 */
  ownerFrom: number;
  ownerTo: number;
  /** 整行隐身（含行尾换行）：Setext 下划线行用，避免只隐藏文本后留下空行。 */
  block: boolean;
  /** `marker` = 语法标记隐身；`task` = 任务列表复选框（只读呈现）；`entity` = 实体解码呈现。 */
  kind: "marker" | "task" | "entity";
  /** 任务列表的勾选状态（只读，不写回）。 */
  checked: boolean;
  /** 实体解码后的文本（`kind === "entity"`）。 */
  text: string;
  /**
   * 是否登记为原子区间。语法标记与任务复选框为 true（光标不可落入）；
   * 实体与自动链接尖括号为 false——它们的所属结构取节点自身，若再设原子区间，
   * 光标永远进不去、源码无法编辑。
   */
  atomic: boolean;
}

/** 实体解码后的呈现（spec §2.7.1：实体按 §2.7 解码口径显示为字符）。 */
class EntityText extends WidgetType {
  constructor(readonly text: string) {
    super();
  }

  eq(other: EntityText): boolean {
    return other.text === this.text;
  }

  ignoreEvent(): boolean {
    return false;
  }

  toDOM(): HTMLElement {
    const span = document.createElement("span");
    span.textContent = this.text;
    return span;
  }
}

/** 任务列表复选框：只读呈现，勾选状态不写回（改动需切源码模式，spec §2.7.1）。 */
class TaskCheckbox extends WidgetType {
  constructor(readonly checked: boolean) {
    super();
  }

  eq(other: TaskCheckbox): boolean {
    return other.checked === this.checked;
  }

  ignoreEvent(): boolean {
    return false;
  }

  toDOM(): HTMLElement {
    const span = document.createElement("span");
    span.className = "cm-ink-task-box";
    span.textContent = this.checked ? "☑" : "☐";
    span.title = "任务列表（只读）：勾选状态不写回，改动请切源码模式";
    span.setAttribute("role", "img");
    span.setAttribute(
      "aria-label",
      this.checked ? "任务已完成（只读）" : "任务未完成（只读）",
    );
    return span;
  }
}

interface MarkerState {
  markers: Marker[];
  decos: DecorationSet;
  atomic: DecorationSet;
}

interface Span {
  from: number;
  to: number;
}

/** 已被既有装饰层替换的区间（本层必须让位）。 */
function claimedRanges(state: EditorState): Span[] {
  const out: Span[] = [];
  const dialect = state.field(dialectField, false);
  if (dialect) {
    for (const b of dialect.tableBlocks) out.push({ from: b.from, to: b.to });
    for (const t of dialect.tables) out.push({ from: t.from, to: t.to });
    for (const f of dialect.footnotes) out.push({ from: f.from, to: f.to });
    for (const c of dialect.callouts) out.push({ from: c.from, to: c.to });
    for (const i of dialect.images) out.push({ from: i.from, to: i.to });
    for (const x of dialect.crossrefs) out.push({ from: x.from, to: x.to });
    for (const r of dialect.footnoteRefs) out.push({ from: r.from, to: r.to });
  }
  for (const r of longformRangesOf(state)) out.push({ from: r.from, to: r.to });
  // frontmatter 区间不参与标记显隐（spec §3.1 v0.44）：无论折叠还是展开都让位。
  const fm = frontmatterRangeOf(state);
  if (fm) out.push({ from: fm.from, to: fm.to });
  out.sort((a, b) => a.from - b.from);
  return out;
}

function ownerOf(node: SyntaxNode): Span | null {
  for (let a: SyntaxNode | null = node.parent; a; a = a.parent) {
    if (OWNER_NAMES.has(a.name)) return { from: a.from, to: a.to };
  }
  return null;
}

function hasSkipAncestor(node: SyntaxNode): boolean {
  for (let a: SyntaxNode | null = node.parent; a; a = a.parent) {
    if (SKIP_ANCESTORS.has(a.name)) return true;
  }
  return false;
}

/** 全文档标记区间（docChanged / 模式切换时重算）。 */
function collect(state: EditorState): Marker[] {
  const doc = state.doc;
  // 语法树可能只解析到视口附近；本层是 StateField，需要覆盖全文，故先尝试补齐。
  const tree = ensureSyntaxTree(state, doc.length, 50) ?? syntaxTree(state);
  const claimed = claimedRanges(state);
  const out: Marker[] = [];
  let cursor = 0;

  const pushRaw = (
    from: number,
    to: number,
    owner: Span,
    block: boolean,
    kind: "marker" | "task" | "entity" = "marker",
    checked = false,
    text = "",
    atomic = true,
  ): void => {
    if (to <= from) return;
    // 让位：与既有 widget 区间相交即跳过（claimed 按 from 升序，cursor 单向前进）。
    while (cursor < claimed.length && claimed[cursor].to <= from) cursor += 1;
    for (let j = cursor; j < claimed.length && claimed[j].from < to; j += 1) {
      if (claimed[j].to > from) return;
    }
    out.push({
      from,
      to,
      ownerFrom: owner.from,
      ownerTo: owner.to,
      block,
      kind,
      checked,
      text,
      atomic,
    });
  };

  /**
   * 行内标记：吸收其后的空白（`# ` / `> ` / `- `），否则隐藏后正文会多出前导空格。
   * **只对标题 / 引用 / 列表标记生效**——行内代码的反引号之后的空白属于代码内容
   * （`` `  x` `` 的前导空格是数据，吞掉会改所见）。
   */
  const ABSORB_TRAILING: ReadonlySet<string> = new Set([
    "HeaderMark",
    "QuoteMark",
    "ListMark",
  ]);
  const push = (from: number, to: number, owner: Span, name = ""): void => {
    if (ABSORB_TRAILING.has(name)) {
      while (to < owner.to && to < doc.length) {
        const ch = doc.sliceString(to, to + 1);
        if (ch !== " " && ch !== "\t") break;
        to += 1;
      }
    }
    pushRaw(from, to, owner, false);
  };

  tree.iterate({
    enter: (ref) => {
      const name = ref.name;
      if (name === "HorizontalRule") {
        // 所属结构取自身且**不设原子**（spec §3.1 v0.44）：否则光标永远进不去，
        // 源码模式下也只剩边界可停。
        pushRaw(ref.from, ref.to, { from: ref.from, to: ref.to }, false, "marker", false, "", false);
        return;
      }
      if (name === "SetextHeading1" || name === "SetextHeading2") {
        const line = doc.lineAt(ref.to);
        // 下划线行整行隐身（含行尾换行）：只隐藏文本会留下一个空行。
        const nextFrom = line.to < doc.length ? line.to + 1 : doc.length;
        pushRaw(line.from, nextFrom, { from: ref.from, to: ref.to }, true);
        return;
      }
      if (name === "Entity") {
        // 实体：按 §2.7 解码口径显示为字符。所属结构取节点自身（不是段落），
        // 且不进 atomicRanges——否则光标进不去、源码永远无法编辑。
        const self = { from: ref.from, to: ref.to };
        const raw = doc.sliceString(ref.from, ref.to);
        pushRaw(ref.from, ref.to, self, false, "entity", false, decodeEntity(raw), false);
        return;
      }
      if (name === "Autolink") {
        // `<url>` 形式的尖括号按 §3.1 显隐；GFM 裸 URL 没有标记可隐（链接呈现由
        // typography 的 tags.url → cm-ink-url 负责）。所属结构取节点自身、不进原子区间。
        const src = doc.sliceString(ref.from, ref.to);
        if (src.startsWith("<") && src.endsWith(">") && src.length > 2) {
          const self = { from: ref.from, to: ref.to };
          pushRaw(ref.from, ref.from + 1, self, false, "marker", false, "", false);
          pushRaw(ref.to - 1, ref.to, self, false, "marker", false, "", false);
        }
        return;
      }
      if (name === "TaskMarker") {
        // 任务列表 `[ ]` / `[x]`：只读复选框呈现，勾选不写回。
        const owner = ownerOf(ref.node) ?? { from: ref.from, to: ref.to };
        const raw = doc.sliceString(ref.from, ref.to);
        pushRaw(ref.from, ref.to, owner, false, "task", /\[x\]/i.test(raw));
        return;
      }
      if (!MARKER_NAMES.has(name)) return;
      const node = ref.node;
      if (hasSkipAncestor(node)) return;
      const owner = ownerOf(node);
      if (!owner) return;
      push(ref.from, ref.to, owner, name);
    },
  });
  return out;
}

/** 选区是否严格重叠标记所属结构（边界相接不算进入）。 */
function entered(state: EditorState, m: Marker): boolean {
  for (const r of state.selection.ranges) {
    if (r.from < m.ownerTo && r.to > m.ownerFrom) return true;
  }
  return false;
}

function build(state: EditorState, markers: Marker[]): MarkerState {
  if (state.facet(sourceMode) || state.facet(preserveRaw)) {
    return { markers, decos: Decoration.none, atomic: Decoration.none };
  }
  const decos: Array<Range<Decoration>> = [];
  const atomic: Array<Range<Decoration>> = [];
  for (const m of markers) {
    if (entered(state, m)) continue;
    if (m.kind === "task") {
      const box = Decoration.replace({ widget: new TaskCheckbox(m.checked) });
      decos.push(box.range(m.from, m.to));
      if (m.atomic) atomic.push(box.range(m.from, m.to));
      continue;
    }
    if (m.kind === "entity") {
      const ent = Decoration.replace({ widget: new EntityText(m.text) });
      decos.push(ent.range(m.from, m.to));
      if (m.atomic) atomic.push(ent.range(m.from, m.to));
      continue;
    }
    const deco = Decoration.replace(m.block ? { block: true } : {});
    decos.push(deco.range(m.from, m.to));
    // 整行替换由 CM6 的 block widget 语义处理光标，不重复登记为原子区间。
    if (!m.block && m.atomic) atomic.push(deco.range(m.from, m.to));
  }
  return {
    markers,
    decos: Decoration.set(decos, true),
    atomic: Decoration.set(atomic, true),
  };
}

const markerField = StateField.define<MarkerState>({
  create: (state) => build(state, collect(state)),
  update: (value, tr) => {
    const modeToggled =
      tr.startState.facet(sourceMode) !== tr.state.facet(sourceMode) ||
      tr.startState.facet(preserveRaw) !== tr.state.facet(preserveRaw);
    if (tr.docChanged || modeToggled) return build(tr.state, collect(tr.state));
    // 后台解析完成时 `parseWorker` 会 dispatch `Language.setState` 事务（docChanged=false、
    // 选区不变），那一刻语法树身份变化——不重扫就会让「超时后只解析了前缀」的标记
    // 永远停在旧状态（v0.7.0 的长文档静默失效）。
    if (syntaxTree(tr.startState) !== syntaxTree(tr.state)) {
      return build(tr.state, collect(tr.state));
    }
    if (!tr.startState.selection.eq(tr.state.selection)) {
      return build(tr.state, value.markers);
    }
    return value;
  },
});

/** 标记显隐装饰扩展（DocEditor 装配）。 */
export function markerHideExtension(): Extension {
  return [
    markerField,
    EditorView.decorations.from(markerField, (value) => value.decos),
    EditorView.atomicRanges.of((view) => view.state.field(markerField).atomic),
  ];
}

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
import { decodeEntity } from "./tableCellInline";
import { frontmatterRangeOf } from "./frontmatterFold";
import { FoldGapWidget } from "./foldGap";
import { viewsReplacedRanges } from "./longformViews";
import { tablesReplacedRanges } from "./tableViews";
import { linkDisplayReplacedRanges } from "./linkDisplay";
import { longformReplacedRanges } from "./longformDecor";
import { replacedRangesOf } from "./replacedRanges";

/** 语法树节点类型：从 syntaxTree 推断，不引 `@lezer/common`（isolated 下非直接依赖不可解析）。 */
type SyntaxNode = ReturnType<ReturnType<typeof syntaxTree>["resolveInner"]>;

/** 围栏行（``` / ~~~ 开头）：整行折叠的判据。 */
const FENCE_RE = /^\s*(?:```|~~~)/;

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

interface Marker {
  from: number;
  to: number;
  /** 所属结构区间（光标进入判据）。 */
  ownerFrom: number;
  ownerTo: number;
  /** 整行隐身（含行尾换行）：Setext 下划线行用，避免只隐藏文本后留下空行。 */
  block: boolean;
  /** `marker` = 语法标记隐身；`task` = 任务列表复选框（只读呈现）；`entity` = 实体解码呈现。 */
  kind: "marker" | "task" | "entity" | "fold";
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

/**
 * 已被既有装饰层替换的区间（本层必须让位）。
 *
 * v0.7.1 S3：改为从各层**自己的装饰集**里取「当前真正 replace 的区间」，不再 claim
 * dialect 数组的整段——callout 只替换每行 `> ` 前缀与首行 `[!type]`、链接只替换 `[`
 * 与 `](目标)`、脚注定义块光标在外才整块折叠；callout 正文 / 链接 label / 脚注正文
 * 因此恢复显隐（spec §3.1 v0.44 让位规则）。
 *
 * 依赖扩展顺序：这些 field 在 DocEditor 里都排在 `markerHideExtension()` 之前，CM6 按
 * 字段创建顺序更新，故 `tr.state.field(...)` 读到的是本事务的新值。
 */
/**
 * 其它层**当前实际替换**的区间 + frontmatter，按 `from` 升序。
 *
 * 导出让 `htmlBlocks` 复用——后者此前逐字复制了这段四 accessor + frontmatter 的逻辑
 * （`htmlBlocks.ts:126-136`），两份会随任一侧改动而漂移。
 */
export function claimedRanges(state: EditorState): Span[] {
  const out: Span[] = [];
  for (const accessor of [
    viewsReplacedRanges,
    tablesReplacedRanges,
    linkDisplayReplacedRanges,
    longformReplacedRanges,
  ]) {
    for (const r of accessor(state)) out.push(r);
  }
  // frontmatter 区间不参与标记显隐（spec §3.1 v0.44）：无论折叠还是展开都让位。
  const fm = frontmatterRangeOf(state);
  if (fm) out.push({ from: fm.from, to: fm.to });
  out.sort((a, b) => a.from - b.from);
  return out;
}

/**
 * 让位判定游标：`claimed` 按 `from` 升序，调用方也按 `from` 升序消费时整体 O(n+m)。
 * `htmlBlocks` 此前对每个 item 做一次 `claimed.some(...)` 线性扫。
 */
export function makeClaimedBy(claimed: Span[]): (from: number, to: number) => boolean {
  let cursor = 0;
  return (from, to) => {
    while (cursor < claimed.length && claimed[cursor].to <= from) cursor += 1;
    for (let j = cursor; j < claimed.length && claimed[j].from < to; j += 1) {
      if (claimed[j].to > from) return true;
    }
    return false;
  };
}

function ownerOf(node: SyntaxNode): Span | null {
  for (let a: SyntaxNode | null = node.parent; a; a = a.parent) {
    if (OWNER_NAMES.has(a.name)) return { from: a.from, to: a.to };
  }
  return null;
}

/** 全文档标记区间（docChanged / 模式切换时重算）。 */
function collect(state: EditorState): Marker[] {
  const doc = state.doc;
  // 语法树可能只解析到视口附近；本层是 StateField，需要覆盖全文，故先尝试补齐。
  const tree = ensureSyntaxTree(state, doc.length, 50) ?? syntaxTree(state);
  const out: Marker[] = [];

  const pushRaw = (
    from: number,
    to: number,
    owner: Span,
    block: boolean,
    kind: "marker" | "task" | "entity" | "fold" = "marker",
    checked = false,
    text = "",
    atomic = true,
  ): void => {
    if (to <= from) return;
    // 注意：**不在收集期做让位过滤**——让位区间随选区变化（表格 / 脚注折叠 / callout
    // 前缀），而选区变化时本层只从缓存 markers 重排、不重扫语法树（性能契约）。若在
    // 收集期过滤，「光标进入表格后表格不再替换」时单元格里的标记会永远缺席
    // （v0.7.1 S3 实测）。让位判定放在 `build()`。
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
  /**
   * 整行折叠（v0.7.1 S6）：区间取 `[line.from, line.to]`——**不含行尾换行**。
   * CM6 会丢弃紧跟 block replace 之后那一行的行装饰（含换行折叠时后一行丢排版类）；
   * 不含换行 + 零高占位 widget（`FoldGapWidget`）则既不留空行、也不影响后一行。
   */
  const pushFold = (from: number, to: number, owner: Span): void => {
    if (to <= from) return;
    out.push({
      from,
      to,
      ownerFrom: owner.from,
      ownerTo: owner.to,
      block: true,
      kind: "fold",
      checked: false,
      text: "",
      atomic: false,
    });
  };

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
      if (name === "FencedCode") {
        // 围栏行整行折叠（含换行）：只隐藏 ``` 与 info string 会留下空行（v0.7.1 S4；
        // spec §2.7.1「围栏行隐藏后不得留下空行」）。围栏内的 CodeMark / CodeInfo 由
        // 整行折叠覆盖，故不再单独收集（`return false` 不下钻）。
        const owner = { from: ref.from, to: ref.to };
        const first = doc.lineAt(ref.from);
        const last = doc.lineAt(Math.max(ref.from, ref.to - 1));
        if (FENCE_RE.test(first.text)) pushFold(first.from, first.to, owner);
        if (last.number !== first.number && FENCE_RE.test(last.text)) {
          pushFold(last.from, last.to, owner);
        }
        return false;
      }
      if (name === "HorizontalRule") {
        // 所属结构取自身且**不设原子**（spec §3.1 v0.44）：否则光标永远进不去，
        // 源码模式下也只剩边界可停。
        pushRaw(ref.from, ref.to, { from: ref.from, to: ref.to }, false, "marker", false, "", false);
        return;
      }
      if (name === "SetextHeading1" || name === "SetextHeading2") {
        const line = doc.lineAt(ref.to);
        // 下划线行整行折叠（不含换行 + 零高占位，见 pushFold 的说明）。
        pushFold(line.from, line.to, { from: ref.from, to: ref.to });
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
      const owner = ownerOf(ref.node);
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
  // 让位：与其它层**当前实际替换**的区间相交即跳过（claimed 按 from 升序，
  // markers 也按 from 升序，cursor 单向前进）。
  const claimedBy = makeClaimedBy(claimedRanges(state));
  const decos: Array<Range<Decoration>> = [];
  const atomic: Array<Range<Decoration>> = [];
  for (const m of markers) {
    if (entered(state, m)) continue;
    if (claimedBy(m.from, m.to)) continue;
    if (m.kind === "fold") {
      // 整行折叠：零高占位 widget，不进 atomicRanges（光标进入结构时本层整体让位）。
      const gap = Decoration.replace({ block: true, widget: new FoldGapWidget() });
      decos.push(gap.range(m.from, m.to));
      continue;
    }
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

/**
 * 本层当前实际替换的区间（与其它层的 `xxxReplacedRanges` 同口径）。
 *
 * 供测试断言「长文档后台解析完成后重建」等**不依赖视口**的行为：DOM 断言受 jsdom
 * 视口限制（远端行不在 DOM 里），读装饰集才能断言全文。
 */
export function markerReplacedRanges(state: EditorState): Span[] {
  return replacedRangesOf(state.field(markerField).decos, state.doc.length);
}

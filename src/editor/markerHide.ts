// 语法标记显隐（v0.7.0 S1；spec §3.1 v0.43 / ADR-0027）。
//
// 契约要点（逐条对应 spec §3.1 的可实现口径）：
// - 覆盖标记：ATX 标题的 `#`（H1–H6）、Setext 下划线行、强调符 `*` / `_`（含 `**` / `__`）、
//   行内代码反引号、围栏 ```` ``` ```` 与 info string、引用 `>`、列表标记、分割线。
// - 不隐藏：硬换行（行尾两空格 / 反斜杠）、转义符与实体——隐藏会让所见与保存字节不一致，
//   或让 `\*` 与 `*` 无法区分。
// - 判据：**严格 overlap**（选区与标记所属结构有交集才算进入；边界相接不算，
//   方向键经过不塌陷）。进入后展开该结构的全部标记，离开即隐身。
// - 列表（v0.11.20，ADR-0039）：列表标记隐身时以**符号 / 编号 widget** 呈现（无序 `•`、
//   有序按列表起始号连续编号并沿用首项分隔符、任务项让位给复选框）；替换区间向前吸收
//   行首缩进、向后吸收标记后空白。列表项**续行**的行首缩进在渲染模式恒隐（结构空白，
//   不受「光标进入即展开」影响），源码模式 / `preserveRaw` 显形。
// - 源码模式（`sourceMode`）与索引不可用逃生舱（`preserveRaw`）：一律原文。
// - 让位：表格块 / 表题注 / 脚注定义块 / callout / 图片 / 交叉引用 / 脚注引用（dialect）
//   与公式 / mermaid（longform）已由既有 widget 替换，本层不叠加装饰，避免同一区间被
//   两个 replace 装饰覆盖。
//   **本层不消费模型层结构占位**（`structuralClaims.structuralClaimRanges`）：那是
//   公式层 / 链接层 / 图片 widget 的让位口径（spec §3.1「模型层结构占位优先」）。
//   标记显隐仍按「光标所在结构」判（spec §3.1 v0.44：所属结构取标题 / 强调 / 行内代码 /
//   围栏 / 引用 / 列表项 / 分割线），表格不在其中——若让位给结构占位，光标进入表格
//   源码态时单元格内的 `**` 会从隐身变成可见，是用户可见的渲染变化且无契约依据。
// - 原子性：隐身标记进 `atomicRanges`，光标不可落入。
// - 性能：标记区间只在 docChanged / 模式切换时重扫语法树；选区变化只重排既有区间，
//   不重新解析全文（与 longformDecor / tableViews 的三阶段口径一致）。
//
// 实现约束：CM6 规定 block 级替换装饰必须来自 StateField；本层的替换都是行内区间
// （整行内容的分割线 / Setext 下划线也保留行本身），但仍用 StateField 以便
// `atomicRanges` 能读到同一份区间。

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
import { blockIdsReplacedRanges, sourceMode } from "./blockIds";
import { editorModelField, editorModelOf } from "./editorModel";
import { preserveRaw } from "./linkDisplay";
import { decodeEntity } from "./htmlEntities";
import { frontmatterRangeOf } from "./frontmatterFold";
import { FoldGapWidget } from "./foldGap";
import { viewsReplacedRanges } from "./longformViews";
import { tablesReplacedRanges } from "./tableViews";
import { linkDisplayReplacedRanges } from "./linkDisplay";
import { longformReplacedRanges } from "./longformDecor";
import { irisBlockReplacedRanges } from "./irisBlockDecor";
import { replacedRangesOf } from "./replacedRanges";
import { isDragging, rangeExpandsInline } from "./selectionFreeze";
import { isBlankLine } from "./blankLine";

/** 语法树节点类型：从 syntaxTree 推断，不引 `@lezer/common`（isolated 下非直接依赖不可解析）。 */
type SyntaxNode = ReturnType<import("./editorModel").EditorModel["tree"]["resolveInner"]>;

/** 行内缩进字符：列表缩进只认 ASCII 空格与制表符（与 Lezer 的 `space()` 同口径）。 */
function isIndentChar(ch: string): boolean {
  return ch === " " || ch === "\t";
}

/** 列表项里按原文呈现、不参与「续行缩进隐身」的块。 */
const OPAQUE_IN_LIST: ReadonlySet<string> = new Set([
  "FencedCode",
  "CodeBlock",
  "HTMLBlock",
  "Table",
]);

/** 需要显隐的标记节点。列表标记（`ListMark`）由 `ListItem` 分支处理（v0.11.20），不在此列。 */
const MARKER_NAMES: ReadonlySet<string> = new Set([
  "HeaderMark",
  "EmphasisMark",
  "CodeMark",
  "CodeInfo",
  "QuoteMark",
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
  /** 所属结构是否**行内**结构（强调 / 行内代码 / 删除线）——范围选区只对行内结构按需展开。 */
  ownerInline: boolean;
  /** 整行隐身（含行尾换行）：Setext 下划线行用，避免只隐藏文本后留下空行。 */
  block: boolean;
  /**
   * `marker` = 语法标记隐身；`task` = 任务列表复选框（点击切换）；`entity` = 实体解码呈现；
   * `list` = 列表标记隐身并以符号 / 编号 widget 呈现（v0.11.20）；`listIndent` = 列表项
   * 续行的行首缩进（渲染模式恒隐）。
   */
  kind: "marker" | "task" | "entity" | "fold" | "list" | "listIndent";
  /** 任务列表的勾选状态（点击复选框原地切换，v0.15.0 阶段 3）。 */
  checked: boolean;
  /** 实体解码后的文本（`kind === "entity"`）；列表标记的显示文本（`kind === "list"`，如 `•` / `1.`）。 */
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

/**
 * 点击任务列表复选框原地切换 `[ ]` ↔ `[x]`（v0.15.0 阶段 3，spec §3.1；M-17）。
 *
 * 只替换方括号内的单字符，保留缩进与容器前缀（引用 / 列表标记原样）；一次 CM6 事务
 * 进入撤销栈并触发自动保存。只读态、IME 组合期间、源码模式 / preserveRaw 不切换。
 */
export function toggleTaskCheckbox(view: EditorView, from: number): boolean {
  const state = view.state;
  if (state.readOnly || view.composing) return false;
  if (state.facet(sourceMode) || state.facet(preserveRaw)) return false;
  if (from < 0 || from + 3 > state.doc.length) return false;
  const marker = state.sliceDoc(from, from + 3);
  if (!/^\[[ xX]\]$/.test(marker)) return false;
  const insert = marker[1] === " " ? "x" : " ";
  view.dispatch({
    changes: { from: from + 1, to: from + 2, insert },
    userEvent: "input",
  });
  return true;
}

/** 任务列表复选框：点击原地切换（spec §3.1；v0.15.0 M-17）。 */
class TaskCheckbox extends WidgetType {
  constructor(
    readonly checked: boolean,
    readonly from: number,
  ) {
    super();
  }

  eq(other: TaskCheckbox): boolean {
    return other.checked === this.checked && other.from === this.from;
  }

  ignoreEvent(): boolean {
    return false;
  }

  toDOM(view: EditorView): HTMLElement {
    const span = document.createElement("span");
    span.className = "cm-ink-task-box";
    span.textContent = this.checked ? "☑" : "☐";
    span.title = "点击切换任务完成状态";
    span.setAttribute("role", "checkbox");
    span.setAttribute("aria-checked", this.checked ? "true" : "false");
    span.setAttribute("aria-label", this.checked ? "任务已完成" : "任务未完成");
    span.addEventListener("mousedown", (e) => {
      // 不让编辑器把指针点击映射成光标落入原子区间 / 启动选区拖拽。
      e.preventDefault();
      e.stopPropagation();
    });
    span.addEventListener("click", (e) => {
      if (e.button !== 0) return;
      e.preventDefault();
      e.stopPropagation();
      if (toggleTaskCheckbox(view, this.from)) return;
      // 兜底：装饰位置若因映射滞后，按 DOM 位置再探测一次标记起点。
      const at = view.posAtDOM(span);
      for (const pos of [at - 1, at]) {
        if (pos >= 0 && toggleTaskCheckbox(view, pos)) return;
      }
    });
    return span;
  }
}

/**
 * 列表标记列的呈现（v0.11.20，ADR-0039）：无序 `•` / 有序 `N.` / `N)`。
 * 纯视觉（`aria-hidden`），源码标记仍在文档里；样式在 `editor.css` 的标记列规则。
 */
class ListMarkerWidget extends WidgetType {
  constructor(readonly label: string) {
    super();
  }

  eq(other: ListMarkerWidget): boolean {
    return other.label === this.label;
  }

  ignoreEvent(): boolean {
    return false;
  }

  toDOM(): HTMLElement {
    const span = document.createElement("span");
    span.className = this.label === "•" ? "cm-ink-li-mark" : "cm-ink-li-num";
    span.textContent = this.label;
    span.setAttribute("aria-hidden", "true");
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
 * 其它层**当前实际替换**的区间 + frontmatter，按 `from` 升序（「装饰层实际 replace」
 * 口径，本层必须让位）。
 *
 * v0.7.1 S3：从各层**自己的装饰集**里取「当前真正 replace 的区间」，不再 claim dialect
 * 数组的整段——callout 只替换每行 `> ` 前缀与首行 `[!type]`、链接只替换 `[` 与
 * `](目标)`、脚注定义块光标在外才整块折叠；callout 正文 / 链接 label / 脚注正文因此
 * 恢复显隐（spec §3.1 v0.44 让位规则）。
 *
 * 依赖扩展顺序：这些 field 在 DocEditor 里都排在 `markerHideExtension()` 之前，CM6 按
 * 字段创建顺序更新，故 `tr.state.field(...)` 读到的是本事务的新值。
 * 导出让 `htmlBlocks` 复用——此前那里逐字复制了同一段四 accessor + frontmatter 逻辑。
 */
export function claimedRanges(state: EditorState): Span[] {
  const out: Span[] = [];
  for (const accessor of [
    blockIdsReplacedRanges,
    viewsReplacedRanges,
    tablesReplacedRanges,
    linkDisplayReplacedRanges,
    longformReplacedRanges,
    irisBlockReplacedRanges,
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

/** 所属结构：区间 + 是否行内结构。 */
type Owner = Span & { inline: boolean };

/** 行内结构：范围选区完整落在其内（含端点）时按需展开（spec §3.1「范围选区不展开沿途标记」）。 */
const INLINE_OWNER_NAMES: ReadonlySet<string> = new Set([
  "Emphasis",
  "StrongEmphasis",
  "Strikethrough",
  "InlineCode",
]);

function ownerOf(node: SyntaxNode): Owner | null {
  for (let a: SyntaxNode | null = node.parent; a; a = a.parent) {
    if (OWNER_NAMES.has(a.name)) {
      return { from: a.from, to: a.to, inline: INLINE_OWNER_NAMES.has(a.name) };
    }
  }
  return null;
}

/** 全文档标记区间（docChanged / 模式切换时重算）。 */
function collect(state: EditorState): Marker[] {
  const doc = state.doc;
  // B2：读 EditorModel 的同一次 parse 树（全文；不再 ensureSyntaxTree）。
  const model = editorModelOf(state);
  const tree = model.tree;
  const out: Marker[] = [];
  /** 树里已有的 HorizontalRule 区间（A52：IR 合成的分割线不能与之重复）。 */
  const treeThematic: Span[] = [];

  const pushRaw = (
    from: number,
    to: number,
    owner: Owner,
    block: boolean,
    kind: Marker["kind"] = "marker",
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
      ownerInline: owner.inline,
      block,
      kind,
      checked,
      text,
      atomic,
    });
  };

  /**
   * 行内标记：吸收其后的空白（`# ` / `> `），否则隐藏后正文会多出前导空格。
   * **只对标题 / 引用标记生效**——行内代码的反引号之后的空白属于代码内容
   * （`` `  x` `` 的前导空格是数据，吞掉会改所见）；列表标记在 `collectListItem` 里
   * 单独处理（v0.11.20）。
   */
  const ABSORB_TRAILING: ReadonlySet<string> = new Set([
    "HeaderMark",
    "QuoteMark",
  ]);
  /**
   * 整行折叠（v0.7.1 S6）：区间取 `[line.from, line.to]`——**不含行尾换行**。
   * CM6 会丢弃紧跟 block replace 之后那一行的行装饰（含换行折叠时后一行丢排版类）；
   * 不含换行 + 零高占位 widget（`FoldGapWidget`）则既不留空行、也不影响后一行。
   */
  const pushFold = (from: number, to: number, owner: Owner): void => {
    if (to <= from) return;
    out.push({
      from,
      to,
      ownerFrom: owner.from,
      ownerTo: owner.to,
      ownerInline: false,
      block: true,
      kind: "fold",
      checked: false,
      text: "",
      atomic: false,
    });
  };

  const push = (from: number, to: number, owner: Owner, name = "", atomic = true): void => {
    if (ABSORB_TRAILING.has(name)) {
      while (to < owner.to && to < doc.length) {
        const ch = doc.sliceString(to, to + 1);
        if (ch !== " " && ch !== "\t") break;
        to += 1;
      }
    }
    pushRaw(from, to, owner, false, "marker", false, "", atomic);
  };

  /** 列表标记的显示文本：无序 `•`；有序 = 首项起始号 + 本项在兄弟中的下标，沿用首项分隔符。 */
  const listLabel = (item: SyntaxNode): string => {
    const list = item.parent;
    if (!list || list.name !== "OrderedList") return "•";
    let index = 0;
    for (let c = list.firstChild; c && c.from < item.from; c = c.nextSibling) {
      if (c.name === "ListItem") index += 1;
    }
    const firstMark = list.firstChild?.firstChild;
    const firstText =
      firstMark && firstMark.name === "ListMark" ? doc.sliceString(firstMark.from, firstMark.to) : "1.";
    const start = Number.parseInt(firstText, 10);
    const delim = firstText.endsWith(")") ? ")" : ".";
    return `${(Number.isFinite(start) ? start : 1) + index}${delim}`;
  };

  /**
   * 列表项（v0.11.20，ADR-0039）：首行标记 → 符号 / 编号 widget；续行的行首缩进 → 恒隐。
   *
   * 语法树形状（`@lezer/markdown`）：`ListItem` 的首个子节点是 `ListMark`（`-` / `*` / `+` /
   * `N.` / `N)`）；任务列表的 `[ ]` 被 TaskList 扩展包成 `Task` 节点放在 `ListItem` 下。
   * `ListItem.from` 在**基列**（列表上下文的缩进起点），标记可以再往右缩进 0–3 列。
   */
  const collectListItem = (item: SyntaxNode): void => {
    const mark = item.firstChild;
    if (!mark || mark.name !== "ListMark") return;
    const first = doc.lineAt(item.from);
    const owner: Owner = { from: item.from, to: item.to, inline: false };
    let isTask = false;
    for (let c = mark.nextSibling; c; c = c.nextSibling) {
      if (c.name === "Task") {
        isTask = true;
        break;
      }
    }
    // 区间 = 行首缩进 + 标记 + 标记后空白。引用前缀里的空白（`>   - a` 的 `>   `）已由
    // QuoteMark 吸收，从它之后算起，避免两个 replace 装饰重叠。
    let from = mark.from;
    const before = first.text.slice(0, mark.from - first.from);
    const gt = before.lastIndexOf(">");
    if (gt < 0 || !isBlankLine(before.slice(gt + 1))) {
      while (from > first.from && isIndentChar(doc.sliceString(from - 1, from))) from -= 1;
    }
    let to = mark.to;
    while (to < first.to && isIndentChar(doc.sliceString(to, to + 1))) to += 1;
    if (to <= from) return;
    // 任务项：标记列让给复选框，不画符号。
    if (isTask) pushRaw(from, to, owner, false);
    else pushRaw(from, to, owner, false, "list", false, listLabel(item));

    const last = doc.lineAt(item.to);
    for (let n = first.number + 1; n <= last.number; n += 1) {
      const line = doc.line(n);
      if (line.from >= item.to) break;
      let start = line.from;
      while (start < line.to && isIndentChar(doc.sliceString(start, start + 1))) start += 1;
      if (start >= line.to) continue; // 空行
      // 归属与例外：嵌套项的首行由嵌套项自己处理；代码 / HTML / 表格里的行按原文呈现。
      let nearest: SyntaxNode | null = null;
      let opaque = false;
      for (let a: SyntaxNode | null = tree.resolveInner(start, 1); a; a = a.parent) {
        if (a.name === "ListItem") {
          nearest = a;
          break;
        }
        if (OPAQUE_IN_LIST.has(a.name)) opaque = true;
      }
      if (opaque || !nearest || nearest.from !== item.from) continue;
      pushRaw(line.from, start, owner, false, "listIndent");
    }
  };

  tree.iterate({
    enter: (ref) => {
      const name = ref.name;
      if (name === "ListItem") {
        // 不 `return false`：任务复选框 / 实体 / 自动链接等子节点仍要下钻。
        collectListItem(ref.node);
      }
      if (name === "FencedCode") {
        // 围栏行整行折叠（含换行）：只隐藏 ``` 与 info string 会留下空行（v0.7.1 S4；
        // spec §2.7.1「围栏行隐藏后不得留下空行」）。围栏内的 CodeMark / CodeInfo 由
        // 整行折叠覆盖，故不再单独收集（`return false` 不下钻）。
        //
        // v0.15.0（M-12）：开闭行改由 `FencedCode` 的首 / 末 `CodeMark` **节点**定位，
        // 不再按行文本正则判——四反引号围栏里的 ```` ``` ```` 内容行、未闭合围栏的末行
        // 曾被误折叠；引用内围栏（`> ```js`）因行首是 `>` 而完全不折叠、残留 `> `。
        const owner: Owner = { from: ref.from, to: ref.to, inline: false };
        let openLine: number | null = null;
        let closeLine: number | null = null;
        for (let c = ref.node.firstChild; c; c = c.nextSibling) {
          if (c.name !== "CodeMark") continue;
          if (openLine === null) openLine = doc.lineAt(c.from).number;
          else closeLine = doc.lineAt(c.from).number;
        }
        if (openLine !== null) {
          const open = doc.line(openLine);
          pushFold(open.from, open.to, owner);
        }
        if (closeLine !== null && closeLine !== openLine) {
          const close = doc.line(closeLine);
          pushFold(close.from, close.to, owner);
        }
        return false;
      }
      if (name === "HorizontalRule") {
        // 所属结构取自身且**不设原子**（spec §3.1 v0.44）：否则光标永远进不去，
        // 源码模式下也只剩边界可停。
        treeThematic.push({ from: ref.from, to: ref.to });
        pushRaw(
          ref.from,
          ref.to,
          { from: ref.from, to: ref.to, inline: false },
          false,
          "marker",
          false,
          "",
          false,
        );
        return;
      }
      if (name === "SetextHeading1" || name === "SetextHeading2") {
        const line = doc.lineAt(ref.to);
        // 下划线行整行折叠（不含换行 + 零高占位，见 pushFold 的说明）。
        // v0.15.0（M-16）：下划线里的 `HeaderMark` 不再单独收集——否则同一区间会落
        // fold + marker 两个 replace。**这里仍要继续下钻**：标题正文里的行内标记
        // （强调 / 行内代码等）照常显隐，只有下划线那一个节点被跳过（见下方
        // `HeaderMark` 分支）。
        pushFold(line.from, line.to, { from: ref.from, to: ref.to, inline: false });
        return;
      }
      if (name === "Entity") {
        // 实体：按 §2.7 解码口径显示为字符。所属结构取节点自身（不是段落），
        // 且不进 atomicRanges——否则光标进不去、源码永远无法编辑。
        const self: Owner = { from: ref.from, to: ref.to, inline: false };
        const raw = doc.sliceString(ref.from, ref.to);
        pushRaw(ref.from, ref.to, self, false, "entity", false, decodeEntity(raw), false);
        return;
      }
      if (name === "Autolink") {
        // `<url>` 形式的尖括号按 §3.1 显隐；GFM 裸 URL 没有标记可隐（链接呈现由
        // typography 的 tags.url → cm-ink-url 负责）。所属结构取节点自身、不进原子区间。
        const src = doc.sliceString(ref.from, ref.to);
        if (src.startsWith("<") && src.endsWith(">") && src.length > 2) {
          const self: Owner = { from: ref.from, to: ref.to, inline: false };
          pushRaw(ref.from, ref.from + 1, self, false, "marker", false, "", false);
          pushRaw(ref.to - 1, ref.to, self, false, "marker", false, "", false);
        }
        return;
      }
      if (name === "TaskMarker") {
        // 任务列表 `[ ]` / `[x]`：复选框呈现，点击原地切换（v0.15.0 阶段 3）。
        const owner = ownerOf(ref.node) ?? { from: ref.from, to: ref.to, inline: false };
        const raw = doc.sliceString(ref.from, ref.to);
        pushRaw(ref.from, ref.to, owner, false, "task", /\[x\]/i.test(raw));
        return;
      }
      if (!MARKER_NAMES.has(name)) return;
      if (name === "HeaderMark") {
        const parent = ref.node.parent?.name;
        // Setext 下划线已整行折叠，不再重复收集（否则同区间两个 replace）。
        if (parent === "SetextHeading1" || parent === "SetextHeading2") return;
      }
      const owner = ownerOf(ref.node);
      if (!owner) return;
      // v0.15.0（M-14）：空 ATX 标题（整行只有 `#`）的标记不设原子区间——标记隐身 +
      // atomic 会让整行没有可落脚的正文，键盘左右键永远进不去（幽灵行）。光标仍可
      // 进入隐身区间继续输入。
      let atomic = true;
      if (name === "HeaderMark") {
        const body = doc.sliceString(owner.from, owner.to).replace(/^[ \t]*#{1,6}[ \t]*/, "");
        if (isBlankLine(body)) atomic = false;
      }
      push(ref.from, ref.to, owner, name, atomic);
    },
  });
  // A52（v0.12.14）：表后紧跟的 `---` 在解析树里被等长掩码（否则 Lezer 把整块当
  // Setext 标题），IR 合成了 `thematic_break` 构造——这里按同一口径补上标记显隐，
  // 否则该行会漏成裸文本，与普通分割线不一致。
  for (const c of model.syntax.constructs) {
    if (c.id !== "thematic_break") continue;
    const from = c.start_utf16;
    const to = c.end_utf16;
    if (treeThematic.some((r) => r.from < to && r.to > from)) continue;
    pushRaw(from, to, { from, to, inline: false }, false, "marker", false, "", false);
  }
  return out;
}

/**
 * 选区是否进入标记所属结构（spec §3.1）。
 *
 * - **折叠光标**：严格 overlap（边界相接不算进入，方向键经过不塌陷）；
 * - **非空选区**：不按 strict overlap 展开沿途标记；仅当整个选区完整包含在单个
 *   **行内**结构区间内（含端点）且拖拽已结束时才按需展开（M-06）。
 */
function entered(state: EditorState, m: Marker): boolean {
  for (const r of state.selection.ranges) {
    if (r.empty) {
      if (r.from < m.ownerTo && r.to > m.ownerFrom) return true;
      continue;
    }
    if (rangeExpandsInline(state, r.from, r.to, m.ownerFrom, m.ownerTo, m.ownerInline)) return true;
  }
  return false;
}

function build(state: EditorState, markers: Marker[]): MarkerState {
  if (state.facet(sourceMode) || state.facet(preserveRaw)) {
    return { markers, decos: Decoration.none, atomic: Decoration.none };
  }
  // v0.15.0（M-16）：光标在块公式区间内时该区间按源码编辑——区间内的普通 Markdown
  // 标记（反引号 / 强调 / 引用等）不再隐身，否则改公式源码时看不到自己在改什么。
  const openMath = editorModelOf(state).longform.filter(
    (r) =>
      r.kind === "math-block" &&
      state.selection.ranges.some((s) => s.from < r.to && s.to > r.from),
  );
  // 让位：与其它层**当前实际替换**的区间相交即跳过（claimed 按 from 升序，
  // markers 也按 from 升序，cursor 单向前进）。
  const claimedBy = makeClaimedBy(claimedRanges(state));
  const decos: Array<Range<Decoration>> = [];
  const atomic: Array<Range<Decoration>> = [];
  for (const m of markers) {
    // 续行缩进（listIndent）是结构空白：渲染模式恒隐，不随光标进入展开。
    const inOpenMath = openMath.some((r) => m.from >= r.from && m.to <= r.to);
    if (m.kind !== "listIndent" && (inOpenMath || entered(state, m))) continue;
    if (claimedBy(m.from, m.to)) continue;
    if (m.kind === "fold") {
      // 整行折叠：零高占位 widget，不进 atomicRanges（光标进入结构时本层整体让位）。
      const gap = Decoration.replace({ block: true, widget: new FoldGapWidget() });
      decos.push(gap.range(m.from, m.to));
      continue;
    }
    if (m.kind === "task") {
      const box = Decoration.replace({ widget: new TaskCheckbox(m.checked, m.from) });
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
    if (m.kind === "list") {
      // 列表标记：隐身并以符号 / 编号 widget 呈现（v0.11.20）。
      const mark = Decoration.replace({ widget: new ListMarkerWidget(m.text) });
      decos.push(mark.range(m.from, m.to));
      if (m.atomic) atomic.push(mark.range(m.from, m.to));
      continue;
    }
    if (m.kind === "listIndent") {
      const indent = Decoration.replace({});
      decos.push(indent.range(m.from, m.to));
      if (m.atomic) atomic.push(indent.range(m.from, m.to));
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
    // 拖拽状态变化会改「范围选区是否按需展开行内结构标记」（M-06）。
    if (isDragging(tr.startState) !== isDragging(tr.state)) {
      return build(tr.state, value.markers);
    }
    if (tr.docChanged || modeToggled) return build(tr.state, collect(tr.state));
    // B2：模型随 docChanged 同步重建（没有后台 parse 完成事件）。字段缺席的极简
    // 测试组合会得到 undefined === undefined，不触发重建。
    if (tr.startState.field(editorModelField, false) !== tr.state.field(editorModelField, false)) {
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
    editorModelField,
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

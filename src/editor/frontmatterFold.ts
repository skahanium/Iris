// frontmatter 折叠（v0.7.1 S2；spec §2.7.1 v0.44 / ADR-0028）。
//
// 契约：frontmatter 区间**不进入正文呈现**——折叠为一行可点按的「frontmatter」徽记
// （不占正文排版），光标进入或源码模式 / `preserveRaw` 下展开原文；区间内**不参与**
// 标记显隐与正文排版（`markerHide` / `typography` / `htmlBlocks` 各自跳过该区间）。
//
// 区间来自 dialect（`detectFrontmatter`，与内核 `split_frontmatter` 同口径，含
// 「内核不剥 BOM」）。折叠用**行对齐 block replace**（仿 `longformViews` 的脚注定义块）；
// CM6 规定 block 级替换必须来自 StateField。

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

interface Span {
  from: number;
  to: number;
}

/** frontmatter 区间（文档坐标）；无 frontmatter / 未闭合 / 未装 dialectField 时为 null。 */
export function frontmatterRangeOf(state: EditorState): Span | null {
  const dialect = state.field(dialectField, false);
  return dialect ? dialect.frontmatter : null;
}

/** 折叠徽记：点击 / Enter / 空格把光标放进区间（否则键盘与鼠标都进不去源码）。 */
class FrontmatterBadge extends WidgetType {
  constructor(
    readonly from: number,
    readonly to: number,
  ) {
    super();
  }

  eq(other: FrontmatterBadge): boolean {
    return other.from === this.from && other.to === this.to;
  }

  ignoreEvent(): boolean {
    return false;
  }

  toDOM(view: EditorView): HTMLElement {
    const span = document.createElement("span");
    span.className = "cm-fm-badge";
    span.textContent = "frontmatter";
    span.title = "frontmatter（不进入正文呈现）：点击或光标进入展开源码";
    span.setAttribute("role", "button");
    span.setAttribute("tabindex", "0");
    span.setAttribute("aria-label", "frontmatter，展开源码");
    const reveal = (event: Event): void => {
      event.preventDefault();
      view.dispatch({ selection: { anchor: Math.min(this.from + 1, this.to - 1) } });
    };
    span.addEventListener("mousedown", reveal);
    span.addEventListener("keydown", (event) => {
      if (event.key === "Enter" || event.key === " ") reveal(event);
    });
    return span;
  }
}

interface FmState {
  range: Span | null;
  decos: DecorationSet;
}

/** 严格 overlap（与 longformViews 的脚注定义块同口径，用 main range）。 */
function entered(state: EditorState, range: Span): boolean {
  const sel = state.selection.main;
  return sel.from < range.to && sel.to > range.from;
}

function build(state: EditorState): FmState {
  const range = frontmatterRangeOf(state);
  if (!range) return { range: null, decos: Decoration.none };
  if (state.facet(sourceMode) || state.facet(preserveRaw)) {
    return { range, decos: Decoration.none };
  }
  const doc = state.doc;
  const first = doc.lineAt(range.from);
  const last = doc.lineAt(Math.max(range.from, range.to - 1));
  if (!entered(state, range)) {
    // 折叠：整段（含闭合定界行）替换为一行徽记；block replace 要求区间行对齐。
    const from = first.from;
    const to = last.to;
    return {
      range,
      decos: Decoration.set(
        [
          Decoration.replace({
            block: true,
            widget: new FrontmatterBadge(from, to),
          }).range(from, to),
        ],
        true,
      ),
    };
  }
  // 光标进入：展开原文，只加行装饰（不替换、不套正文排版类）。
  const decos: Array<Range<Decoration>> = [];
  for (let n = first.number; n <= last.number; n++) {
    const line = doc.line(n);
    decos.push(
      Decoration.line({ attributes: { class: "cm-fm-def" } }).range(line.from),
    );
  }
  return { range, decos: Decoration.set(decos, true) };
}

const fmField = StateField.define<FmState>({
  create: (state) => build(state),
  update: (value, tr) => {
    const modeToggled =
      tr.startState.facet(sourceMode) !== tr.state.facet(sourceMode) ||
      tr.startState.facet(preserveRaw) !== tr.state.facet(preserveRaw);
    if (
      tr.docChanged ||
      modeToggled ||
      !tr.startState.selection.eq(tr.state.selection)
    ) {
      return build(tr.state);
    }
    return value;
  },
});

/** frontmatter 折叠扩展（DocEditor 装配）。 */
export function frontmatterFoldExtension(): Extension {
  return [fmField, EditorView.decorations.from(fmField, (value) => value.decos)];
}

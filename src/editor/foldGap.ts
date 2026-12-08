// 折叠占位 widget（v0.7.1 S6）。
//
// 为什么需要它（两条 CM6 实测行为）：
// 1. **紧跟 block replace 之后那一行的行装饰会被丢弃**——与装饰来源无关（typography 的
//    ViewPlugin 与 StateField 补发都被丢），带 widget 也一样。所以折叠**不能含行尾换行**，
//    否则后一行（代码块首行 / frontmatter 后的首个标题）会丢掉排版类。
// 2. 折叠**不含换行**时，用空 `Decoration.replace({block:true})` 会留下一个空行。
//
// 组合解：折叠区间取 `[line.from, line.to]`（不含换行）+ 用本 widget 顶替该行——
// 零高（CSS `.cm-ink-fold-gap`），既不留空行，也不影响后一行的行装饰。

import { WidgetType } from "@codemirror/view";

/** 零高占位：折叠行不留空行。 */
export class FoldGapWidget extends WidgetType {
  eq(): boolean {
    return true;
  }

  ignoreEvent(): boolean {
    return false;
  }

  toDOM(): HTMLElement {
    const el = document.createElement("div");
    el.className = "cm-ink-fold-gap";
    return el;
  }
}

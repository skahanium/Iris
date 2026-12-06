// 装饰层性能契约（v0.5.1 S2-1）：viewsField / tablesField 的全文物化与区间识别只在
// 文档变化时重算；选择 / ui / facet / mode 变化只重排装饰。
//
// 修复前：`viewsField.update` 用 `tr.selection`（语义是「本事务**显式设置了**选区」，
// 不等价于「选区变了」）触发整体重跑，而 `buildViews` 每次都 `state.doc.toString()`，
// `marginPlugin` 在 docChanged 时**再**物化一次——3 万字文档每按一次方向键都做 O(n)
// 字符串物化 + 全量装饰重建 + 全部表块重解析。`architecture.md:221` 对同类缺口的既定
// 缓解是「区间识别缓存进 StateField，仅 doc 变更重算」，`longformDecor.ts:174-191`
// 已是正确实现（见 longformDecorPerf.test.ts）。
import { describe, expect, it, vi } from "vitest";
import { EditorState, Text } from "@codemirror/state";
import { EditorView } from "@codemirror/view";

import { sourceMode } from "../blockIds";
import { invalidLinks, missingAssets, preserveRaw } from "../linkDisplay";
import { longformViewsExtension } from "../longformViews";
import { tableViewsExtension } from "../tableViews";

const DOC = `---
type: report
title: 性能契约
---

# 第一章 {#sec:one}

> [!note] 提示标题
> note 卡片正文。

![流程示意](assets/fig.png){#fig:flow}

图引用 [@fig:flow]、节引用 [@sec:one]。

Table: 参数量对比 {#tbl:cmp}

| 模型 | 参数量 |
|---|---|
| A | 7B |

正文脚注[^a]与重复[^a]、[^b]。

[^a]: 甲——第一条脚注。
[^b]: 乙——第二条脚注。
`;

const views: EditorView[] = [];

function makeView(doc: string): EditorView {
  const host = document.createElement("div");
  document.body.append(host);
  const view = new EditorView({
    state: EditorState.create({
      doc,
      selection: { anchor: doc.length },
      extensions: [
        longformViewsExtension(),
        tableViewsExtension(),
        sourceMode.of(false),
        missingAssets.of(new Map()),
        invalidLinks.of(new Map()),
        preserveRaw.of(false),
      ],
    }),
    parent: host,
  });
  views.push(view);
  return view;
}

describe("长文 / 表格装饰层性能（v0.5.1 S2-1）", () => {
  it("选区变化不重扫全文、不重新物化文档字符串；文档变化才重算", () => {
    const spy = vi.spyOn(Text.prototype, "toString");
    const view = makeView(DOC);
    const afterCreate = spy.mock.calls.length;
    // 至少 dialectField + viewsField + tablesField 各一次
    expect(afterCreate).toBeGreaterThan(0);

    view.dispatch({ selection: { anchor: 1 } });
    view.dispatch({ selection: { anchor: 2 } });
    view.dispatch({ selection: { anchor: 3 } });
    // 三次选区变化只重排装饰：不得再物化文档字符串
    expect(spy.mock.calls.length).toBe(afterCreate);

    view.dispatch({ changes: { from: 0, insert: "新" } });
    expect(spy.mock.calls.length).toBeGreaterThan(afterCreate);
    spy.mockRestore();
  });

  it("表格 ui 状态变化（拖选）不重扫全文", () => {
    const spy = vi.spyOn(Text.prototype, "toString");
    const view = makeView(DOC);
    const afterCreate = spy.mock.calls.length;
    const table = view.contentDOM.querySelector(".cm-table");
    expect(table).not.toBeNull();
    // 拖选走真实 DOM 事件（与 tableViews.test.ts 同口径）
    const cells = [
      ...view.contentDOM.querySelectorAll<HTMLElement>(".cm-table td, .cm-table th"),
    ];
    cells[0].dispatchEvent(
      new MouseEvent("mousedown", { bubbles: true, buttons: 1, clientX: 10 }),
    );
    cells[1].dispatchEvent(
      new MouseEvent("mousemove", { bubbles: true, buttons: 1, clientX: 10 }),
    );
    cells[1].dispatchEvent(new MouseEvent("mouseup", { bubbles: true, buttons: 0, clientX: 10 }));
    expect(view.contentDOM.querySelectorAll(".cm-table-sel").length).toBeGreaterThan(0);
    // 拖选过程中的多次 setTableUi 只重排装饰
    expect(spy.mock.calls.length).toBe(afterCreate);
    spy.mockRestore();
  });
});

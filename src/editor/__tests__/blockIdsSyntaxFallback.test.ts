// syntaxNames 的「超时回退」分支（v0.11.4）。
//
// 单独成文件：`vi.mock("@codemirror/language")` 是模块级的，会影响整个测试文件，
// 而 blockIds.test.ts 的 25 条用例依赖真实实现。
//
// 背景：v0.11.1 把 syntaxNames 改成 `ensureSyntaxTree(state, pos, 50) ?? syntaxTree(state)`，
// 注释写着「失败回退全量 parse」但代码回退到 **部分树**（CM6 按视口增量解析）。
// 长文档大段粘贴后、50ms 预算内解析没追上光标时，`resolveInner(pos)` 只拿到顶层节点链，
// names 不含 Paragraph/heading → insertBlockBreak / mergeBlockBackward 都 return false
// → 退回 CM6 默认键位：Enter 写入软换行而非 spec §3.1 要求的块分隔。
//
// 既有测试碰不到这条路径：`makeView` 不装 language 扩展 → `syntaxTree(state)` 是空树
// （length === 0）→ 旧代码的 `incTree.length > 0` 判断照样回退全量 parse。
//
// 本文件把 `ensureSyntaxTree` 钉成 null（超时），并让 `syntaxTree` **直接抛**——
// 修复后 syntaxNames 与 blockIdField 都不再触碰它（后者随 treeChanged 死条件一起删掉）。

import { describe, expect, it, vi } from "vitest";
import { EditorState } from "@codemirror/state";
import { EditorView, keymap } from "@codemirror/view";
import { defaultKeymap, history, historyKeymap } from "@codemirror/commands";

vi.mock("@codemirror/language", async (importOriginal) => {
  const actual = await importOriginal<typeof import("@codemirror/language")>();
  return {
    ...actual,
    ensureSyntaxTree: () => null,
    syntaxTree: () => {
      throw new Error("syntaxTree 不应被 blockIds 调用（v0.11.4：回退必须是全量 parse）");
    },
  };
});

const { blockIdExtension } = await import("../blockIds");

function makeView(doc: string) {
  const host = document.createElement("div");
  document.body.append(host);
  const view = new EditorView({
    state: EditorState.create({
      doc,
      extensions: [
        history(),
        blockIdExtension({}),
        keymap.of([...defaultKeymap, ...historyKeymap]),
      ],
    }),
    parent: host,
  });
  return { view, host };
}

function key(view: EditorView, name: string): void {
  view.contentDOM.dispatchEvent(
    new KeyboardEvent("keydown", { key: name, bubbles: true, cancelable: true }),
  );
}

describe("syntaxNames 超时回退（v0.11.4）", () => {
  it("ensureSyntaxTree 超时时 Enter 仍写块分隔，不退化为软换行", () => {
    const { view, host } = makeView("alpha beta");
    view.dispatch({ selection: { anchor: 0, head: 5 } });
    key(view, "Enter");
    // 块分隔 = 空行（spec §3.1）；软换行会是 " beta"（无空行）。
    expect(view.state.doc.toString()).toBe("\n\n beta");
    view.destroy();
    host.remove();
  });

  it("ensureSyntaxTree 超时时 Backspace 仍按块合并（删块分隔而非行合并）", () => {
    const { view, host } = makeView("alpha\n\nbeta");
    view.dispatch({ selection: { anchor: view.state.doc.line(3).from } });
    key(view, "Backspace");
    // 块分隔（空行）被整段删掉，两段文本直接相接——不是 CM6 默认的行合并。
    expect(view.state.doc.toString()).toBe("alphabeta");
    view.destroy();
    host.remove();
  });
});

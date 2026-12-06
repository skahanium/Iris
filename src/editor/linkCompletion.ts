// S2：`[[` 链接补全。候选来自只读索引查询，选中后经 link.insert 生成
// 标准 Markdown；文件里永远不会出现 `[[...]]` 链接。

import {
  autocompletion,
  startCompletion,
  type CompletionContext,
  type CompletionResult,
} from "@codemirror/autocomplete";
import { EditorView } from "@codemirror/view";
import type { Extension } from "@codemirror/state";
import { markdownLanguage } from "@codemirror/lang-markdown";
import { ensureSyntaxTree } from "@codemirror/language";
import { executeCommand, linkCandidates } from "../ipc/commands";
import type { LinkCandidate } from "../ipc/bindings/LinkCandidate";

type SyntaxChainNode = { name: string; parent: SyntaxChainNode | null };

const TRIGGER_RE = /\[\[([^[\]\n]*)$/;

/** 保存前的瞬态 wikilink 过滤（spec v0.15 §3.1）：代码区外的 `[[`/`]]` 触发符
 * 一律移除、查询文字保留，`[[文字]]` 收敛为文字；查询内的嵌套触发符一并剥离，
 * 代码区里的括号原样保存。返回可落盘文本，不改变编辑器缓冲。 */
export function sanitizeTransientWikilinks(text: string): string {
  if (!text.includes("[[")) return text;
  const ranges: Array<[number, number]> = [];
  const tree = markdownLanguage.parser.parse(text);
  tree.iterate({
    enter: (node) => {
      if (
        node.name === "FencedCode" ||
        node.name === "CodeBlock" ||
        node.name === "InlineCode"
      ) {
        ranges.push([node.from, node.to]);
      }
    },
  });
  const inCode = (pos: number) =>
    ranges.some(([from, to]) => pos >= from && pos < to);

  // 单遍状态机：`[[`（非代码）开启查询并剥离触发符；查询中同行的 `]]`
  // （非代码）闭合并剥离；嵌套 `[[` 同样只留文字。闭合符不跨行（同 TRIGGER_RE）。
  const out: string[] = [];
  let seg = 0;
  let i = 0;
  let inQuery = false;
  while (i < text.length) {
    if (text.startsWith("[[", i) && !inCode(i)) {
      out.push(text.slice(seg, i));
      i += 2;
      seg = i;
      inQuery = true;
      continue;
    }
    if (inQuery && text.startsWith("]]", i) && !inCode(i)) {
      out.push(text.slice(seg, i));
      i += 2;
      seg = i;
      inQuery = false;
      continue;
    }
    if (inQuery && text[i] === "\n") {
      inQuery = false;
    }
    i += 1;
  }
  out.push(text.slice(seg));
  return out.join("");
}

/**
 * 光标是否位于代码块/行内代码中；补全与保存守卫共用同一判定。
 *
 * v0.6.0 S8：优先用 CM6 的增量树（`ensureSyntaxTree`）而非每次
 * `markdownLanguage.parser.parse(state.doc.toString())` 全文档重解析。
 * **必须用 `ensureSyntaxTree` 而不是 `syntaxTree`**：后者可能返回**部分树**
 * （CM6 按视口增量解析），pos 落在未解析区时 `resolveInner` 只会拿到顶层节点，
 * 「在代码里」会被误判为 false。`ensureSyntaxTree(state, pos, 50)` 保证覆盖到 pos；
 * 超时（返回 null）或 state 没装语言扩展时回退全文档解析——**正确性优先于性能**。
 */
export function posInsideCode(state: EditorView["state"], pos: number): boolean {
  const tree =
    ensureSyntaxTree(state, pos, 50) ??
    markdownLanguage.parser.parse(state.doc.toString());
  let node = tree.resolveInner(
    Math.min(Math.max(pos, 0), state.doc.length),
    -1,
  ) as unknown as SyntaxChainNode | null;
  while (node) {
    if (
      node.name === "FencedCode" ||
      node.name === "CodeBlock" ||
      node.name === "InlineCode"
    ) {
      return true;
    }
    node = node.parent;
  }
  return false;
}

async function insertCandidate(
  view: EditorView,
  from: number,
  to: number,
  candidate: LinkCandidate,
  sourceDoc: string,
): Promise<void> {
  const expected = view.state.sliceDoc(from, to);
  try {
    const value = await executeCommand(
      "link.insert",
      {
        sourceDoc,
        targetDoc: candidate.doc,
        targetBlock: candidate.block_id ?? undefined,
      },
      { hasDoc: true, isDirty: true },
    );
    const markdown = (value as { markdown?: string } | null)?.markdown;
    if (!markdown || !view.dom.isConnected) return;
    // 异步期间用户可能继续输入；范围内容变了就放弃，避免覆盖新文字。
    if (view.state.sliceDoc(from, to) !== expected) return;
    view.dispatch({
      changes: { from, to, insert: markdown },
      selection: { anchor: from + markdown.length },
      userEvent: "input.complete",
    });
  } catch {
    // 失败保留 `[[...` 原文，不落半截链接。
  }
}

function sourceFor(doc: string) {
  return async (ctx: CompletionContext): Promise<CompletionResult | null> => {
    const before = ctx.state.sliceDoc(Math.max(0, ctx.pos - 500), ctx.pos);
    const match = TRIGGER_RE.exec(before);
    if (!match) return null;
    const query = match[1];
    const from = ctx.pos - query.length - 2;
    if (posInsideCode(ctx.state, from)) return null;

    let candidates: LinkCandidate[];
    try {
      candidates = await linkCandidates(doc, query, 20);
    } catch {
      return null;
    }
    if (candidates.length === 0) return null;

    return {
      from,
      filter: false,
      options: candidates.map((candidate) => ({
        label: candidate.snapshot || candidate.title || candidate.doc,
        detail: candidate.block_id
          ? `${candidate.title} · ^${candidate.block_id}`
          : candidate.doc,
        type: candidate.block_id ? "variable" : "text",
        apply: (view, _completion, applyFrom, applyTo) => {
          void insertCandidate(view, applyFrom, applyTo, candidate, doc);
        },
      })),
    };
  };
}

/** 编辑器补全扩展；`doc` 为当前文档的 vault 相对路径。 */
export function linkCompletion(doc: string, onOpen?: () => void): Extension {
  // WebView 的输入事务不总是带 `input.type` 注解；显式观察光标前的 `[[`，
  // 让补全不依赖平台输入事件的 userEvent 细节。
  const trigger = EditorView.updateListener.of((update) => {
    if (!update.docChanged || update.view.composing) return;
    const pos = update.state.selection.main.head;
    if (pos < 2 || update.state.sliceDoc(pos - 2, pos) !== "[[") return;
    queueMicrotask(() => {
      if (!update.view.dom.isConnected) return;
      const head = update.view.state.selection.main.head;
      if (head >= 2 && update.view.state.sliceDoc(head - 2, head) === "[[") {
        onOpen?.();
        startCompletion(update.view);
      }
    });
  });
  // 中文输入法下 `[` 可能走组合态；组合结束后再检查一次。
  const afterCompose = EditorView.domEventHandlers({
    compositionend: (_event, view) => {
      setTimeout(() => {
        if (!view.dom.isConnected) return;
        const head = view.state.selection.main.head;
        if (head >= 2 && view.state.sliceDoc(head - 2, head) === "[[") {
          onOpen?.();
          startCompletion(view);
        }
      }, 0);
      return false;
    },
  });
  return [
    autocompletion({
      override: [sourceFor(doc)],
      activateOnTyping: true,
      icons: false,
      maxRenderedOptions: 20,
    }),
    trigger,
    afterCompose,
  ];
}

/** 命令面板“插入链接”入口：在光标处写入 `[[` 并打开补全。 */
export function openLinkCompletion(view: EditorView): boolean {
  const sel = view.state.selection.main;
  view.dispatch({
    changes: { from: sel.from, to: sel.to, insert: "[[" },
    selection: { anchor: sel.from + 2 },
    userEvent: "input",
  });
  view.focus();
  startCompletion(view);
  return true;
}

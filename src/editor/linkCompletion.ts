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
import type { LinkCandidate } from "../ipc/bindings/LinkCandidate";
import { editorModelOf } from "./dialectField";
import { parseEditorSource } from "./ir";
import type { StructNode } from "./structure";

/**
 * 补全的跨层依赖（architecture §3 外壳模块边界）：命令执行与候选查询由 App 注入，
 * editor 不直接 import ipc 的值。`LinkCandidate` 是已登记的类型依赖。
 */
export interface LinkCompletionDeps {
  executeCommand: (
    id: string,
    params?: unknown,
    context?: { hasDoc: boolean; isDirty: boolean } | null,
  ) => Promise<unknown>;
  linkCandidates: (
    doc: string,
    query: string,
    limit?: number,
  ) => Promise<LinkCandidate[]>;
}

const TRIGGER_RE = /\[\[([^[\]\n]*)$/;

/** 保存前的瞬态 wikilink 过滤（spec §3.1 v0.11.21）：
 *  已闭合的 `[[...]]`（含 `|别名` / `#标题`）按原文保留；只剥离未闭合的 `[[`
 *  补全触发符，查询文字保留。代码区里的括号原样保存。
 *
 *  为什么不再剥闭合链接：v0.11.21 审计实测，旧实现让外部 Obsidian vault 的
 *  `[[Note]]` 一经编辑就变成裸文字 `Note`——那是在丢链接，不是“瞬态清理”。
 *  完整读取/转换归 1.x 迁移命令（debt C34）；在此之前文件是唯一真相。
 */
export function sanitizeTransientWikilinks(text: string): string {
  if (!text.includes("[[")) return text;
  // B2：解析只经唯一 IR 构建器（ir.ts）。`parseEditorSource` 是它的 parse 阶段，
  // 这里只要结构投影做代码区判定，不构建整套 IR。坐标按 BOM 偏移还原到原文。
  const parsed = parseEditorSource(text);
  const ranges: Array<[number, number]> = [];
  parsed.projection.iterate({
    enter: (node) => {
      if (
        node.name === "FencedCode" ||
        node.name === "CodeBlock" ||
        node.name === "InlineCode"
      ) {
        ranges.push([node.from + parsed.offset, node.to + parsed.offset]);
      }
    },
  });
  const inCode = (pos: number) =>
    ranges.some(([from, to]) => pos >= from && pos < to);

  /** 同一行、代码区外的闭合 `]]`；没有则视为未闭合补全。 */
  const closeAfter = (from: number): number => {
    let j = from;
    while (j + 1 < text.length) {
      if (text[j] === "\n" || text[j] === "\r") return -1;
      if (text.startsWith("]]", j) && !inCode(j)) return j;
      j += 1;
    }
    return -1;
  };

  const out: string[] = [];
  let seg = 0;
  let i = 0;
  while (i < text.length) {
    if (text.startsWith("[[", i) && !inCode(i)) {
      const close = closeAfter(i + 2);
      if (close >= 0) {
        // 已闭合：整段留给后续 slice 原样拷贝，不再拆任何字符。
        i = close + 2;
        continue;
      }
      // 未闭合：只剥触发符，查询文字保留。
      out.push(text.slice(seg, i));
      i += 2;
      seg = i;
      continue;
    }
    i += 1;
  }
  out.push(text.slice(seg));
  return out.join("");
}

/**
 * 光标是否位于代码块/行内代码中；补全与保存守卫共用同一判定。
 *
 * B2：从 EditorModel 的树读（唯一一次 parse 的产物，全文已解析），不再
 * ensureSyntaxTree / 回退 gfmParser.parse —— 没有「部分树」问题。
 */
export function posInsideCode(state: EditorView["state"], pos: number): boolean {
  const model = editorModelOf(state);
  const at = Math.min(Math.max(pos, 0), state.doc.length);
  for (let node: StructNode | null = model.projection.resolveInner(at, -1); node; node = node.parent) {
    if (
      node.name === "FencedCode" ||
      node.name === "CodeBlock" ||
      node.name === "InlineCode"
    ) {
      return true;
    }
  }
  return false;
}

async function insertCandidate(
  view: EditorView,
  from: number,
  to: number,
  candidate: LinkCandidate,
  sourceDoc: string,
  deps: LinkCompletionDeps,
): Promise<void> {
  const expected = view.state.sliceDoc(from, to);
  try {
    const value = await deps.executeCommand(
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

function sourceFor(doc: string, deps: LinkCompletionDeps) {
  return async (ctx: CompletionContext): Promise<CompletionResult | null> => {
    const before = ctx.state.sliceDoc(Math.max(0, ctx.pos - 500), ctx.pos);
    const match = TRIGGER_RE.exec(before);
    if (!match) return null;
    const query = match[1];
    const from = ctx.pos - query.length - 2;
    if (posInsideCode(ctx.state, from)) return null;

    let candidates: LinkCandidate[];
    try {
      candidates = await deps.linkCandidates(doc, query, 20);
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
          void insertCandidate(view, applyFrom, applyTo, candidate, doc, deps);
        },
      })),
    };
  };
}

/** 编辑器补全扩展；`doc` 为当前文档的 vault 相对路径，`deps` 由 App 注入。 */
export function linkCompletion(
  doc: string,
  deps: LinkCompletionDeps,
  onOpen?: () => void,
): Extension {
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
      override: [sourceFor(doc, deps)],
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

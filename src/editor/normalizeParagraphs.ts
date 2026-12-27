// 段落规范化命令 `editor.normalizeParagraphs`（v0.15.0；spec §3.1）。
//
// 只把当前选区之内（无选区时为全篇）**顶层普通段落**中的软换行 `soft_break`
// 替换为块分隔空行。围栏 / 缩进代码块、公式块、表格、HTML 块、frontmatter、
// 列表项与引用块内部的换行一律不动。显式命令：不在打开 / 保存 / 导出时自动改写。
//
// 区间来源是唯一 IR 构建器产出的 `SyntaxModel.constructs`（editorModelOf(state)），
// 不另做段落解析，也不直接访问语法树。

import type { EditorView } from "@codemirror/view";
import { editorModelOf } from "./editorModel";

/**
 * 容器构造：其内部的换行不属于「顶层普通段落」，规范化时保持原样。
 *
 * `paragraph` 的 owner 来自 Builder.visit 的调用链：Document 直接子节点传 owner=null，
 * 引用块 / 列表 / 任务项等容器把自己的下标作为 owner 传给内部段落。因此顶层普通段落
 * 的 owner 应为 null。但脚注定义体经子解析（`pushFootnoteBodies` / `pushFootnoteTails`）
 * 重新编号时，顶层 owner 也会被重映射为 null——单看 owner 会把脚注正文误判成顶层段落。
 * 所以这里叠加第二个判据：段落区间不得被任何容器构造完整覆盖（脚注引用只是段落内的
 * 行内构造，不会完整包住段落，不会被误伤）。两条件同时成立才是可改写的顶层普通段落。
 */
const CONTAINER_IDS: ReadonlySet<string> = new Set([
  "blockquote",
  "list_bullet",
  "list_ordered",
  "task_list",
  "code_fenced",
  "code_indented",
  "table",
  "html_table",
  "html_block",
  "html_comment",
  "math",
  "mermaid",
  "frontmatter",
  "footnote",
  "iris_query_block",
  "view_note",
]);

/**
 * 把选区（无选区时为全篇）顶层普通段落内的软换行替换为块分隔空行。
 *
 * - 任一选区 range 非空时，只处理与任一非空 range 相交的 `soft_break`；全部 range
 *   为空（折叠光标 / 多光标全空）时处理全篇。
 * - 行尾风格保留：软换行区间文本是 `\r\n` 就插 `\r\n\r\n`，是 `\n` 就插 `\n\n`。
 * - 所有替换合并为**一次** `view.dispatch`（`userEvent: "input"`，默认进撤销栈；
 *   不指定 selection，由 CM6 映射光标）。
 * - 没有可改写的软换行时不 dispatch、返回 false（不产生空事务、不写盘）。
 * - 组合输入期间与只读态不响应。
 */
export function normalizeParagraphs(view: EditorView): boolean {
  const state = view.state;
  if (view.composing || state.readOnly) return false;

  const constructs = editorModelOf(state).syntax.constructs;
  const containers = constructs.filter((c) => CONTAINER_IDS.has(c.id));
  const isTopLevelParagraph = (owner: number | null): boolean => {
    if (owner === null) return false;
    const paragraph = constructs[owner];
    if (!paragraph || paragraph.id !== "paragraph") return false;
    // 顶层段落：owner 为 null（Document 直接子节点）。
    if (paragraph.owner !== null) return false;
    // 再排除 owner 被重映射为 null 的容器内部段落（脚注定义体）。
    return !containers.some(
      (container) =>
        container.start_utf16 <= paragraph.start_utf16 &&
        paragraph.end_utf16 <= container.end_utf16,
    );
  };

  const softBreaks = constructs.filter(
    (c) => c.id === "soft_break" && isTopLevelParagraph(c.owner),
  );

  const ranges = state.selection.ranges.filter((r) => !r.empty);
  const scoped = ranges.length > 0;
  const targets = softBreaks.filter(
    (sb) =>
      !scoped ||
      ranges.some((range) => sb.start_utf16 < range.to && sb.end_utf16 > range.from),
  );
  if (targets.length === 0) return false;

  const changes = targets.map((sb) => {
    const raw = state.sliceDoc(sb.start_utf16, sb.end_utf16);
    const eol = raw === "\r\n" ? "\r\n" : "\n";
    return { from: sb.start_utf16, to: sb.end_utf16, insert: eol + eol };
  });
  view.dispatch({ changes, userEvent: "input" });
  return true;
}

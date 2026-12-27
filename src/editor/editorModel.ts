// 编辑器模型（v0.12.9 B2）：唯一 IR 构建器一次解析的产物，装饰层只读它。
//
// - `syntax`：与 Rust `SyntaxModel` 同构的 IR（source 坐标；见 ir.ts）。
// - `DialectStructure` 字段：方言识别（剥 BOM 坐标，与 dialect.ts 既有口径一致）。
// - `tree` / `base` / `baseDoc`：同一次 parse 的 Lezer 树与原文（剥 BOM）。B2 的装饰
//   投影（标记区间 / 块类 / 列表项 / 链接等）直接从这棵树计算，**任何装饰层不再
//   parse**（R7 旧白名单清零；唯一解析入口仍是 ir.ts）。
// - `longform`：公式 / mermaid 区间；`blockScan`：文本块表（blockIds 装饰 / 仲裁）。
//
// 一次 doc 版本只构建一次（dialectField → editorModelField），2-entry LRU 让
// transactionFilter 里的 reconcileAfterEdit(before, after) 与 state field 复用同一模型：
// 每次击键 1 次 parse。

import { StateField, Text, type EditorState } from "@codemirror/state";
import type { LongformRange } from "./longform";
import { FENCE_RENDERERS, type FenceRendererDef } from "./fenceRenderers";
import { pluginFenceConfig } from "./pluginFence";
import { scanBlocksFromTree, type BlockScan } from "./blockScan";
import {
  parseEditorSource,
  parseSourceTree,
  projectTree,
  syntaxModelFromSource,
  type SyntaxModel,
} from "./ir";
import type { DialectStructure } from "./dialect";
import type { StructureTree } from "./structure";

/** 树上的 Link / Image 节点（source 坐标）：未解析的 wikilink / 悬空引用不产出 IR construct，装饰层仍需它们。 */
export interface LinkSpan {
  from: number;
  to: number;
  image: boolean;
}

export interface EditorModel extends DialectStructure {
  syntax: SyntaxModel;
  /** 原文（state.doc.toString()）。 */
  raw: string;
  /** 剥掉的 BOM 长度（0 / 1）；dialect 数组是剥 BOM 坐标，其余（syntax/tree/longform）是 source 坐标。 */
  bom: number;
  /** 同一次解析的结构投影，**source 坐标**（BOM 文档会单独再 parse 一次，仅此边界）。
   * 装饰层唯一可读的结构面；原始 Lezer 树不再外露（R7 禁读 `.tree`）。 */
  projection: StructureTree;
  /** 与 `projection` 同坐标的 Text（= state.doc 内容）。 */
  baseDoc: Text;
  longform: LongformRange[];
  blockScan: BlockScan;
  /** 同一次 parse 的 Link / Image 节点表（linkDisplay 的装饰投影；不是第二个解析入口）。 */
  links: LinkSpan[];
}

const cache: {
  key: string;
  renderers: readonly FenceRendererDef[];
  value: EditorModel;
}[] = [];

/**
 * 测试用：清空模型 LRU，避免跨用例命中缓存影响 parse 调用计数断言。
 * 不进入生产路径——`blockIds.test.ts` 的 parse 计数断言依赖它。
 */
export function clearEditorModelCache(): void {
  cache.length = 0;
}

/**
 * 构建编辑器模型。`renderers` 是围栏渲染器注册表（默认只有内建项）；注册表变化后
 * 长文区间（哪些围栏算 mermaid / 插件围栏）不同，缓存按「原文 + 注册表引用」分桶。
 */
export function buildEditorModel(
  source: string,
  renderers: readonly FenceRendererDef[] = FENCE_RENDERERS,
): EditorModel {
  for (const entry of cache) {
    if (entry.key === source && entry.renderers === renderers) return entry.value;
  }
  const value = buildEditorModelUncached(source, renderers);
  cache.unshift({ key: source, renderers, value });
  if (cache.length > 2) cache.pop();
  return value;
}

function buildEditorModelUncached(
  source: string,
  renderers: readonly FenceRendererDef[],
): EditorModel {
  const parsed = parseEditorSource(source, renderers);
  const syntax = syntaxModelFromSource(parsed);
  const blockScan = scanBlocksFromTree(parsed.base, parsed.projection, {
    frontmatterEnd: parsed.bodyOffset,
    mathRanges: parsed.mathAll,
  });
  // 装饰层的投影用 source 坐标（旧 CM6 增量树的坐标口径）。无 BOM 时就是同一次
  // parse 的投影；有 BOM 时（少见）才额外 parse 一份，避免把偏移量泄漏到十个装饰文件。
  const projection =
    parsed.offset === 0 ? parsed.projection : projectTree(parseSourceTree(source));
  const links: LinkSpan[] = [];
  projection.iterate({
    enter: (n) => {
      if (n.name === "Link" || n.name === "Image") {
        links.push({ from: n.from, to: n.to, image: n.name === "Image" });
      }
    },
  });
  return {
    ...parsed.dialect,
    syntax,
    raw: source,
    bom: parsed.offset,
    projection,
    baseDoc: Text.of(source.split("\n")),
    // 同一次 parse 的长文扫描：`parseEditorSource` 已按 `hasLongformCandidates` 门控
    // （`$` 或围栏行）扫好，含 mermaid 与 M6-8G 的插件围栏；这里直接复用，不再另扫。
    longform: shiftLongform(parsed.mathAll, parsed.offset),
    blockScan,
    links,
  };
}

/** longform 区间给装饰层用：source 坐标（与 dialect 的剥 BOM 口径不同，按旧实现还原）。 */
function shiftLongform(ranges: LongformRange[], offset: number): LongformRange[] {
  if (offset === 0) return ranges;
  return ranges.map((r) => ({ ...r, from: r.from + offset, to: r.to + offset }));
}

/** 当前 state 的围栏注册表（facet 未注入时即内建 `FENCE_RENDERERS`）。 */
function renderersOf(state: EditorState): readonly FenceRendererDef[] {
  return state.facet(pluginFenceConfig).renderers;
}

/** 编辑器解析模型缓存（doc 或围栏注册表变化时重算；selection 变化只重排装饰）。 */
export const editorModelField = StateField.define<EditorModel>({
  create: (state) => buildEditorModel(state.doc.toString(), renderersOf(state)),
  update: (value, tr) => {
    if (tr.docChanged) {
      return buildEditorModel(tr.state.doc.toString(), renderersOf(tr.state));
    }
    // M6-8G：准入快照变化 → 注册表引用变化 → 模型须按新注册表重建（同一份原文，
    // 哪些围栏算插件渲染器不同）。未装 facet 时为同一缺省引用，不触发。
    if (renderersOf(tr.startState) !== renderersOf(tr.state)) {
      return buildEditorModel(tr.state.doc.toString(), renderersOf(tr.state));
    }
    return value;
  },
});

/** 兼容旧名：`dialectField` 现在承载 EditorModel（DialectStructure 字段在顶层）。 */
export const dialectField = editorModelField;

/**
 * 读当前 state 的编辑器模型。字段未安装时（单测的极简扩展组合）现场构建一次——
 * 生产中 DocEditor 总是安装 `editorModelField`，不会走这条回退。
 */
export function editorModelOf(state: EditorState): EditorModel {
  return (
    state.field(editorModelField, false) ??
    buildEditorModel(state.doc.toString(), renderersOf(state))
  );
}

// 解析层缓存的独立宿主。
//
// 为什么单独成模块：`linkDisplay` 与 `longformViews` 都要读 dialect，而
// `longformViews.ts` 已经 `import { invalidLinks, missingAssets, preserveRaw }
// from "./linkDisplay"`——linkDisplay 若反向 import longformViews 会成环。
// 把 StateField 抽到这里，两边都从它取，环就断了。
//
// 缓存口径不变：仅 doc 变更时重算；selection / facet 变化只重排装饰。

import { StateField } from "@codemirror/state";
import { analyzeDialect, type DialectStructure } from "./dialect";

/** 解析层缓存（仅 doc 变更时重算；selection 变化只重排装饰）。S5 表格组件共享此缓存。 */
export const dialectField = StateField.define<DialectStructure>({
  create: (state) => analyzeDialect(state.doc.toString()),
  update: (value, tr) => (tr.docChanged ? analyzeDialect(tr.state.doc.toString()) : value),
});

export type { DialectStructure };

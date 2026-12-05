// S4：链接视图模型（宿主注入，纯装饰消费）。架构 S9——编辑器对外只拿
// 块/链接视图数据，不反向依赖索引实现。

import { Facet } from "@codemirror/state";
import type { LinkKind } from "../ipc/bindings/LinkKind";

export interface LinkView {
  raw: string;
  kind: LinkKind;
  status: "ok" | "dangling";
  /** 创建时快照（= 链接文字）。 */
  snapshot: string;
  /** 引用所在的源文档/块（S4 悬停卡“来源”）。 */
  sourceDoc: string;
  sourceBlock: string;
  sourceTitle: string;
  targetDoc: string | null;
  targetBlock: string | null;
  /** 目标文档标题；缺失退回路径。 */
  title: string;
  /** 嵌入内容（kind=embed 且 status=ok）；宿主解析并截断。 */
  content?: string;
}

/** raw → 链接视图。同 raw 同目标；装饰层据此渲染悬停卡与嵌入。 */
export const linkViews = Facet.define<
  ReadonlyMap<string, LinkView>,
  ReadonlyMap<string, LinkView>
>({
  combine: (values) => values[values.length - 1] ?? new Map(),
});

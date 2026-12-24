// 插件围栏渲染的跨层依赖（M6-8G，`docs/plugins.md` §6）。
//
// 编辑器不 import ipc 的值（architecture §3 外壳模块边界）：准入快照派生的注册表、
// 当前文档路径与 `plugin_render` 调用都由根组件经 facet 注入。缺省（单测 / 极简
// 组合）只有内建注册表、不发起任何调用。
//
// 独立成模块的原因：`editorModel`（模型缓存按注册表分桶）与 `longformDecor`
// （widget 渲染）都要读它，放在两边任一处都会造成环。

import { Facet } from "@codemirror/state";
import { FENCE_RENDERERS, type FenceRendererDef } from "./fenceRenderers";
import type { RenderNode } from "../ipc/bindings/RenderNode";

/** 一次 `plugin_render` 调用的参数（`plugin_render` 的 IPC 载荷同形）。 */
export interface PluginFenceRenderArgs {
  pluginId: string;
  rendererId: string;
  doc: string;
  info: string;
  source: string;
}

/** `plugin_render` 调用（App 注入，模块级稳定身份）。 */
export type PluginFenceRender = (args: PluginFenceRenderArgs) => Promise<RenderNode>;

/** App 注入给 `DocEditor` 的跨层依赖（不含 `docPath`——DocEditor 已有同值 prop）。 */
export interface PluginFenceBindings {
  /** `loadFenceRendererRegistryFromAdmission(admission).renderers`（含内建项）。 */
  readonly renderers: readonly FenceRendererDef[];
  readonly render: PluginFenceRender;
}

/** 一次插件围栏渲染所需的全部依赖（对象身份即 facet 值；DocEditor 用 useMemo 稳定它）。 */
export interface PluginFenceDeps extends PluginFenceBindings {
  /** 当前文档的 vault 相对路径（`plugin_render.doc`）。 */
  readonly docPath: string;
}

const unavailable = async (): Promise<RenderNode> => {
  throw new Error("插件围栏渲染器未注入");
};

/** 缺省依赖：只有内建围栏（mermaid / iris），插件围栏不会被识别，因此永不调用。 */
export const DEFAULT_PLUGIN_FENCE_DEPS: PluginFenceDeps = Object.freeze({
  renderers: FENCE_RENDERERS,
  docPath: "",
  render: unavailable,
});

/**
 * 插件围栏依赖 facet。以最后一次注入为准（`DocEditor` 每次只放一个值）；
 * 未注入时返回缺省值。**引用相等**即视为「未变」——`DocEditor` 的 effect 与
 * `editorModelField` / `longformField` 的 update 都据此判定是否需要重建。
 */
export const pluginFenceConfig = Facet.define<PluginFenceDeps, PluginFenceDeps>({
  combine: (values) => values[values.length - 1] ?? DEFAULT_PLUGIN_FENCE_DEPS,
});

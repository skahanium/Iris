import { describe, expect, it } from "vitest";
import { EditorState, StateEffect } from "@codemirror/state";
import {
  buildEditorModel,
  clearEditorModelCache,
  editorModelField,
  editorModelOf,
} from "../editorModel";
import { pluginFenceConfig, type PluginFenceDeps } from "../pluginFence";

const RENDERERS = [
  {
    id: "com.example.chart.chart",
    info: "chart",
    match: "prefix" as const,
    caseSensitive: false,
    owner: { kind: "plugin" as const, pluginId: "com.example.chart" },
    requires: ["editor:decorate" as const],
  },
];

const deps = (renderers: PluginFenceDeps["renderers"]): PluginFenceDeps => ({
  renderers,
  docPath: "a.md",
  render: async () => ({ kind: "text", value: "x" }),
});

describe("M6-8G editorModel：围栏注册表随 facet 变化重建", () => {
  it("同一份原文、不同注册表：longform 不同，缓存按注册表引用分桶", () => {
    clearEditorModelCache();
    const doc = "```chart\nA --> B\n```\n";
    const plain = buildEditorModel(doc);
    expect(plain.longform.filter((r) => r.kind === "plugin-fence")).toEqual([]);
    const withPlugin = buildEditorModel(doc, RENDERERS);
    expect(withPlugin.longform.filter((r) => r.kind === "plugin-fence")).toHaveLength(1);
    // 再取一次默认注册表：不能被插件注册表的缓存命中
    expect(buildEditorModel(doc).longform.filter((r) => r.kind === "plugin-fence")).toEqual([]);
  });

  it("没有 `$` 的插件围栏文档也产出 longform 区间（门控涵盖围栏候选）", () => {
    clearEditorModelCache();
    const doc = "```chart\nA --> B\n```\n";
    expect(buildEditorModel(doc, RENDERERS).longform.map((r) => r.kind)).toEqual([
      "plugin-fence",
    ]);
  });

  it("editorModelField：facet 注入后重建，撤权后回到普通代码块", () => {
    clearEditorModelCache();
    const doc = "```chart\nA --> B\n```\n";
    let state = EditorState.create({
      doc,
      extensions: [editorModelField, pluginFenceConfig.of(deps(RENDERERS))],
    });
    expect(editorModelOf(state).longform.map((r) => r.kind)).toEqual(["plugin-fence"]);

    state = state.update({
      effects: StateEffect.reconfigure.of([editorModelField, pluginFenceConfig.of(deps([]))]),
    }).state;
    expect(editorModelOf(state).longform).toEqual([]);

    state = state.update({
      effects: StateEffect.reconfigure.of([
        editorModelField,
        pluginFenceConfig.of(deps(RENDERERS)),
      ]),
    }).state;
    expect(editorModelOf(state).longform.map((r) => r.kind)).toEqual(["plugin-fence"]);
  });

  it("facet 为同一引用时不重建模型（缓存命中，不重复 parse）", () => {
    clearEditorModelCache();
    const doc = "```chart\nA --> B\n```\n";
    const d = deps(RENDERERS);
    const state = EditorState.create({
      doc,
      extensions: [editorModelField, pluginFenceConfig.of(d)],
    });
    const before = editorModelOf(state);
    const after = editorModelOf(
      state.update({ selection: { anchor: 1 } }).state,
    );
    expect(after).toBe(before);
  });
});

import { describe, expect, it } from "vitest";
import { Compartment, EditorState } from "@codemirror/state";
import { EditorView } from "@codemirror/view";
import { danglingLinks, linkDisplayExtension } from "../linkDisplay";
import { sourceMode } from "../blockIds";

function makeView(doc: string, dangling: string[] = []) {
  const host = document.createElement("div");
  document.body.append(host);
  const comp = new Compartment();
  const view = new EditorView({
    state: EditorState.create({
      doc,
      extensions: [
        linkDisplayExtension(),
        danglingLinks.of(new Set(dangling)),
        comp.of(sourceMode.of(false)),
      ],
    }),
    parent: host,
  });
  return { view, host, comp };
}

describe("linkDisplay", () => {
  it("普通模式隐藏路径与方括号，只显示链接文字", () => {
    const { view, host } = makeView("前 [显示 **粗体**](b.md) 后");
    expect(view.state.doc.toString()).toBe("前 [显示 **粗体**](b.md) 后");
    expect(view.dom.querySelector(".cm-link-text")).toBeTruthy();
    expect(view.dom.textContent).not.toContain("b.md");
    expect(view.dom.textContent).toContain("显示");
    expect(view.dom.textContent).not.toContain("[显示");
    view.destroy();
    host.remove();
  });

  it("悬空链接显示目标已删除标记，保持快照文字", () => {
    const { view, host } = makeView("见 [历史快照](missing.md)。", [
      "[历史快照](missing.md)",
    ]);
    expect(view.dom.textContent).toContain("历史快照");
    expect(view.dom.textContent).toContain("目标已删除");
    expect(view.dom.querySelector(".cm-link-dangling-note")).toBeTruthy();
    expect(view.dom.textContent).not.toContain("missing.md");
    view.destroy();
    host.remove();
  });

  it("源码模式恢复完整链接语法", () => {
    const { view, host, comp } = makeView("[显示](b.md)");
    expect(view.dom.querySelector(".cm-link-text")).toBeTruthy();
    view.dispatch({ effects: comp.reconfigure(sourceMode.of(true)) });
    expect(view.dom.querySelector(".cm-link-text")).toBeNull();
    expect(view.dom.textContent).toContain("[显示](b.md)");
    view.destroy();
    host.remove();
  });

  it("代码围栏/行内代码里的链接不被当成链接装饰", () => {
    const { view, host } = makeView("`[代码](b.md)`\n\n```\n[围栏](c.md)\n```\n");
    expect(view.dom.querySelector(".cm-link-text")).toBeNull();
    expect(view.dom.textContent).toContain("b.md");
    view.destroy();
    host.remove();
  });

  it("嵌入段落只隐藏链接路径，保留 {.embed} 标记", () => {
    const { view, host } = makeView("[嵌入](b.md){.embed}");
    expect(view.dom.querySelector(".cm-link-text")?.textContent).toBe("嵌入");
    expect(view.dom.textContent).not.toContain("b.md");
    expect(view.dom.textContent).toContain("{.embed}");
    view.destroy();
    host.remove();
  });
});

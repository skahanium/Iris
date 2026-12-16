import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { LinkRecord } from "../../ipc/bindings/LinkRecord";
import type { OutlineItem } from "../../ipc/bindings/OutlineItem";
import { BacklinksPanel, type BacklinksState } from "../BacklinksPanel";
import { createOutlineOffsetStore } from "../outlineOffset";

function outline(level: number, text: string, start: number, address: string): OutlineItem {
  return { level, text, block_id: null, address, start_utf16: start };
}

function link(overrides: Partial<LinkRecord> = {}): LinkRecord {
  return {
    source_doc: "lit.md",
    source_block: "#1/¶2",
    source_text: "原文块： [历史快照](target.md#^a1b2c) 被引用。",
    target_doc: "target.md",
    target_block: "a1b2c",
    kind: "block",
    raw: "[历史快照](target.md#^a1b2c)",
    snapshot: "历史快照",
    status: "ok",
    ...overrides,
  };
}

const ready: BacklinksState = { kind: "ready" };

function renderPanel(
  overrides: Partial<Parameters<typeof BacklinksPanel>[0]> & { currentOffset?: number | null } = {},
) {
  const { currentOffset, ...rest } = overrides;
  const offsetStore = createOutlineOffsetStore();
  offsetStore.set(currentOffset ?? null);
  return render(
    <BacklinksPanel
      doc="target.md"
      tab="backlinks"
      items={[
        link(),
        link({
          source_doc: "dangling.md",
          source_block: "#1/¶1",
          source_text: "见 [丢失块快照](target.md#^zzzzz)。",
          target_block: "zzzzz",
          raw: "[丢失块快照](target.md#^zzzzz)",
          snapshot: "丢失块快照",
          status: "dangling",
        }),
      ]}
      state={ready}
      currentBlockId="a1b2c"
      titles={{ "lit.md": "文献", "dangling.md": "悬空源" }}
      outlineItems={[]}
      outlineState={ready}
      offsetStore={offsetStore}
      onTab={vi.fn()}
      onGoTo={vi.fn()}
      onGoToOutline={vi.fn()}
      {...rest}
    />,
  );
}

afterEach(cleanup);

describe("BacklinksPanel", () => {
  it("按来源分组，显示上下文与当前块朱砂线，悬空保留快照", () => {
    const { container } = renderPanel();
    expect(screen.getByText("文献")).toBeTruthy();
    expect(screen.getByText("悬空源")).toBeTruthy();
    expect(screen.getByText("［历史快照］")).toBeTruthy();
    expect(screen.getByText(/目标已删除/)).toBeTruthy();

    const current = screen.getByRole("button", { name: /跳转到 文献/ });
    expect(current.getAttribute("data-current")).toBe("true");
    expect(current.getAttribute("data-dangling")).toBe("false");
    const dangling = screen.getByRole("button", { name: /跳转到 悬空源/ });
    expect(dangling.getAttribute("data-current")).toBe("false");
    expect(dangling.getAttribute("data-dangling")).toBe("true");
    expect(container.textContent).toContain("反向链接 · 2");
    expect(container.textContent).toContain("悬空 1");
  });

  it("点击条目把整条记录交给宿主导航", () => {
    const onGoTo = vi.fn();
    renderPanel({ onGoTo });
    fireEvent.click(screen.getByRole("button", { name: /跳转到 文献/ }));
    expect(onGoTo).toHaveBeenCalledTimes(1);
    expect(onGoTo.mock.calls[0][0].source_doc).toBe("lit.md");
    expect(onGoTo.mock.calls[0][0].source_block).toBe("#1/¶2");
  });

  it("空态与索引错误态", () => {
    const { rerender } = renderPanel({
      items: [],
      state: { kind: "ready" },
    });
    expect(screen.getByText("还没有反向链接。")).toBeTruthy();

    rerender(
      <BacklinksPanel
        doc="target.md"
        tab="backlinks"
        items={[]}
        state={{ kind: "error", message: "INDEX_UNAVAILABLE" }}
        currentBlockId={null}
        titles={{}}
        outlineItems={[]}
        outlineState={ready}
        offsetStore={createOutlineOffsetStore()}
        onTab={vi.fn()}
        onGoTo={vi.fn()}
        onGoToOutline={vi.fn()}
      />,
    );
    expect(screen.getByRole("alert").textContent).toContain("索引不可用");
    expect(screen.getByRole("alert").textContent).toContain("INDEX_UNAVAILABLE");
  });

  it("大纲 tab 显示层级行、当前标题高亮、点击定位", () => {
    const onTab = vi.fn();
    const onGoToOutline = vi.fn();
    renderPanel({
      onTab,
      onGoToOutline,
      tab: "outline",
      outlineItems: [
        outline(1, "一", 0, "#1"),
        outline(2, "1.1", 10, "#2"),
        outline(2, "1.2", 30, "#3"),
      ],
      currentOffset: 12,
    });
    fireEvent.click(screen.getByRole("tab", { name: "反链" }));
    expect(onTab).toHaveBeenCalledWith("backlinks");
    fireEvent.click(screen.getByRole("tab", { name: "大纲" }));
    expect(screen.getByText("一")).toBeTruthy();
    expect(screen.getByText("1.1")).toBeTruthy();
    expect(screen.getByText("1.2")).toBeTruthy();
    // 光标 12 落在 1.1 区间 → 高亮 1.1
    const current = screen.getByText("1.1").getAttribute("data-current");
    expect(current).toBe("true");
    expect(screen.getByText("一").getAttribute("data-current")).toBe("false");
    fireEvent.click(screen.getByText("1.2"));
    expect(onGoToOutline).toHaveBeenCalledWith(
      expect.objectContaining({ text: "1.2", start_utf16: 30 }),
    );
  });

  it("大纲折叠隐藏子级，再点展开恢复", () => {
    renderPanel({
      tab: "outline",
      outlineItems: [
        outline(1, "一", 0, "#1"),
        outline(2, "1.1", 10, "#2"),
        outline(3, "1.1.1", 20, "#3"),
        outline(1, "二", 40, "#4"),
      ],
      outlineState: ready,
      currentOffset: null,
    });
    fireEvent.click(screen.getAllByTitle("折叠")[0]);
    expect(screen.queryByText("1.1")).toBeNull();
    expect(screen.queryByText("1.1.1")).toBeNull();
    expect(screen.getByText("二")).toBeTruthy();
    fireEvent.click(screen.getByTitle("展开"));
    expect(screen.getByText("1.1")).toBeTruthy();
    expect(screen.getByText("1.1.1")).toBeTruthy();
  });

  it("换文档重置折叠状态（地址跨文档不通用）", () => {
    const items = [
      outline(1, "一", 0, "#1"),
      outline(2, "1.1", 10, "#2"),
      outline(1, "二", 40, "#3"),
    ];
    const { rerender } = renderPanel({
      doc: "a.md",
      tab: "outline",
      outlineItems: items,
      outlineState: ready,
      currentOffset: null,
    });
    fireEvent.click(screen.getAllByTitle("折叠")[0]);
    expect(screen.queryByText("1.1")).toBeNull();

    rerender(
      <BacklinksPanel
        doc="b.md"
        tab="outline"
        items={[]}
        state={ready}
        currentBlockId={null}
        titles={{}}
        outlineItems={items}
        outlineState={ready}
        offsetStore={createOutlineOffsetStore()}
        onTab={vi.fn()}
        onGoTo={vi.fn()}
        onGoToOutline={vi.fn()}
      />,
    );
    expect(screen.getByText("1.1")).toBeTruthy();
  });

  it("大纲空态与错误态", () => {
    const { rerender } = renderPanel({ tab: "outline", outlineItems: [], outlineState: ready });
    expect(screen.getByText("这篇文档还没有标题。")).toBeTruthy();

    rerender(
      <BacklinksPanel
        doc="target.md"
        tab="outline"
        items={[]}
        state={ready}
        currentBlockId={null}
        titles={{}}
        outlineItems={[]}
        outlineState={{ kind: "error", message: "INDEX_UNAVAILABLE" }}
        offsetStore={createOutlineOffsetStore()}
        onTab={vi.fn()}
        onGoTo={vi.fn()}
        onGoToOutline={vi.fn()}
      />,
    );
    expect(screen.getByRole("alert").textContent).toContain("索引不可用");
  });
});

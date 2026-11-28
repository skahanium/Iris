import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { LinkRecord } from "../../ipc/bindings/LinkRecord";
import { BacklinksPanel, type BacklinksState } from "../BacklinksPanel";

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

function renderPanel(overrides: Partial<Parameters<typeof BacklinksPanel>[0]> = {}) {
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
      onTab={vi.fn()}
      onClose={vi.fn()}
      onGoTo={vi.fn()}
      {...overrides}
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
    expect(screen.getByText("悬空")).toBeTruthy();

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

  it("空态、索引错误态与收起源路径", () => {
    const onClose = vi.fn();
    const { rerender } = renderPanel({
      items: [],
      state: { kind: "ready" },
      onClose,
    });
    expect(screen.getByText("还没有反向链接。")).toBeTruthy();
    fireEvent.click(screen.getByLabelText("收起面板"));
    expect(onClose).toHaveBeenCalled();

    rerender(
      <BacklinksPanel
        doc="target.md"
        tab="backlinks"
        items={[]}
        state={{ kind: "error", message: "INDEX_UNAVAILABLE" }}
        currentBlockId={null}
        titles={{}}
        onTab={vi.fn()}
        onClose={vi.fn()}
        onGoTo={vi.fn()}
      />,
    );
    expect(screen.getByRole("alert").textContent).toContain("索引不可用");
    expect(screen.getByRole("alert").textContent).toContain("INDEX_UNAVAILABLE");
  });

  it("大纲/反链 tab 切换；大纲在 S3 只留占位", () => {
    const onTab = vi.fn();
    const { rerender } = renderPanel({ onTab });
    fireEvent.click(screen.getByRole("tab", { name: "大纲" }));
    expect(onTab).toHaveBeenCalledWith("outline");

    rerender(
      <BacklinksPanel
        doc="target.md"
        tab="outline"
        items={[]}
        state={ready}
        currentBlockId={null}
        titles={{}}
        onTab={onTab}
        onClose={vi.fn()}
        onGoTo={vi.fn()}
      />,
    );
    expect(screen.getByText("大纲将在 S4 提供。")).toBeTruthy();
    expect(screen.getByRole("tab", { name: "大纲" }).getAttribute("aria-selected")).toBe(
      "true",
    );
  });
});

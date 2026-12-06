import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { SearchPanel } from "../SearchPanel";

const { searchFullText } = vi.hoisted(() => ({ searchFullText: vi.fn() }));

vi.mock("../../ipc/commands", () => ({ searchFullText }));

function hit(overrides: Record<string, unknown> = {}) {
  return {
    path: "docs/a.md",
    title: "注意力",
    address: "#1/¶2",
    snippet: "中文段落包含注意力机制。",
    ranges: [{ start: 6, end: 11 }],
    score: 1,
    short_query: false,
    ...overrides,
  };
}

beforeEach(() => {
  searchFullText.mockReset();
  searchFullText.mockResolvedValue([hit()]);
});

afterEach(cleanup);

describe("SearchPanel", () => {
  it("输入防抖后展示结果，ranges 渲染为 mark，点击交给宿主", async () => {
    const onPick = vi.fn();
    render(<SearchPanel onPick={onPick} onClose={() => undefined} />);
    fireEvent.change(screen.getByLabelText("全文搜索"), { target: { value: "注意力机制" } });
    await waitFor(() => expect(searchFullText).toHaveBeenCalledWith("注意力机制"));
    expect(await screen.findByText("注意力")).toBeTruthy();
    expect(document.querySelector("mark")?.textContent).toBe("注意力机制");
    const result = document.querySelector<HTMLElement>("[data-search-result]");
    expect(result).toBeTruthy();
    fireEvent.click(result!);
    expect(onPick).toHaveBeenCalledWith(expect.objectContaining({ path: "docs/a.md" }));
  });

  it("查询变化后保留上一轮结果但标记过期，防抖期间 Enter 不打开旧命中", async () => {
    const onPick = vi.fn();
    render(<SearchPanel onPick={onPick} onClose={() => undefined} />);
    const input = screen.getByLabelText("全文搜索");
    fireEvent.change(input, { target: { value: "注意力机制" } });
    expect(await screen.findByText("注意力")).toBeTruthy();

    let resolveSecond: (rows: unknown[]) => void = () => undefined;
    searchFullText.mockReturnValueOnce(
      new Promise((resolve) => {
        resolveSecond = resolve as (rows: unknown[]) => void;
      }),
    );
    fireEvent.change(input, { target: { value: "新的查询" } });
    // 上一轮结果**继续渲染**（此前每次按键都清空，连续打字时列表反复
    // 「清空 → 150ms 空白 → 弹出」闪烁），但列表标记 stale 且禁止打开旧命中。
    expect(screen.getByText("注意力")).toBeTruthy();
    expect(document.querySelector('[data-stale="true"]')).toBeTruthy();
    fireEvent.keyDown(input, { key: "Enter" });
    expect(onPick).not.toHaveBeenCalled();

    resolveSecond([]);
    expect(await screen.findByText("没有匹配的结果。")).toBeTruthy();
    expect(document.querySelector('[data-stale="true"]')).toBeNull();
  });

  it("短查询显示回退提示；Enter 打开选中结果", async () => {
    searchFullText.mockResolvedValue([hit({ short_query: true, address: null })]);
    const onPick = vi.fn();
    const onMarker = vi.fn();
    render(<SearchPanel onPick={onPick} onClose={() => undefined} onMarker={onMarker} />);
    const input = screen.getByLabelText("全文搜索");
    fireEvent.change(input, { target: { value: "中文" } });
    await waitFor(() => expect(searchFullText).toHaveBeenCalledWith("中文"));
    expect(await screen.findByText(/短查询由字符扫描提供/)).toBeTruthy();
    expect(onMarker).toHaveBeenCalledWith(
      "search_results",
      expect.objectContaining({ short: true }),
    );
    fireEvent.keyDown(input, { key: "Enter" });
    expect(onPick).toHaveBeenCalledWith(expect.objectContaining({ address: null }));
  });

  it("空结果与错误状态", async () => {
    searchFullText.mockResolvedValueOnce([]);
    const { rerender } = render(<SearchPanel onPick={() => undefined} onClose={() => undefined} />);
    fireEvent.change(screen.getByLabelText("全文搜索"), { target: { value: "不存在" } });
    expect(await screen.findByText("没有匹配的结果。")).toBeTruthy();

    searchFullText.mockRejectedValueOnce({ message: "索引不可用" });
    rerender(<SearchPanel onPick={() => undefined} onClose={() => undefined} />);
    fireEvent.change(screen.getByLabelText("全文搜索"), { target: { value: "再试" } });
    expect(await screen.findByText("索引不可用")).toBeTruthy();
  });

  it("Esc 关闭", () => {
    const onClose = vi.fn();
    render(<SearchPanel onPick={() => undefined} onClose={onClose} />);
    fireEvent.keyDown(screen.getByLabelText("全文搜索"), { key: "Escape" });
    expect(onClose).toHaveBeenCalledTimes(1);
  });
});

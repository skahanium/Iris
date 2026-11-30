import { useRef } from "react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { act, cleanup, render, screen, waitFor } from "@testing-library/react";
import type { EditorView } from "@codemirror/view";
import type { OutlineItem } from "../../ipc/bindings/OutlineItem";
import { outline } from "../../ipc/commands";
import { usePanelQueries } from "../usePanelQueries";

vi.mock("../../ipc/commands", () => ({
  outline: vi.fn(),
  backlinksFor: vi.fn(),
  blockAt: vi.fn(),
}));

afterEach(() => {
  cleanup();
  vi.clearAllMocks();
});

function item(text: string, start = 0): OutlineItem {
  return { level: 1, text, block_id: null, address: `#${start}/¶1`, start_utf16: start };
}

function Harness({ doc }: { doc: string }) {
  const viewRef = useRef<EditorView | null>(null);
  const panel = usePanelQueries({
    doc,
    open: true,
    tab: "outline",
    viewRef,
  });
  return (
    <div>
      <span data-testid="state">{panel.outlineState.kind}</span>
      {panel.outlineItems.map((entry) => (
        <span key={entry.address}>{entry.text}</span>
      ))}
    </div>
  );
}

describe("usePanelQueries", () => {
  it("切换文档立即清空旧大纲，旧查询返回也不覆盖新文档", async () => {
    let resolveA: (items: OutlineItem[]) => void = () => undefined;
    let resolveB: (items: OutlineItem[]) => void = () => undefined;
    vi.mocked(outline).mockImplementation((doc: string) => {
      return new Promise((resolve) => {
        if (doc === "a.md") resolveA = resolve;
        else resolveB = resolve;
      });
    });

    const view = render(<Harness doc="a.md" />);
    await waitFor(() => expect(screen.getByTestId("state").textContent).toBe("loading"));
    await act(async () => resolveA([item("A")]));
    expect(await screen.findByText("A")).toBeTruthy();

    view.rerender(<Harness doc="b.md" />);
    expect(screen.queryByText("A")).toBeNull();
    await waitFor(() => expect(screen.getByTestId("state").textContent).toBe("loading"));

    // 旧请求晚到：不得把 A 重新塞回 B 的面板。
    await act(async () => resolveA([item("A")]));
    expect(screen.queryByText("A")).toBeNull();

    await act(async () => resolveB([item("B")]));
    expect(await screen.findByText("B")).toBeTruthy();
    expect(screen.queryByText("A")).toBeNull();
  });
});

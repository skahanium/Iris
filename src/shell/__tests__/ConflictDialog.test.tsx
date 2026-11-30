import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { ConflictDialog } from "../ConflictDialog";

afterEach(cleanup);

describe("ConflictDialog", () => {
  it("三个分支各触发对应回调", () => {
    const onReload = vi.fn();
    const onOverwrite = vi.fn();
    const onSaveAs = vi.fn();
    render(
      <ConflictDialog
        relPath="论文.md"
        onReload={onReload}
        onOverwrite={onOverwrite}
        onSaveAs={onSaveAs}
      />,
    );
    fireEvent.click(screen.getByText("重新载入"));
    expect(onReload).toHaveBeenCalled();
    fireEvent.click(screen.getByText("覆盖"));
    expect(onOverwrite).toHaveBeenCalled();
    fireEvent.click(screen.getByText("另存副本"));
    expect(onSaveAs).toHaveBeenCalled();
  });


  it("冲突必须显式选择：Esc 与背景点击都不关闭", () => {
    render(
      <ConflictDialog
        relPath="论文.md"
        onReload={vi.fn()}
        onOverwrite={vi.fn()}
        onSaveAs={vi.fn()}
      />,
    );
    fireEvent.keyDown(document, { key: "Escape" });
    expect(screen.getByRole("alertdialog", { name: "写入冲突" })).toBeTruthy();
    fireEvent.mouseDown(screen.getByTestId("conflict-backdrop"));
    expect(screen.getByRole("alertdialog", { name: "写入冲突" })).toBeTruthy();
  });

  it("展示冲突路径", () => {
    render(
      <ConflictDialog
        relPath="论文.md"
        onReload={vi.fn()}
        onOverwrite={vi.fn()}
        onSaveAs={vi.fn()}
      />,
    );
    expect(screen.getByText(/论文\.md/)).toBeTruthy();
  });
});

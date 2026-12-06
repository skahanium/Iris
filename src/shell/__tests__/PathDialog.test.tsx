import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { PathDialog } from "../PathDialog";

afterEach(cleanup);

describe("PathDialog", () => {
  it("预填并全选，Enter 提交；失败时保留错误", async () => {
    const onSubmit = vi.fn(async () => false);
    render(
      <PathDialog
        open
        title="重命名"
        hint="a.md"
        label="新文件名"
        initialValue="a.md"
        submitLabel="重命名"
        error="名称非法"
        onSubmit={onSubmit}
        onClose={() => undefined}
      />,
    );
    const input = screen.getByLabelText("新文件名") as HTMLInputElement;
    expect(input.value).toBe("a.md");
    expect(screen.getByText("名称非法")).toBeTruthy();
    fireEvent.change(input, { target: { value: "b.md" } });
    fireEvent.keyDown(input, { key: "Enter" });
    await waitFor(() => expect(onSubmit).toHaveBeenCalledWith("b.md"));
    // 对话框仍显示（父组件决定关闭）
    expect(screen.getByLabelText("新文件名")).toBeTruthy();
  });

  it("提交成功后由父组件卸载，不自行关闭", async () => {
    const onSubmit = vi.fn(async () => true);
    const onClose = vi.fn();
    const { rerender } = render(
      <PathDialog
        open
        title="移动"
        hint="a.md"
        label="目标文件夹"
        initialValue=""
        submitLabel="移动"
        onSubmit={onSubmit}
        onClose={onClose}
      />,
    );
    fireEvent.change(screen.getByLabelText("目标文件夹"), {
      target: { value: "notes" },
    });
    fireEvent.click(screen.getByRole("button", { name: "移动" }));
    await waitFor(() => expect(onSubmit).toHaveBeenCalledWith("notes"));
    expect(onClose).not.toHaveBeenCalled();
    rerender(
      <PathDialog
        open={false}
        title="移动"
        hint="a.md"
        label="目标文件夹"
        initialValue=""
        submitLabel="移动"
        onSubmit={onSubmit}
        onClose={onClose}
      />,
    );
    // v0.6.0 S3：关闭不再即时卸载——退场 --dur-exit 期间浮层仍在（Modal 的 exiting
    // 状态机），退场结束才卸载。
    expect(screen.queryByLabelText("目标文件夹")).not.toBeNull();
    await waitFor(() => {
      expect(screen.queryByLabelText("目标文件夹")).toBeNull();
    });
  });
});

import { useState } from "react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { Modal } from "../Modal";

afterEach(async () => {
  // 退场走真实定时器（--dur-exit ≈ 200ms）：先把上一用例遗留的退场定时器跑完，
  // 否则 popInert / 焦点还原会落到下一个用例里，把模块级 inertDepth 弄偏
  // （实测全量跑偶发红）。同时清掉**全部** #root，避免 getElementById 命中旧容器。
  await act(async () => {
    await new Promise((resolve) => setTimeout(resolve, 260));
  });
  cleanup();
  document.querySelectorAll("#root").forEach((node) => node.remove());
});

function Harness({ onClose }: { onClose?: () => void }) {
  const [open, setOpen] = useState(true);
  return (
    <>
      <button type="button" onClick={() => setOpen(true)}>
        重开
      </button>
      <Modal
        open={open}
        onClose={() => {
          onClose?.();
          setOpen(false);
        }}
        labelledBy="modal-title"
        testId="modal-backdrop"
      >
        <h2 id="modal-title">测试对话框</h2>
        <button type="button">第一项</button>
        <button type="button">第二项</button>
      </Modal>
    </>
  );
}

function TriggerHarness({ onClose }: { onClose?: () => void }) {
  const [open, setOpen] = useState(false);
  return (
    <>
      <button type="button" onClick={() => setOpen(true)}>
        打开
      </button>
      <Modal
        open={open}
        onClose={() => {
          onClose?.();
          setOpen(false);
        }}
        labelledBy="trigger-modal-title"
      >
        <h2 id="trigger-modal-title">触发对话框</h2>
        <button type="button">第一项</button>
      </Modal>
    </>
  );
}

describe("Modal", () => {
  it("渲染 aria-modal 对话框并聚焦首个可操作项", () => {
    render(<Harness />);
    const dialog = screen.getByRole("dialog", { name: "测试对话框" });
    expect(dialog.getAttribute("aria-modal")).toBe("true");
    expect(document.activeElement?.textContent).toBe("第一项");
  });

  it("Tab 在面板内循环", () => {
    render(<Harness />);
    const first = screen.getByRole("button", { name: "第一项" });
    const second = screen.getByRole("button", { name: "第二项" });
    second.focus();
    fireEvent.keyDown(document, { key: "Tab" });
    expect(document.activeElement).toBe(first);
    fireEvent.keyDown(document, { key: "Tab", shiftKey: true });
    expect(document.activeElement).toBe(second);
  });

  it("关闭后焦点回到触发按钮，背景 inert 恢复（退场期间保持 inert）", async () => {
    const root = document.createElement("div");
    root.id = "root";
    document.body.prepend(root);
    render(<TriggerHarness />, { container: root });
    const trigger = screen.getByRole("button", { name: "打开" });
    trigger.focus();
    fireEvent.click(trigger);
    expect(root.hasAttribute("inert")).toBe(true);
    expect(document.activeElement?.textContent).toBe("第一项");
    fireEvent.keyDown(document, { key: "Escape" });
    // v0.6.0 S3：退场期间浮层仍在 DOM、背景仍 inert、焦点**未**还原——否则背景在
    // 浮层还在淡出时就可交互、焦点跳到正在淡出的浮层后面。
    expect(screen.queryByRole("dialog")).not.toBeNull();
    expect(root.hasAttribute("inert")).toBe(true);
    expect(document.activeElement).not.toBe(trigger);
    await waitFor(() => {
      expect(root.hasAttribute("inert")).toBe(false);
    });
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(document.activeElement).toBe(trigger);
  });

  it("退场中重开不会泄漏 inert（inertDepth 引用计数）", async () => {
    const root = document.createElement("div");
    root.id = "root";
    document.body.prepend(root);
    render(<TriggerHarness />, { container: root });
    fireEvent.click(screen.getByRole("button", { name: "打开" }));
    expect(root.hasAttribute("inert")).toBe(true);
    fireEvent.keyDown(document, { key: "Escape" });
    // 退场定时器还没走完就重开：effect 重跑会清掉还原定时器，若同时再 pushInert
    // 会让 inertDepth 永久停在 1，背景再也解不了冻。
    fireEvent.click(screen.getByRole("button", { name: "打开" }));
    expect(root.hasAttribute("inert")).toBe(true);
    fireEvent.keyDown(document, { key: "Escape" });
    await waitFor(() => {
      expect(root.hasAttribute("inert")).toBe(false);
    });
  });

  it("Esc 与背景点击关闭；退场后卸载", async () => {
    const onClose = vi.fn();
    render(<Harness onClose={onClose} />);
    fireEvent.keyDown(document, { key: "Escape" });
    expect(onClose).toHaveBeenCalledTimes(1);
    // v0.6.0 S3：关闭不再即时卸载，退场 --dur-exit 后才卸载。
    expect(screen.queryByRole("dialog")).not.toBeNull();
    await waitFor(() => {
      expect(screen.queryByRole("dialog")).toBeNull();
    });
    fireEvent.click(screen.getByRole("button", { name: "重开" }));
    fireEvent.mouseDown(screen.getByTestId("modal-backdrop"));
    expect(onClose).toHaveBeenCalledTimes(2);
  });

  it("退场期间点背景不再重复触发 onClose", () => {
    const onClose = vi.fn();
    render(<Harness onClose={onClose} />);
    fireEvent.keyDown(document, { key: "Escape" });
    expect(onClose).toHaveBeenCalledTimes(1);
    // 退场中浮层 pointer-events: none（CSS），且 onMouseDown 里有 exiting 守卫。
    fireEvent.mouseDown(screen.getByTestId("modal-backdrop"));
    expect(onClose).toHaveBeenCalledTimes(1);
  });
});

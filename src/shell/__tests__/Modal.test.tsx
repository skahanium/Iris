import { useState } from "react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { Modal } from "../Modal";

afterEach(() => {
  cleanup();
  document.getElementById("root")?.remove();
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

  it("关闭后焦点回到触发按钮，背景 inert 恢复", () => {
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
    expect(root.hasAttribute("inert")).toBe(false);
    expect(document.activeElement).toBe(trigger);
  });

  it("Esc 与背景点击关闭；关闭后焦点还原", () => {
    const onClose = vi.fn();
    render(<Harness onClose={onClose} />);
    fireEvent.keyDown(document, { key: "Escape" });
    expect(onClose).toHaveBeenCalledTimes(1);
    expect(screen.queryByRole("dialog")).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "重开" }));
    fireEvent.mouseDown(screen.getByTestId("modal-backdrop"));
    expect(onClose).toHaveBeenCalledTimes(2);
  });
});

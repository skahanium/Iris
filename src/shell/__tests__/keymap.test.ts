import { afterEach, describe, expect, it, vi } from "vitest";
import { bindShortcuts } from "../keymap";

let unbind: (() => void) | null = null;

afterEach(() => {
  unbind?.();
  unbind = null;
});

function fire(init: KeyboardEventInit): KeyboardEvent {
  const event = new KeyboardEvent("keydown", { cancelable: true, ...init });
  window.dispatchEvent(event);
  return event;
}

describe("bindShortcuts", () => {
  it("匹配 Cmd 组合并阻止默认行为", () => {
    const handler = vi.fn();
    unbind = bindShortcuts([{ key: "k", meta: true, handler }]);
    const event = fire({ key: "k", metaKey: true });
    expect(handler).toHaveBeenCalledTimes(1);
    expect(event.defaultPrevented).toBe(true);
  });

  it("未按 Cmd 不触发", () => {
    const handler = vi.fn();
    unbind = bindShortcuts([{ key: "k", meta: true, handler }]);
    fire({ key: "k" });
    expect(handler).not.toHaveBeenCalled();
  });

  it("组合输入态（isComposing）一律忽略", () => {
    const handler = vi.fn();
    unbind = bindShortcuts([{ key: "k", meta: true, handler }]);
    const event = new KeyboardEvent("keydown", { key: "k", metaKey: true });
    Object.defineProperty(event, "isComposing", { value: true });
    window.dispatchEvent(event);
    expect(handler).not.toHaveBeenCalled();
  });

  it("组合期间与 compositionend 宽限内不触发", () => {
    const handler = vi.fn();
    unbind = bindShortcuts([{ key: "k", meta: true, handler }]);
    window.dispatchEvent(new CompositionEvent("compositionstart"));
    fire({ key: "k", metaKey: true });
    expect(handler).not.toHaveBeenCalled();
    window.dispatchEvent(new CompositionEvent("compositionend"));
    fire({ key: "k", metaKey: true });
    expect(handler).not.toHaveBeenCalled();
  });

  it("模态打开时全局快捷键让位", () => {
    const handler = vi.fn();
    const modal = document.createElement("div");
    modal.setAttribute("data-modal", "");
    document.body.append(modal);
    unbind = bindShortcuts([{ key: "k", meta: true, handler }]);
    fire({ key: "k", metaKey: true });
    expect(handler).not.toHaveBeenCalled();
    modal.remove();
  });

  it("解绑后不再触发", () => {
    const handler = vi.fn();
    const stop = bindShortcuts([{ key: "k", meta: true, handler }]);
    stop();
    fire({ key: "k", metaKey: true });
    expect(handler).not.toHaveBeenCalled();
  });
});

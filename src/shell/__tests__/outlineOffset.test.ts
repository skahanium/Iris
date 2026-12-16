// v0.12.12 / B5 A：大纲偏移 store —— App 只写、BacklinksPanel 只读。
import { describe, expect, it, vi } from "vitest";
import { createOutlineOffsetStore } from "../outlineOffset";

describe("outlineOffset store", () => {
  it("读写、值变化才通知、取消订阅", () => {
    const store = createOutlineOffsetStore();
    expect(store.get()).toBeNull();
    const onChange = vi.fn();
    const off = store.subscribe(onChange);
    store.set(12);
    expect(store.get()).toBe(12);
    expect(onChange).toHaveBeenCalledTimes(1);
    store.set(12);
    expect(onChange).toHaveBeenCalledTimes(1);
    store.set(null);
    expect(onChange).toHaveBeenCalledTimes(2);
    off();
    store.set(5);
    expect(onChange).toHaveBeenCalledTimes(2);
    expect(store.get()).toBe(5);
  });

  it("订阅者在回调中退订不影响其他订阅者", () => {
    const store = createOutlineOffsetStore();
    const calls: string[] = [];
    const offA = store.subscribe(() => {
      calls.push("a");
      offA();
    });
    store.subscribe(() => calls.push("b"));
    store.set(1);
    store.set(2);
    expect(calls).toEqual(["a", "b", "b"]);
  });
});

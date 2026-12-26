import { afterEach, describe, expect, it } from "vitest";
import {
  IME_GRACE_MS,
  createImeTracker,
  imeGraceActive,
  resetImeStateForTests,
  setImeClockForTests,
} from "../../shared/ime";

afterEach(() => {
  resetImeStateForTests();
});

describe("imeGraceActive（模块级守卫）", () => {
  it("组合中与 compositionend 宽限期内为 true（注入时钟，不再真实等待）", () => {
    let now = 1_000;
    setImeClockForTests(() => now);
    window.dispatchEvent(new CompositionEvent("compositionstart"));
    expect(imeGraceActive()).toBe(true);
    window.dispatchEvent(new CompositionEvent("compositionend"));
    expect(imeGraceActive()).toBe(true);
    now += IME_GRACE_MS - 1;
    expect(imeGraceActive()).toBe(true);
    now += 1;
    expect(imeGraceActive()).toBe(false);
  });

  it("孤儿 compositionend（无配对 start）不武装宽限窗口", () => {
    let now = 5_000;
    setImeClockForTests(() => now);
    window.dispatchEvent(new CompositionEvent("compositionend"));
    expect(imeGraceActive()).toBe(false);
    now += 1;
    expect(imeGraceActive()).toBe(false);
  });

  it("reset 之后迟到的 compositionend 仍不武装宽限窗口（C45 失败模式）", () => {
    const now = 9_000;
    setImeClockForTests(() => now);
    window.dispatchEvent(new CompositionEvent("compositionstart"));
    resetImeStateForTests();
    setImeClockForTests(() => now);
    // 迟到事件：模块级守卫已归零，没有配对的 start。
    window.dispatchEvent(new CompositionEvent("compositionend"));
    expect(imeGraceActive()).toBe(false);
  });

  it("不注入时钟时仍走 performance.now()", async () => {
    window.dispatchEvent(new CompositionEvent("compositionstart"));
    expect(imeGraceActive()).toBe(true);
    window.dispatchEvent(new CompositionEvent("compositionend"));
    expect(imeGraceActive()).toBe(true);
    await new Promise((resolve) => setTimeout(resolve, IME_GRACE_MS + 20));
    expect(imeGraceActive()).toBe(false);
  });
});

describe("createImeTracker（组件级守卫）", () => {
  it("组合中 / 宽限期内 / 过期 / 孤儿 end / event.isComposing", () => {
    let now = 0;
    setImeClockForTests(() => now);
    const tracker = createImeTracker();
    const plain = { isComposing: false };

    expect(tracker.isComposing(plain)).toBe(false);

    tracker.onEnd(); // 孤儿 end：不得武装宽限窗口
    expect(tracker.isComposing(plain)).toBe(false);

    tracker.onStart();
    expect(tracker.isComposing(plain)).toBe(true);

    tracker.onEnd();
    now += IME_GRACE_MS - 1;
    expect(tracker.isComposing(plain)).toBe(true);
    now += 1;
    expect(tracker.isComposing(plain)).toBe(false);

    // 事件自带的 isComposing 优先，不受时钟影响。
    expect(tracker.isComposing({ isComposing: true })).toBe(true);

    tracker.onStart();
    tracker.reset();
    expect(tracker.isComposing(plain)).toBe(false);
  });

  it("宽限窗口长度可覆盖（graceMs 参数）", () => {
    let now = 0;
    setImeClockForTests(() => now);
    const tracker = createImeTracker();
    tracker.onStart();
    tracker.onEnd();
    now += 50;
    expect(tracker.isComposing({ isComposing: false }, 100)).toBe(true);
    expect(tracker.isComposing({ isComposing: false }, 10)).toBe(false);
  });
});

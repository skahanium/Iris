// 输入法组合态守卫。
//
// WebKit 在组合取消（Esc）或结束（空格/回车）时，可能先发 compositionend，
// 再给 keydown 一个 isComposing=false 的事件；只看 isComposing 会让面板误关
// 或误执行。组合结束后保留一个很短的宽限窗口，把紧随其后的按键仍视为组合态。
//
// v0.13.4（debt C45）：
// 1. **时钟单源**——模块级守卫与组件级守卫共用同一个可注入时钟（`setImeClockForTests`），
//    不再各自调 `performance.now()`；测试不再靠真实等待 120ms。
// 2. **孤儿 compositionend 不武装宽限窗口**——只有先见过 `compositionstart` 的
//    `compositionend` 才结束组合态并开窗。迟到的异步 `compositionend`（C45 的失败模式：
//    单跑绿、全量偶发红）因此不会再让 Esc 守卫吞掉按键。真实 IME 一定 start 先于 end，
//    生产行为不变。
// 3. **语义只有一份**——`createImeTracker()` 是唯一实现，模块级守卫与
//    `CommandPalette` / `UnifiedSearch` 共用；`isImeComposing(event, composing, endedAt)`
//    那套「组件自持状态 + 外部传参」的重复实现已删除。

export const IME_GRACE_MS = 100;

let nowFn: () => number = () => performance.now();

/** 当前时钟读数（模块级与组件级守卫共用）。 */
export function imeNow(): number {
  return nowFn();
}

/**
 * 仅测试使用：注入时钟（传 `null` 恢复 `performance.now()`）。
 *
 * `resetImeStateForTests()` 会一并恢复缺省时钟，所以每个用例开头（`src/testSetup.ts`
 * 的 `beforeEach`）都从真实时钟起步，注入不会跨用例泄漏。
 */
export function setImeClockForTests(fn: (() => number) | null): void {
  nowFn = fn ?? (() => performance.now());
}

export interface ImeTracker {
  /** 组合开始（`compositionstart`）。 */
  onStart(): void;
  /** 组合结束（`compositionend`）；没有配对的 `onStart` 时忽略（孤儿事件）。 */
  onEnd(): void;
  /** 组合中或刚结束的宽限窗口：按键仍归输入法，不交给编辑器命令。 */
  isComposing(
    event: Pick<KeyboardEvent, "isComposing">,
    graceMs?: number,
  ): boolean;
  /** 归零组合态与宽限窗口（不恢复时钟）。 */
  reset(): void;
}

export function createImeTracker(): ImeTracker {
  let composing = false;
  let compositionEndedAt = Number.NEGATIVE_INFINITY;
  return {
    onStart() {
      composing = true;
    },
    onEnd() {
      if (!composing) return; // 孤儿 end：不得武装宽限窗口
      composing = false;
      compositionEndedAt = nowFn();
    },
    isComposing(event, graceMs = IME_GRACE_MS) {
      return (
        event.isComposing ||
        composing ||
        nowFn() - compositionEndedAt < graceMs
      );
    },
    reset() {
      composing = false;
      compositionEndedAt = Number.NEGATIVE_INFINITY;
    },
  };
}

const globalTracker = createImeTracker();
if (typeof window !== "undefined") {
  window.addEventListener(
    "compositionstart",
    () => {
      globalTracker.onStart();
    },
    true,
  );
  window.addEventListener(
    "compositionend",
    () => {
      globalTracker.onEnd();
    },
    true,
  );
}

/** 组合中或刚结束的宽限窗口：按键仍归输入法，不交给编辑器命令。 */
export function imeGraceActive(graceMs = IME_GRACE_MS): boolean {
  return globalTracker.isComposing({ isComposing: false }, graceMs);
}

/**
 * 仅测试使用：清掉跨用例残留的组合态与宽限窗口，并恢复缺省时钟（不进生产路径）。
 *
 * 组合态是**模块级 wall-clock 状态**：`compositionstart` 只置 `composing = true`，
 * 若某个用例没有配对的 `compositionend`（或事件落在别的元素上但冒泡到 window），
 * 后续用例里所有 Esc / 快捷键都会被 `imeGraceActive()` 吞掉——表现为「同一份代码
 * 单跑绿、全量跑偶发红」。`src/testSetup.ts` 在每个用例前调用本函数把它归零；
 * 本用例内**迟到的** `compositionend` 由「孤儿 end 不武装宽限窗口」规则挡住。
 */
export function resetImeStateForTests(): void {
  globalTracker.reset();
  setImeClockForTests(null);
}

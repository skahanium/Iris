// 输入法组合态守卫。
//
// WebKit 在组合取消（Esc）或结束（空格/回车）时，可能先发 compositionend，
// 再给 keydown 一个 isComposing=false 的事件；只看 isComposing 会让面板误关
// 或误执行。组合结束后保留一个很短的宽限窗口，把紧随其后的按键仍视为组合态。

export const IME_GRACE_MS = 100;

let composing = false;
let compositionEndedAt = Number.NEGATIVE_INFINITY;
if (typeof window !== "undefined") {
  window.addEventListener(
    "compositionstart",
    () => {
      composing = true;
    },
    true,
  );
  window.addEventListener(
    "compositionend",
    () => {
      composing = false;
      compositionEndedAt = performance.now();
    },
    true,
  );
}

/** 组合中或刚结束的宽限窗口：按键仍归输入法，不交给编辑器命令。 */
export function imeGraceActive(graceMs = IME_GRACE_MS): boolean {
  return composing || performance.now() - compositionEndedAt < graceMs;
}

export function isImeComposing(
  event: Pick<KeyboardEvent, "isComposing">,
  composing: boolean,
  compositionEndedAt: number,
  graceMs = IME_GRACE_MS,
): boolean {
  return (
    event.isComposing ||
    composing ||
    performance.now() - compositionEndedAt < graceMs
  );
}

/**
 * 仅测试使用：清掉跨用例残留的组合态与宽限窗口（不进生产路径）。
 *
 * 组合态是**模块级 wall-clock 状态**：`compositionstart` 只置 `composing = true`，
 * 若某个用例没有配对的 `compositionend`（或事件落在别的元素上但冒泡到 window），
 * 后续用例里所有 Esc / 快捷键都会被 `imeGraceActive()` 吞掉——表现为「同一份代码
 * 单跑绿、全量跑偶发红」。`src/testSetup.ts` 在每个用例前调用本函数把它归零。
 */
export function resetImeStateForTests(): void {
  composing = false;
  compositionEndedAt = Number.NEGATIVE_INFINITY;
}

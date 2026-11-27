// 输入法组合态守卫。
//
// WebKit 在组合取消（Esc）或结束（空格/回车）时，可能先发 compositionend，
// 再给 keydown 一个 isComposing=false 的事件；只看 isComposing 会让面板误关
// 或误执行。组合结束后保留一个很短的宽限窗口，把紧随其后的按键仍视为组合态。

export const IME_GRACE_MS = 100;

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

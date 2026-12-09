/**
 * 读 CSS 动效时长 token（ms）。
 *
 * 单一真相在 `src/design/tokens.css`；JS 侧的 `setTimeout` 不写死数值——v0.6.0 S3
 * 之前 `App.tsx` 有两处硬编码（toast 的 `hold - 120`、右栏退场的 `160`），与 CSS 的
 * `--dur-fast` / `--dur-base` 只靠人工对齐。
 *
 * jsdom（vitest）不加载 CSS Modules，自定义属性取不到，故留兜底表；兜底值与
 * tokens.css 的一致性由 `scripts/check-design-consistency.sh` 规则 1 对拍
 * （与 `MERMAID_TOKEN_FALLBACK` 同一范式）。
 *
 * `prefers-reduced-motion` 下返回 0：spec §3.5「尊重减少动态效果」——退场时长归零
 * 即等价于即时卸载。
 */
export const MOTION_TOKEN_FALLBACK: Readonly<Record<string, string>> = {
  "--dur-enter": "160ms",
  "--dur-exit": "120ms",
  "--dur-caret": "1200ms",
};

export function motionMs(token: keyof typeof MOTION_TOKEN_FALLBACK): number {
  const fallback = Number.parseFloat(MOTION_TOKEN_FALLBACK[token]) || 0;
  if (typeof window === "undefined") return fallback;
  if (window.matchMedia?.("(prefers-reduced-motion: reduce)").matches) return 0;
  const raw = getComputedStyle(document.documentElement)
    .getPropertyValue(token)
    .trim();
  if (!raw) return fallback;
  if (raw.endsWith("ms")) return Number.parseFloat(raw) || fallback;
  if (raw.endsWith("s")) return (Number.parseFloat(raw) || 0) * 1000 || fallback;
  return fallback;
}

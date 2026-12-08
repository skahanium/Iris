// 通用拖拽分隔条：左栏、右栏、文件树上下格共用。
// 指针拖动 + 键盘调整 + aria-valuenow，避免三套重复实现。

import { useRef } from "react";
import type { HTMLAttributes, KeyboardEvent, PointerEvent } from "react";
import styles from "./Resizer.module.css";

export interface ResizerProps
  extends Omit<HTMLAttributes<HTMLDivElement>, "onChange"> {
  orientation: "vertical" | "horizontal";
  value: number;
  min: number;
  max: number;
  step?: number;
  label: string;
  onChange: (next: number) => void;
  /**
   * 分隔条在被调元素**左侧/上侧**时置 true（右栏）：向右拖 = 面板变窄。
   * v0.9.0 S9 修——此前两侧共用 `value + (current − start)`，左栏拖右变宽是对的，
   * 右栏拖右却也变宽，方向反了。
   */
  invert?: boolean;
}

export function Resizer({
  orientation,
  value,
  min,
  max,
  step = 8,
  label,
  onChange,
  invert = false,
  className,
  ...rest
}: ResizerProps) {
  const drag = useRef<{ start: number; value: number } | null>(null);
  const clamp = (next: number) => Math.min(Math.max(next, min), max);
  /** 把「指针位移」换成「值变化」，按分隔条相对被调元素的位置决定方向。 */
  const apply = (delta: number) => onChange(clamp(value + (invert ? -delta : delta)));

  const onPointerDown = (event: PointerEvent<HTMLDivElement>) => {
    event.preventDefault();
    drag.current = {
      start: orientation === "vertical" ? event.clientX : event.clientY,
      value,
    };
    // v0.6.0 S3：拖拽期间禁用被拖元素的宽度过渡（spec §3.5）——否则每次 pointermove
    // 都被 transition 拖慢，拖拽手感发黏。CSS 侧按 :root[data-resizing] 关闭过渡。
    document.documentElement.dataset.resizing = "true";
    const move = (ev: globalThis.PointerEvent) => {
      const state = drag.current;
      if (!state) return;
      const current = orientation === "vertical" ? ev.clientX : ev.clientY;
      const delta = current - state.start;
      onChange(clamp(state.value + (invert ? -delta : delta)));
    };
    const up = () => {
      drag.current = null;
      delete document.documentElement.dataset.resizing;
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", up);
    };
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", up);
  };

  const onKeyDown = (event: KeyboardEvent<HTMLDivElement>) => {
    const decrease =
      orientation === "vertical" ? "ArrowLeft" : "ArrowUp";
    const increase =
      orientation === "vertical" ? "ArrowRight" : "ArrowDown";
    if (event.key === decrease) {
      event.preventDefault();
      apply(-step);
    } else if (event.key === increase) {
      event.preventDefault();
      apply(step);
    } else if (event.key === "Home") {
      event.preventDefault();
      onChange(min);
    } else if (event.key === "End") {
      event.preventDefault();
      onChange(max);
    }
  };

  return (
    <div
      {...rest}
      className={`${styles.resizer} ${
        orientation === "vertical" ? styles.vertical : styles.horizontal
      } ${className ?? ""}`}
      role="separator"
      aria-orientation={orientation}
      aria-label={label}
      aria-valuemin={min}
      aria-valuemax={max}
      aria-valuenow={Math.round(value)}
      tabIndex={0}
      onPointerDown={onPointerDown}
      onKeyDown={onKeyDown}
    />
  );
}

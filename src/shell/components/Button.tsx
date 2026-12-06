// 共享按钮（v0.6.0 S4）。样式与契约见 Button.module.css。
//
// 两种形态：
//   - 动作按钮（默认 size="md"）：variant primary / secondary / danger / ghost。
//     只收编「语义上是动作按钮、形状匹配 canonical」的调用点；stepper / 表头排序触发 /
//     上下文色按钮不迁（理由见 Button.module.css 头注释）。
//   - 图标按钮（size="icon"）：**必须**有 aria-label（编译期强制），命中区由组件保证
//     ≥24×24（spec §3.5），视觉尺寸仍由调用点 className 决定（14px chipRemove 与
//     24px gear 共存）。图标按钮**不套 .button 基类**——基类的 28px 高 / 内边距 /
//     发丝边框会与各站点的视觉尺寸冲突，两套单类选择器的胜出还依赖 import 顺序。
//
// props 全量透传（`...rest`）：data-* / aria-* / onClick / disabled / title / ref
// 都不需要组件逐个列举——收编的价值是**一处定义语义**，不是把调用点的属性搬进组件。

import { forwardRef } from "react";
import type { ButtonHTMLAttributes, ReactNode } from "react";
import styles from "./Button.module.css";

export type ButtonVariant = "primary" | "secondary" | "danger" | "ghost";

type Base = Omit<ButtonHTMLAttributes<HTMLButtonElement>, "aria-label"> & {
  /** 前置图标（与 children 之间由 .button 的 gap 分隔）。 */
  icon?: ReactNode;
};

export type ButtonProps =
  | (Base & {
      size?: "md";
      /** 默认 `secondary`：主按钮必须显式写 `variant="primary"`，避免「末位即主按钮」的隐式约定。 */
      variant?: ButtonVariant;
      "aria-label"?: string;
    })
  | (Base & {
      size: "icon";
      /** 图标按钮没有可见文本，aria-label 是它唯一的可访问名——编译期强制。 */
      "aria-label": string;
      /** 图标按钮不套 variant（视觉由调用点 className 决定）。 */
      variant?: never;
    });

export const Button = forwardRef<HTMLButtonElement, ButtonProps>(function Button(
  { size = "md", variant, icon, className, children, type = "button", ...rest },
  ref,
) {
  const composed =
    size === "icon"
      ? `${styles.icon} ${className ?? ""}`
      : `${styles.button} ${styles[variant ?? "secondary"]} ${className ?? ""}`;
  return (
    <button ref={ref} type={type} className={composed.trim()} {...rest}>
      {icon}
      {children}
    </button>
  );
});

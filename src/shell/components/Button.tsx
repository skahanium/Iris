// 共享动作按钮（v0.6.0 S4）。样式与契约见 Button.module.css。
//
// 只收编「语义上是动作按钮、形状匹配 canonical」的调用点；stepper / 表头排序触发 /
// 上下文色按钮不迁（理由见 Button.module.css 头注释）。
//
// props 全量透传（`...rest`）：data-* / aria-* / onClick / disabled / title / ref
// 都不需要组件逐个列举——收编的价值是**一处定义 variant 语义**，不是把调用点的
// 属性搬进组件。

import { forwardRef } from "react";
import type { ButtonHTMLAttributes, ReactNode } from "react";
import styles from "./Button.module.css";

export type ButtonVariant = "primary" | "secondary" | "danger" | "ghost";

export interface ButtonProps extends ButtonHTMLAttributes<HTMLButtonElement> {
  /** 默认 `secondary`：主按钮必须显式写 `variant="primary"`，避免「末位即主按钮」的隐式约定。 */
  variant?: ButtonVariant;
  /** 前置图标（与 children 之间由 .button 的 gap 分隔）。 */
  icon?: ReactNode;
}

export const Button = forwardRef<HTMLButtonElement, ButtonProps>(function Button(
  { variant = "secondary", icon, className, children, type = "button", ...rest },
  ref,
) {
  return (
    <button
      ref={ref}
      type={type}
      className={`${styles.button} ${styles[variant]} ${className ?? ""}`.trim()}
      {...rest}
    >
      {icon}
      {children}
    </button>
  );
});

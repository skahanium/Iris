// 共享模态外壳：portal、焦点陷阱、Esc、背景 inert、焦点还原。
// 视觉语言（遮罩/圆角/阴影/层级）只在 Overlay.module.css 维护。

import { useEffect, useRef } from "react";
import type { ReactNode, RefObject } from "react";
import { createPortal } from "react-dom";
import { imeGraceActive } from "../shared/ime";
import styles from "./Overlay.module.css";

export interface ModalProps {
  open: boolean;
  onClose?: () => void;
  role?: "dialog" | "alertdialog";
  labelledBy: string;
  describedBy?: string;
  variant?: "dialog" | "palette";
  dismissOnBackdrop?: boolean;
  dismissOnEsc?: boolean;
  initialFocusRef?: RefObject<HTMLElement | null>;
  className?: string;
  testId?: string;
  children: ReactNode;
}

const FOCUSABLE =
  'button:not([disabled]), [href], input:not([disabled]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"])';

/**
 * `inert` 引用计数：两个浮层叠加（设置 + 冲突）时，关掉上面那个不能立刻把背景
 * 恢复可交互——下面那个还开着。此前无条件 removeAttribute 会造成背景提前解冻。
 */
let inertDepth = 0;

function pushInert(): void {
  inertDepth += 1;
  if (inertDepth === 1) document.getElementById("root")?.setAttribute("inert", "");
}

function popInert(): void {
  inertDepth = Math.max(0, inertDepth - 1);
  if (inertDepth === 0) document.getElementById("root")?.removeAttribute("inert");
}

export function Modal({
  open,
  onClose,
  role = "dialog",
  labelledBy,
  describedBy,
  variant = "dialog",
  dismissOnBackdrop = true,
  dismissOnEsc = true,
  initialFocusRef,
  className,
  testId,
  children,
}: ModalProps) {
  const panelRef = useRef<HTMLDivElement>(null);
  const closeRef = useRef(onClose);
  closeRef.current = onClose;
  const initialRef = useRef(initialFocusRef);
  initialRef.current = initialFocusRef;

  useEffect(() => {
    if (!open) return;
    const previous = document.activeElement as HTMLElement | null;
    pushInert();

    const panel = panelRef.current;
    const focusables = () =>
      Array.from(panel?.querySelectorAll<HTMLElement>(FOCUSABLE) ?? []);
    const target = initialRef.current?.current ?? focusables()[0] ?? panel;
    target?.focus();

    const onKeyDown = (event: KeyboardEvent) => {
      if (event.defaultPrevented) return;
      // 中文组合态（含 compositionend 后的短宽限）不把 Esc 当关闭
      if (event.isComposing || imeGraceActive()) return;
      if (event.key === "Escape" && dismissOnEsc) {
        event.preventDefault();
        closeRef.current?.();
        return;
      }
      if (event.key !== "Tab") return;
      const items = focusables();
      if (items.length === 0) {
        event.preventDefault();
        panel?.focus();
        return;
      }
      const first = items[0];
      const last = items[items.length - 1];
      const active = document.activeElement;
      if (event.shiftKey && (active === first || !panel?.contains(active))) {
        event.preventDefault();
        last.focus();
      } else if (!event.shiftKey && (active === last || !panel?.contains(active))) {
        event.preventDefault();
        first.focus();
      }
    };

    /*
     * 捕获阶段监听：React 17+ 把合成事件委托在 root 容器 / portal 容器上，合成
     * handler 里的 stopPropagation 会调用原生 stopPropagation——事件在 portal
     * 容器就停了，冒泡阶段永远到不了 document。PathDialog 的输入框正是这样
     * 打穿 focus trap 的（焦点在输入框时 Tab 完全绕过陷阱）。捕获阶段先于
     * portal 容器的冒泡监听，绕开这个断链。
     */
    document.addEventListener("keydown", onKeyDown, true);
    return () => {
      document.removeEventListener("keydown", onKeyDown, true);
      popInert();
      previous?.focus?.();
    };
  }, [open, dismissOnEsc]);

  if (!open) return null;

  return createPortal(
    <div
      className={`${styles.backdrop} ${
        variant === "palette" ? styles.paletteBackdrop : styles.dialogBackdrop
      }`}
      data-modal-backdrop
      data-testid={testId}
      onMouseDown={(event) => {
        if (dismissOnBackdrop && event.target === event.currentTarget) {
          closeRef.current?.();
        }
      }}
    >
      <div
        ref={panelRef}
        className={`${styles.panel} ${
          variant === "palette" ? styles.palettePanel : styles.dialogPanel
        } ${className ?? ""}`}
        role={role}
        aria-modal="true"
        aria-labelledby={labelledBy}
        aria-describedby={describedBy}
        tabIndex={-1}
        data-modal
      >
        {children}
      </div>
    </div>,
    document.body,
  );
}

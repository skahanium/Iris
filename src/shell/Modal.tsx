// 共享模态外壳：portal、焦点陷阱、Esc、背景 inert、焦点还原。
// 视觉语言（遮罩/圆角/阴影/层级）只在 Overlay.module.css 维护。

import { useEffect, useRef } from "react";
import type { ReactNode, RefObject } from "react";
import { createPortal } from "react-dom";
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
    const root = document.getElementById("root");
    root?.setAttribute("inert", "");

    const panel = panelRef.current;
    const focusables = () =>
      Array.from(panel?.querySelectorAll<HTMLElement>(FOCUSABLE) ?? []);
    const target = initialRef.current?.current ?? focusables()[0] ?? panel;
    target?.focus();

    const onKeyDown = (event: KeyboardEvent) => {
      if (event.defaultPrevented) return;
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

    document.addEventListener("keydown", onKeyDown);
    return () => {
      document.removeEventListener("keydown", onKeyDown);
      root?.removeAttribute("inert");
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

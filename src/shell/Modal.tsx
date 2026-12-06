// 共享模态外壳：portal、焦点陷阱、Esc、背景 inert、焦点还原、进退场。
// 视觉语言（遮罩/圆角/阴影/层级/动画）只在 Overlay.module.css 维护。

import { useEffect, useRef, useState } from "react";
import type { ReactNode, RefObject } from "react";
import { createPortal } from "react-dom";
import { imeGraceActive } from "../shared/ime";
import { motionMs } from "./motion";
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

  /*
   * v0.6.0 S3：退场期间浮层必须留在 DOM 里（否则动画无处播放），而背景要**保持
   * inert**、焦点**不能提前还原**——否则背景在浮层还在淡出时就可交互、焦点跳到
   * 正在淡出的浮层后面。故把「inert / 焦点还原」从 effect cleanup 里挪到退场结束。
   *
   * `inertPushed` 引用计数防「退场中重开」：open false→true 时 effect 重跑会再
   * pushInert，而上一次退场排的还原定时器被清掉——不设这个 guard 会让 inertDepth
   * 永久停在 1，背景再也解不了冻。
   */
  const previousRef = useRef<HTMLElement | null>(null);
  const inertPushed = useRef(false);
  const restoreTimer = useRef<ReturnType<typeof setTimeout> | null>(null);
  const [exiting, setExiting] = useState(false);
  const wasOpen = useRef(open);

  const restoreFocusAndInert = () => {
    if (inertPushed.current) {
      popInert();
      inertPushed.current = false;
    }
    previousRef.current?.focus?.();
    previousRef.current = null;
  };

  useEffect(() => {
    if (!open) return;
    if (restoreTimer.current) {
      clearTimeout(restoreTimer.current);
      restoreTimer.current = null;
    }
    if (!inertPushed.current) {
      previousRef.current = document.activeElement as HTMLElement | null;
      pushInert();
      inertPushed.current = true;
    }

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
      const ms = motionMs("--dur-exit");
      if (ms <= 0) {
        restoreFocusAndInert();
        return;
      }
      restoreTimer.current = setTimeout(() => {
        restoreTimer.current = null;
        restoreFocusAndInert();
      }, ms);
    };
  }, [open, dismissOnEsc]);

  // 退场：open 由 true→false 时多挂一个 --dur-exit，再卸载。
  // `wasOpen` 挡住「从未打开过」的首次挂载，否则 closed 状态会闪一下浮层。
  useEffect(() => {
    if (open) {
      wasOpen.current = true;
      setExiting(false);
      return;
    }
    if (!wasOpen.current) return;
    wasOpen.current = false;
    const ms = motionMs("--dur-exit");
    if (ms <= 0) return; // 减少动态效果：等价于即时卸载
    setExiting(true);
    const timer = setTimeout(() => setExiting(false), ms);
    return () => clearTimeout(timer);
  }, [open]);

  // 组件被销毁时兜底：不能留下 inert 或丢失的焦点。
  useEffect(
    () => () => {
      if (restoreTimer.current) clearTimeout(restoreTimer.current);
      restoreFocusAndInert();
    },
    [],
  );

  if (!open && !exiting) return null;

  return createPortal(
    <div
      className={`${styles.backdrop} ${
        variant === "palette" ? styles.paletteBackdrop : styles.dialogBackdrop
      }`}
      data-modal-backdrop
      data-exiting={exiting ? "true" : undefined}
      data-testid={testId}
      onMouseDown={(event) => {
        if (exiting) return;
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

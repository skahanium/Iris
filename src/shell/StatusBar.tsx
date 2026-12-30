import { useCallback, useEffect, useRef, useState } from "react";
import type { IndexStatus } from "../ipc/bindings/IndexStatus";
import {
  AlertIcon,
  CheckIcon,
  ClockIcon,
  GearIcon,
  InfoIcon,
  LinkIcon,
} from "./icons";
import { Button } from "./components/Button";
import { UI_COPY } from "./copy";
import type { StatusBarSlot } from "./pluginSlots";
import styles from "./StatusBar.module.css";

export interface ParseErrorItem {
  path: string;
  message: string;
}

export interface StatusBarProps {
  version: string;
  vaultName: string | null;
  index: IndexStatus | null;
  parseErrors: ParseErrorItem[];
  saveState: string | null;
  onOpenSettings: () => void;
  /**
   * 解析错误浮层的受控开关（v0.15.2 步骤 03）：视图顶部的「查看解析错误」入口复用本浮层，
   * 由上层打开。缺省（未传）时仍走组件内部状态，既有行为不变。
   */
  errorsOpen?: boolean;
  onErrorsOpenChange?: (open: boolean) => void;
  /**
   * M6-8G：已按准入筛过的状态栏插槽项（`pluginId` → `contributionId` 升序）。
   * 缺省为空——零插件 / 无快照时状态栏与之前完全一样。
   */
  pluginSlots?: readonly StatusBarSlot[];
  /** 点击插槽项：由根组件注入的 `plugin_slot_activate` 调用（壳不 import ipc 值）。 */
  onActivateSlot?: (pluginId: string, contributionId: string) => void;
}

/**
 * M6-8G：manifest `icon` token → 宿主图标。白名单 `gear` / `info` / `warning` /
 * `check` / `clock` / `link`（`SLOT_ICONS`）；未知（或 null）即无图标——不拿一个
 * 默认图标冒充未知 token。
 */
function slotIcon(token: string | null, size: number) {
  switch (token) {
    case "gear":
      return <GearIcon size={size} />;
    case "info":
      return <InfoIcon size={size} />;
    case "warning":
      return <AlertIcon size={size} />;
    case "check":
      return <CheckIcon size={size} />;
    case "clock":
      return <ClockIcon size={size} />;
    case "link":
      return <LinkIcon size={size} />;
    default:
      return null;
  }
}

/**
 * 状态栏（v0.9.0 / M3e）。
 *
 * 此前常驻四段元信息：版本号、库名·篇数·**块数**、索引状态、**「解析错误 0 条」**。
 * 「块」是内核数据模型的词汇，用户不知道是什么；零值不该占位；版本号在「关于」里已经
 * 有。现在只留三件用户会看的事：这是哪个库、索引好了没有、有没有解析错误（有才出现）。
 */
export function StatusBar({
  version,
  vaultName,
  index,
  parseErrors,
  saveState,
  onOpenSettings,
  errorsOpen: errorsOpenProp,
  onErrorsOpenChange,
  pluginSlots = [],
  onActivateSlot,
}: StatusBarProps) {
  const [internalOpen, setInternalOpen] = useState(false);
  // 受控优先：上层传了 errorsOpen 就以它为准（视图入口打开的正是这一份浮层）。
  const errorsOpen = errorsOpenProp ?? internalOpen;
  const setErrorsOpen = useCallback(
    (open: boolean) => {
      setInternalOpen(open);
      onErrorsOpenChange?.(open);
    },
    [onErrorsOpenChange],
  );
  const errorRef = useRef<HTMLDivElement>(null);
  /*
   * v0.9.0 S9：计数与列表**必须同源**。此前计数取 `index.parse_errors`（index_status
   * 的计数器），列表取 `parseErrors`（index_errors 的完整清单）——两个 IPC 各自刷新，
   * 一旦错开就会出现「解析错误 5 条」但按钮 disabled、点了没反应的死控件
   * （或反之：有清单但计数为 0，整段不渲染）。
   * `index_errors` 内核侧是 `SELECT … WHERE parse_status = 'error'` 无上限，列表长度即
   * 完整计数，故以列表为唯一来源。
   */
  const parseCount = parseErrors.length;
  const canShowErrors = parseCount > 0;
  const errorsVisible = errorsOpen && canShowErrors;
  const indexText = !index
    ? "—"
    : index.state === "indexing"
      ? `索引中 ${index.done}/${index.total}`
      : index.state === "unavailable"
        ? UI_COPY.indexUnavailable
        : "索引完成";

  useEffect(() => {
    if (!errorsVisible) return;
    const onPointerDown = (event: PointerEvent) => {
      if (!errorRef.current?.contains(event.target as Node)) {
        setErrorsOpen(false);
      }
    };
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") setErrorsOpen(false);
    };
    document.addEventListener("pointerdown", onPointerDown);
    document.addEventListener("keydown", onKeyDown);
    return () => {
      document.removeEventListener("pointerdown", onPointerDown);
      document.removeEventListener("keydown", onKeyDown);
    };
  }, [errorsVisible, setErrorsOpen]);

  return (
    <footer className={styles.bar}>
      <div className={styles.left}>
        <Button
          size="icon"
          type="button"
          className={styles.gear}
          onClick={onOpenSettings}
          aria-label="设置"
          title="设置"
          data-chrome-settings
        >
          <GearIcon size={16} />
        </Button>
        {vaultName ? (
          <>
            {/* v0.10.2：只留库名——篇数在侧栏库头与「笔记」分区标签已各出现一次，
                状态栏是第三次（debt 布局 §A.5）。 */}
            <span className={styles.vault}>
              <span className={styles.vaultName} title={vaultName}>
                {vaultName}
              </span>
            </span>
            <span className={styles.item} data-testid="index-state">
              {indexText}
              {index?.state === "indexing" && index.total > 0 && (
                // v0.6.0 S3：索引进度此前只有「索引中 12/40」文本，读不出速率与剩余。
                // 数据源（index.progress 事件）早已有 done/total，此前未消费。
                <span
                  className={styles.indexTrack}
                  role="progressbar"
                  aria-label="索引进度"
                  aria-valuemin={0}
                  aria-valuemax={index.total}
                  aria-valuenow={index.done}
                >
                  <span
                    className={styles.indexFill}
                    style={{
                      transform: `scaleX(${Math.round((index.done / index.total) * 100) / 100})`,
                    }}
                  />
                </span>
              )}
            </span>
          </>
        ) : (
          <>
            <span className={styles.item}>Iris {version}</span>
            <span className={styles.item} data-testid="index-state">
              {indexText}
            </span>
          </>
        )}
        {/* 零值不占位：没有解析错误时这一段不出现 */}
        {parseCount > 0 && (
          <div className={styles.errorWrap} ref={errorRef}>
            <button
              type="button"
              className={styles.errorButton}
              data-testid="parse-errors"
              aria-expanded={errorsVisible}
              aria-controls="parse-error-list"
              disabled={!canShowErrors}
              title={canShowErrors ? "查看解析错误" : "没有解析错误"}
              onClick={() => setErrorsOpen(!errorsOpen)}
            >
              解析错误 {parseCount} 条
            </button>
            {errorsOpen && canShowErrors && (
              <ul
                id="parse-error-list"
                className={styles.errorList}
                aria-label="解析错误列表"
              >
                {parseErrors.map((error) => (
                  <li key={error.path}>
                    <span className={styles.errorPath}>{error.path}</span>
                    <span>{error.message}</span>
                  </li>
                ))}
              </ul>
            )}
          </div>
        )}
        {pluginSlots.length > 0 && (
          <div className={styles.slots} role="group" aria-label="插件状态栏项">
            {pluginSlots.map((slot) => (
              <button
                key={`${slot.pluginId}:${slot.contributionId}`}
                type="button"
                className={styles.slotButton}
                data-plugin-slot={slot.contributionId}
                title={`${slot.label}（插件：${slot.pluginId}）`}
                onClick={() => onActivateSlot?.(slot.pluginId, slot.contributionId)}
              >
                {slotIcon(slot.icon, 14)}
                <span className={styles.slotLabel}>{slot.label}</span>
              </button>
            ))}
          </div>
        )}
      </div>

      <div className={styles.right}>
        {saveState && (
          <span className={styles.saveState} aria-live="polite" data-testid="save-state">
            {saveState}
          </span>
        )}
      </div>
    </footer>
  );
}

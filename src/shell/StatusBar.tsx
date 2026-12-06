import { useEffect, useRef, useState } from "react";
import type { IndexStatus } from "../ipc/bindings/IndexStatus";
import { GearIcon } from "./icons";
import { Button } from "./components/Button";
import styles from "./StatusBar.module.css";

export interface ParseErrorItem {
  path: string;
  message: string;
}

export interface StatusBarProps {
  version: string;
  vaultName: string | null;
  docCount: number;
  blockCount: number;
  index: IndexStatus | null;
  parseErrors: ParseErrorItem[];
  saveState: string | null;
  onOpenSettings: () => void;
}

/** 状态栏（S3）：库、文档/块数、索引状态、解析错误计数（可展开）。 */
export function StatusBar({
  version,
  vaultName,
  docCount,
  blockCount,
  index,
  parseErrors,
  saveState,
  onOpenSettings,
}: StatusBarProps) {
  const [errorsOpen, setErrorsOpen] = useState(false);
  const errorRef = useRef<HTMLDivElement>(null);
  const parseCount = index?.parse_errors ?? parseErrors.length;
  const canShowErrors = parseErrors.length > 0;
  const indexText = !index
    ? "—"
    : index.state === "indexing"
      ? `索引中 ${index.done}/${index.total}`
      : index.state === "unavailable"
        ? "索引不可用"
        : "就绪";

  useEffect(() => {
    if (!errorsOpen) return;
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
  }, [errorsOpen]);

  return (
    <footer className={styles.bar}>
      <div className={styles.left}>
        <Button size="icon"
          type="button"
          className={styles.gear}
          onClick={onOpenSettings}
          aria-label="设置"
          title="设置"
          data-chrome-settings
        >
          <GearIcon size={20} />
        </Button>
        <span className={styles.item}>Iris {version}</span>
        <span className={`${styles.item} ${styles.vault}`}>
          {vaultName ? (
            <>
              <span className={styles.vaultName} title={vaultName}>
                {vaultName}
              </span>
              <span> · {docCount} 篇</span>
              <span className={styles.blocks}> · {blockCount} 块</span>
            </>
          ) : (
            "未打开库"
          )}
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
                style={{ width: `${Math.round((index.done / index.total) * 100)}%` }}
              />
            </span>
          )}
        </span>
        <div className={styles.errorWrap} ref={errorRef}>
          <button
            type="button"
            className={styles.errorButton}
            data-testid="parse-errors"
            aria-expanded={errorsOpen}
            disabled={!canShowErrors}
            title={canShowErrors ? "查看解析错误" : "没有解析错误"}
            onClick={() => setErrorsOpen((open) => !open)}
          >
            解析错误 {parseCount} 条
          </button>
          {errorsOpen && canShowErrors && (
            <ul className={styles.errorList} aria-label="解析错误列表">
              {parseErrors.map((error) => (
                <li key={error.path}>
                  <span className={styles.errorPath}>{error.path}</span>
                  <span>{error.message}</span>
                </li>
              ))}
            </ul>
          )}
        </div>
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

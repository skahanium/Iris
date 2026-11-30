import { useState } from "react";
import type { IndexStatus } from "../ipc/bindings/IndexStatus";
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
  commandCount: number;
  onOpenSettings: () => void;
}

/** 状态栏（S3）：vault、文档/块数、索引状态、解析错误计数（可展开）。 */
export function StatusBar({
  version,
  vaultName,
  docCount,
  blockCount,
  index,
  parseErrors,
  saveState,
  commandCount,
  onOpenSettings,
}: StatusBarProps) {
  const [errorsOpen, setErrorsOpen] = useState(false);
  const indexText = !index
    ? "—"
    : index.state === "indexing"
      ? `索引中 ${index.done}/${index.total}`
      : index.state === "unavailable"
        ? "索引不可用"
        : "就绪";

  return (
    <footer className={styles.bar}>
      <button
        type="button"
        className={styles.gear}
        onClick={onOpenSettings}
        aria-label="设置"
        title="设置"
      >
        <svg
          width="16"
          height="16"
          viewBox="0 0 24 24"
          fill="none"
          stroke="currentColor"
          strokeWidth="1.7"
          strokeLinecap="round"
          strokeLinejoin="round"
          aria-hidden="true"
        >
          <path d="M12.22 2h-.44a2 2 0 0 0-2 2v.18a2 2 0 0 1-1 1.73l-.43.25a2 2 0 0 1-2 0l-.15-.08a2 2 0 0 0-2.73.73l-.22.38a2 2 0 0 0 .73 2.73l.15.1a2 2 0 0 1 1 1.72v.51a2 2 0 0 1-1 1.74l-.15.09a2 2 0 0 0-.73 2.73l.22.38a2 2 0 0 0 2.73.73l.15-.08a2 2 0 0 1 2 0l.43.25a2 2 0 0 1 1 1.73V20a2 2 0 0 0 2 2h.44a2 2 0 0 0 2-2v-.18a2 2 0 0 1 1-1.73l.43-.25a2 2 0 0 1 2 0l.15.08a2 2 0 0 0 2.73-.73l.22-.39a2 2 0 0 0-.73-2.73l-.15-.08a2 2 0 0 1-1-1.74v-.5a2 2 0 0 1 1-1.74l.15-.09a2 2 0 0 0 .73-2.73l-.22-.38a2 2 0 0 0-2.73-.73l-.15.08a2 2 0 0 1-2 0l-.43-.25a2 2 0 0 1-1-1.73V4a2 2 0 0 0-2-2z" />
          <circle cx="12" cy="12" r="3" />
        </svg>
      </button>
      <span>Iris {version}</span>
      <span>
        {vaultName ? `${vaultName} · ${docCount} 篇 · ${blockCount} 块` : "未打开 vault"}
      </span>
      <span data-testid="index-state">{indexText}</span>
      <button
        type="button"
        className={styles.errorButton}
        data-testid="parse-errors"
        aria-expanded={errorsOpen}
        onClick={() => setErrorsOpen((o) => !o)}
      >
        {index?.parse_errors ? `解析错误 ${index.parse_errors}` : "解析错误 0"}
      </button>
      <span data-testid="save-state">{saveState}</span>
      <span>{commandCount} 条命令</span>
      {errorsOpen && parseErrors.length > 0 && (
        <ul className={styles.errorList}>
          {parseErrors.map((e) => (
            <li key={e.path}>
              <span className={styles.errorPath}>{e.path}</span>
              <span>{e.message}</span>
            </li>
          ))}
        </ul>
      )}
    </footer>
  );
}

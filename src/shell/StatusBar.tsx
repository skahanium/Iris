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

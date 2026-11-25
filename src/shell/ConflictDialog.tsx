import styles from "./ConflictDialog.module.css";

export interface ConflictDialogProps {
  relPath: string;
  onReload: () => void;
  onOverwrite: () => void;
  onSaveAs: () => void;
}

/** 写入冲突三选一（spec §3.4）：默认不覆盖。 */
export function ConflictDialog({
  relPath,
  onReload,
  onOverwrite,
  onSaveAs,
}: ConflictDialogProps) {
  return (
    <div className={styles.backdrop} data-testid="conflict-backdrop">
      <div className={styles.panel} role="alertdialog" aria-label="写入冲突">
        <p className={styles.title}>写入冲突</p>
        <p className={styles.message}>
          「{relPath}」已在外部修改。请选择处理方式：
        </p>
        <div className={styles.actions}>
          <button type="button" className={styles.primary} onClick={onReload}>
            重新载入
          </button>
          <button type="button" className={styles.danger} onClick={onOverwrite}>
            覆盖
          </button>
          <button type="button" className={styles.secondary} onClick={onSaveAs}>
            另存副本
          </button>
        </div>
      </div>
    </div>
  );
}

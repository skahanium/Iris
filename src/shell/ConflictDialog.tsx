import { Modal } from "./Modal";
import styles from "./ConflictDialog.module.css";

export interface ConflictDialogProps {
  relPath: string;
  onReload: () => void;
  onOverwrite: () => void;
  onSaveAs: () => void;
}

/** 写入冲突三选一（spec §3.4）：默认不覆盖，必须明确选择。 */
export function ConflictDialog({
  relPath,
  onReload,
  onOverwrite,
  onSaveAs,
}: ConflictDialogProps) {
  return (
    <Modal
      open
      role="alertdialog"
      labelledBy="conflict-title"
      describedBy="conflict-message"
      dismissOnBackdrop={false}
      dismissOnEsc={false}
      testId="conflict-backdrop"
    >
      <p id="conflict-title" className={styles.title}>
        写入冲突
      </p>
      <p id="conflict-message" className={styles.message}>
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
    </Modal>
  );
}

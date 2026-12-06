// S5：重命名/移动共用输入弹窗。校验失败由调用方回传 error，弹窗不关闭。

import { useEffect, useRef, useState } from "react";
import { Modal } from "./Modal";
import { Button } from "./components/Button";
import styles from "./PathDialog.module.css";

export interface PathDialogProps {
  open: boolean;
  title: string;
  hint: string;
  label: string;
  initialValue: string;
  submitLabel: string;
  error?: string | null;
  onSubmit: (value: string) => Promise<boolean>;
  onClose: () => void;
}

export function PathDialog({
  open,
  title,
  hint,
  label,
  initialValue,
  submitLabel,
  error,
  onSubmit,
  onClose,
}: PathDialogProps) {
  const [value, setValue] = useState(initialValue);
  const [busy, setBusy] = useState(false);
  const inputRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    if (open) {
      setValue(initialValue);
      setBusy(false);
    }
  }, [open, initialValue]);

  const submit = async () => {
    if (busy) return;
    setBusy(true);
    try {
      await onSubmit(value);
    } finally {
      setBusy(false);
    }
  };

  return (
    <Modal
      open={open}
      onClose={onClose}
      labelledBy="path-dialog-title"
      describedBy="path-dialog-hint"
      initialFocusRef={inputRef}
    >
      <h2 id="path-dialog-title" className={styles.title}>
        {title}
      </h2>
      <p id="path-dialog-hint" className={styles.hint}>
        {hint}
      </p>
      <input
        ref={inputRef}
        className={styles.input}
        aria-label={label}
        value={value}
        onFocus={(event) => event.currentTarget.select()}
        onChange={(event) => setValue(event.target.value)}
        onKeyDown={(event) => {
          event.stopPropagation();
          if (event.key === "Enter") void submit();
          if (event.key === "Escape") {
            event.preventDefault();
            onClose();
          }
        }}
      />
      {error && <p className={styles.error}>{error}</p>}
      <div className={styles.actions}>
        <Button variant="secondary" onClick={onClose}>
          取消
        </Button>
        <Button variant="primary" disabled={busy} onClick={() => void submit()}>
          {submitLabel}
        </Button>
      </div>
    </Modal>
  );
}

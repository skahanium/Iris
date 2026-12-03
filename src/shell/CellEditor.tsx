// 视图单元格编辑（M2 S5）：点击单元格 → 类型控件 → property.set（活动缓冲协议）。
// 控件与 PropertiesPanel 同语义（properties.ts 纯函数共享），但不嵌面板布局。
// Enter/失焦提交、Esc 还原；写失败由上层 toast 并保留草稿。

import { useEffect, useRef, useState } from "react";
import type { PropDef } from "../ipc/bindings/PropDef";
import { isDirtyValue, textToValue, validateText } from "./properties";
import type { PropValue } from "./properties";

export interface CellEditorProps {
  /** 当前单元格值（属性值形态）。 */
  value: PropValue;
  /** 字段定义（type/options）；缺失 = 未知类型 → 只读文本框提示。 */
  def: PropDef | undefined;
  readOnly: boolean;
  docPaths: string[];
  onCommit: (value: PropValue | null) => Promise<boolean>;
  onCancel: () => void;
}

function toInputText(value: PropValue): string {
  if (value === null || value === undefined) return "";
  if (Array.isArray(value)) return value.join(", ");
  return String(value);
}

export function CellEditor({
  value,
  def,
  readOnly,
  docPaths,
  onCommit,
  onCancel,
}: CellEditorProps) {
  const type = def?.type ?? "text";
  const [draft, setDraft] = useState(() => toInputText(value));
  const [error, setError] = useState("");
  const inputRef = useRef<HTMLInputElement | HTMLSelectElement | null>(null);
  const committedRef = useRef(false);

  useEffect(() => {
    inputRef.current?.focus();
    if (inputRef.current instanceof HTMLInputElement && type !== "checkbox") {
      inputRef.current.select();
    }
  }, [type]);

  const submit = async () => {
    if (readOnly || committedRef.current) return;
    const msg = validateText(type, draft);
    if (msg) {
      setError(msg);
      return;
    }
    const next = textToValue(type, draft);
    if (next === undefined) {
      setError("取值无效");
      return;
    }
    if (!isDirtyValue(value, next)) {
      onCancel();
      return;
    }
    committedRef.current = true;
    const ok = await onCommit(next);
    if (!ok) {
      committedRef.current = false;
      setError("写入失败，已保留草稿");
    }
  };

  const onKeyDown = (event: React.KeyboardEvent) => {
    if (event.key === "Escape") {
      event.preventDefault();
      event.stopPropagation();
      onCancel();
      return;
    }
    if (event.key === "Enter" && type !== "multi_select" && type !== "note_refs") {
      event.preventDefault();
      event.stopPropagation();
      void submit();
    }
    event.stopPropagation();
  };

  const shared = {
    ref: (el: HTMLInputElement | HTMLSelectElement | null) => {
      inputRef.current = el;
    },
    disabled: readOnly,
    "aria-label": `编辑 ${def?.label ?? ""}`.trim(),
    onKeyDown,
  } as const;

  if (type === "checkbox") {
    return (
      <label style={{ display: "inline-flex", alignItems: "center", gap: 6 }}>
        <input
          type="checkbox"
          checked={value === true}
          disabled={readOnly}
          aria-label={def?.label ?? "切换"}
          onChange={(e) => {
            setDraft(e.target.checked ? "true" : "false");
            void onCommit(e.target.checked);
          }}
          onKeyDown={onKeyDown}
        />
        <span>{value === true ? "是" : "否"}</span>
      </label>
    );
  }

  if (type === "select" && def?.options?.length) {
    return (
      <select
        {...shared}
        value={draft}
        className={undefined}
        onChange={(e) => {
          setDraft(e.target.value);
          const next = textToValue(type, e.target.value);
          if (next !== undefined) void onCommit(next);
        }}
        onBlur={() => {
          if (!committedRef.current) void submit();
        }}
        style={{ width: "100%", height: 28 }}
      >
        <option value="">—</option>
        {def.options.map((opt) => (
          <option key={opt} value={opt}>
            {opt}
          </option>
        ))}
      </select>
    );
  }

  if (type === "multi_select" || type === "note_refs") {
    const items = draft
      .split(",")
      .map((s) => s.trim())
      .filter((s) => s !== "");
    return (
      <div
        onKeyDown={onKeyDown}
        style={{ display: "flex", flexDirection: "column", gap: 4, width: "100%" }}
      >
        <div style={{ display: "flex", flexWrap: "wrap", gap: 4 }}>
          {items.map((item) => (
            <button
              key={item}
              type="button"
              onClick={() => {
                const next = items.filter((x) => x !== item).join(", ");
                setDraft(next);
                void onCommit(textToValue(type, next) ?? null);
              }}
              title="移除"
            >
              {item} ×
            </button>
          ))}
        </div>
        <input
          ref={(el) => {
            inputRef.current = el;
          }}
          value=""
          list={type === "note_refs" ? "view-cell-note-paths" : undefined}
          placeholder="输入后回车添加"
          disabled={readOnly}
          aria-label={def?.label ?? "添加"}
          onKeyDown={(e) => {
            e.stopPropagation();
            if (e.key === "Escape") {
              onCancel();
              return;
            }
            if (e.key !== "Enter") return;
            e.preventDefault();
            const raw = (e.target as HTMLInputElement).value.trim();
            if (!raw) return;
            const next = [...items, raw].join(", ");
            setDraft(next);
            (e.target as HTMLInputElement).value = "";
            void onCommit(textToValue(type, next) ?? null);
          }}
        />
        {type === "note_refs" && (
          <datalist id="view-cell-note-paths">
            {docPaths.map((p) => (
              <option key={p} value={p} />
            ))}
          </datalist>
        )}
      </div>
    );
  }

  return (
    <div style={{ display: "flex", flexDirection: "column", gap: 2, width: "100%" }}>
      <input
        {...shared}
        type={type === "number" ? "number" : type === "date" ? "date" : "text"}
        value={draft}
        inputMode={type === "number" ? "decimal" : undefined}
        placeholder={type === "date" ? "YYYY-MM-DD" : undefined}
        onChange={(e) => {
          setDraft(e.target.value);
          setError("");
        }}
        onBlur={() => {
          if (!committedRef.current) void submit();
        }}
        style={{ width: "100%", height: 28 }}
      />
      {error ? (
        <div role="alert" style={{ color: "var(--danger, #b33)", fontSize: 11 }}>
          {error}
        </div>
      ) : null}
    </div>
  );
}

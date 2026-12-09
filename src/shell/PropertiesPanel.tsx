// M1b S3：属性面板（屏 5）。右栏 tab 内容区；一次只提交一个键。

import { useEffect, useMemo, useRef, useState } from "react";
import type { PropertiesSnapshot } from "../ipc/bindings/PropertiesSnapshot";
import type { TypesSnapshot } from "../ipc/bindings/TypesSnapshot";
import {
  buildRows,
  isDirtyValue,
  panelReadonly,
  readError,
  textToValue,
  typesView,
  validateText,
  valueToText,
  type FieldRow,
  type PropValue,
} from "./properties";
import { CloseIcon } from "./icons";
import { Button } from "./components/Button";
import styles from "./PropertiesPanel.module.css";
import { UI_COPY } from "./copy";

export type PropertiesLoadState = "idle" | "loading" | "ready" | "error";

export interface PropertiesPanelProps {
  doc: string | null;
  snapshot: PropertiesSnapshot | null;
  types: TypesSnapshot | null;
  typesMalformed: boolean;
  state: PropertiesLoadState;
  loadError?: string;
  /** 写回进行中（禁用控件） */
  busy: boolean;
  /** 文档清单（note_ref 候选与「未找到」判定） */
  docPaths: string[];
  /** 提交单键；value=null 删除；返回是否成功 */
  onCommit: (key: string, value: PropValue | null) => Promise<boolean>;
  /** 类型引导：写入 type 键 */
  onChooseType: (type: string) => Promise<boolean>;
}

interface Draft {
  text: string;
  dirty: boolean;
  error: string;
}

export function PropertiesPanel({
  doc,
  snapshot,
  types,
  typesMalformed,
  state,
  loadError,
  busy,
  docPaths,
  onCommit,
  onChooseType,
}: PropertiesPanelProps) {
  const rows = useMemo(() => buildRows(snapshot, types), [snapshot, types]);
  const view = typesView(types, typesMalformed);
  const guard = panelReadonly(snapshot, view);
  const parseError = readError(snapshot);
  const readonly = guard.readonly || parseError !== null;

  const [drafts, setDrafts] = useState<Record<string, Draft>>({});
  const [addOpen, setAddOpen] = useState(false);
  const [typePick, setTypePick] = useState("");
  const docRef = useRef(doc);
  const addMenuRef = useRef<HTMLDivElement | null>(null);

  /*
   * v0.9.0 S9：「添加字段」菜单此前**只有两条关闭路径**——点触发器或点某个菜单项。
   * 点别处、Esc、Tab 出去都不关，菜单会一直挂在面板上；`addMenuRef` 声明并挂上去了
   * 却从未被读（死 ref）。按 FileTree / StatusBar 的既有做法补齐外部点击 + Esc。
   */
  useEffect(() => {
    if (!addOpen) return;
    const onPointerDown = (event: PointerEvent) => {
      if (!addMenuRef.current?.contains(event.target as Node)) setAddOpen(false);
    };
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") setAddOpen(false);
    };
    document.addEventListener("pointerdown", onPointerDown);
    document.addEventListener("keydown", onKeyDown);
    return () => {
      document.removeEventListener("pointerdown", onPointerDown);
      document.removeEventListener("keydown", onKeyDown);
    };
  }, [addOpen]);

  // 文档切换：清空草稿/菜单，防止上一篇草稿写进新文档
  useEffect(() => {
    setDrafts({});
    setAddOpen(false);
    setTypePick("");
    docRef.current = doc;
  }, [doc]);

  const getDraft = (row: FieldRow): Draft =>
    drafts[row.key] ?? { text: valueToText(row.value), dirty: false, error: "" };

  const setDraft = (key: string, patch: Partial<Draft>) => {
    setDrafts((prev) => ({
      ...prev,
      [key]: { ...(prev[key] ?? { text: "", dirty: false, error: "" }), ...patch },
    }));
  };

  const commit = async (row: FieldRow, text: string) => {
    if (readonly || busy) return;
    const error = validateText(row.type, text);
    if (error) {
      setDraft(row.key, { text, dirty: true, error });
      return;
    }
    const value = textToValue(row.type, text);
    if (value === undefined) {
      setDraft(row.key, { text, dirty: true, error: "非法值" });
      return;
    }
    if (!isDirtyValue(row.value, value)) {
      setDraft(row.key, { text, dirty: false, error: "" });
      return;
    }
    const ok = await onCommit(row.key, value);
    if (ok) {
      setDrafts((prev) => {
        const next = { ...prev };
        delete next[row.key];
        return next;
      });
    } else {
      // 失败保留编辑值并显示错误（s3 §4.3）
      setDraft(row.key, { text, dirty: true, error: "" });
    }
  };

  const commitDelete = async (row: FieldRow) => {
    if (readonly || busy || !row.assigned || row.readonly || row.key === "type") return;
    const ok = await onCommit(row.key, null);
    if (ok) {
      setDrafts((prev) => {
        const next = { ...prev };
        delete next[row.key];
        return next;
      });
    }
  };

  const unassigned = rows.filter((r) => !r.assigned && !r.readonly);

  // ---------- 状态渲染 ----------

  if (!doc) {
    return <p className={styles.empty}>{UI_COPY.needDoc}。</p>;
  }
  if (state === "loading") {
    return <p className={styles.empty}>正在读取属性…</p>;
  }
  if (state === "error") {
    return (
      <p className={styles.error} role="alert">
        {loadError ?? "无法读取属性"}
      </p>
    );
  }

  // 坏 frontmatter：只读 + 可展示错误
  if (parseError !== null) {
    return (
      <div className={styles.body}>
        <p className={styles.error} role="alert">
          无法读取属性
        </p>
        <p className={styles.hint}>{parseError}</p>
        <p className={styles.hint}>原文件按只读处理，请修正 frontmatter 后重试。</p>
      </div>
    );
  }

  // 无类型：类型引导（从零整理笔记的唯一入口）
  if (snapshot && snapshot.type === null) {
    return (
      <div className={styles.body}>
        <p className={styles.empty}>
          这篇笔记还没有信息字段。先在下方选择类型，再添加字段。
        </p>
        {view.malformed ? (
          <p className={styles.hint}>iris.yaml 无法解析：请修正注册表后设置类型。</p>
        ) : view.empty ? (
          <p className={styles.hint}>类型注册表为空：请在 vault 根编辑 iris.yaml 后设置类型。</p>
        ) : (
          <div className={styles.typeRow}>
            <label className={styles.label} htmlFor="property-type-pick">
              类型
            </label>
            <select
              id="property-type-pick"
              className={styles.control}
              value={typePick}
              disabled={busy}
              onChange={(e) => setTypePick(e.target.value)}
              data-property-input="type"
              data-marker="property_type_pick"
            >
              <option value="">选择类型…</option>
              {view.names.map((name) => (
                <option key={name} value={name}>
                  {view.labels[name] ?? name}
                </option>
              ))}
            </select>
            <Button
              variant="primary"
              disabled={busy || typePick === ""}
              onClick={() => void onChooseType(typePick)}
              data-marker="property_type_confirm"
            >
              设置
            </Button>
          </div>
        )}
      </div>
    );
  }

  return (
    <div className={styles.body}>
      {guard.hint && (
        <p className={styles.hint} role="status">
          {guard.hint}
        </p>
      )}
      <div className={styles.count}>
        {(snapshot?.type ?? "") && (
          <span className={styles.typeBadge} title="笔记类型">
            {snapshot?.type}
          </span>
        )}
        <span>信息字段 · {rows.filter((r) => r.assigned).length}</span>
      </div>

      {rows.length === 0 && (
        // 此前文案写「点此添加」，但这里是纯 <p>，不可点击也不可聚焦——文案承诺了
        // 一个不存在的交互。改为指向真实入口（列表下方的「添加字段」按钮）。
        <p className={styles.empty}>
          这篇笔记还没有信息字段。用下方的「添加字段」添加。
        </p>
      )}

      <ul className={styles.list}>
        {rows.map((row) => {
          const draft = getDraft(row);
          return (
            <li className={styles.row} key={row.key}>
              <div className={styles.rowHead}>
                <span className={styles.label} title={row.keyName}>
                  {row.label}
                </span>
                <span className={styles.keyName}>{row.keyName}</span>
                {row.assigned && !readonly && !row.readonly && !busy && row.key !== "type" && (
                  <Button size="icon"
                    type="button"
                    className={styles.delete}
                    aria-label={`删除字段 ${row.label}`}
                    title="删除字段"
                    onClick={() => void commitDelete(row)}
                    data-marker={`property_delete_${row.key}`}
                  >
                    <CloseIcon />
                  </Button>
                )}
              </div>
              <FieldControl
                row={row}
                draft={draft}
                readonly={readonly || row.readonly}
                busy={busy}
                docPaths={docPaths}
                onChange={(text) => setDraft(row.key, { text, dirty: true, error: "" })}
                onCommit={(text) => void commit(row, text)}
                onRevert={() =>
                  setDraft(row.key, { text: valueToText(row.value), dirty: false, error: "" })
                }
                onCommitValue={(value) => void onCommit(row.key, value)}
              />
              {draft.error && (
                <p className={styles.error} role="alert">
                  {draft.error}
                </p>
              )}
              {row.invalid && !draft.error && (
                <p className={styles.warn} role="status">
                  值与声明类型不符，保留原内容
                </p>
              )}
            </li>
          );
        })}
      </ul>

      {/* 添加字段：列出未赋值的注册表字段（空态同此入口） */}
      {!readonly && (
        <div className={styles.addWrap} ref={addMenuRef}>
          <Button
            variant="secondary"
            aria-expanded={addOpen}
            disabled={busy}
            onClick={() => setAddOpen((v) => !v)}
            data-marker="property_add_menu"
          >
            添加字段
          </Button>
          {addOpen && (
            <ul className={styles.addMenu} role="menu">
              {unassigned.length === 0 && (
                <li className={styles.addEmpty}>没有可添加的字段</li>
              )}
              {unassigned.map((row) => (
                <li key={row.key} role="none">
                  <button
                    type="button"
                    role="menuitem"
                    className={styles.addItem}
                    onClick={() => {
                      setAddOpen(false);
                      document
                        .querySelector<HTMLInputElement>(
                          `[data-property-input="${CSS.escape(row.key)}"]`,
                        )
                        ?.focus();
                    }}
                    data-marker={`property_add_${row.key}`}
                  >
                    {row.label}
                    <span className={styles.keyName}>{row.keyName}</span>
                  </button>
                </li>
              ))}
            </ul>
          )}
        </div>
      )}
    </div>
  );
}

interface FieldControlProps {
  row: FieldRow;
  draft: Draft;
  readonly: boolean;
  busy: boolean;
  docPaths: string[];
  onChange: (text: string) => void;
  onCommit: (text: string) => void;
  onRevert: () => void;
  onCommitValue: (value: PropValue) => void;
}

function FieldControl({
  row,
  draft,
  readonly,
  busy,
  docPaths,
  onChange,
  onCommit,
  onRevert,
  onCommitValue,
}: FieldControlProps) {
  const disabled = readonly || busy;
  const options = useMemo(() => {
    const set = new Set(docPaths);
    return set;
  }, [docPaths]);

  if (row.type === "checkbox") {
    const checked = row.value === true;
    return (
      <label className={styles.checkRow}>
        <input
          type="checkbox"
          checked={checked}
          disabled={disabled}
          aria-label={row.label}
          data-property-input={row.key}
          onChange={(e) => void onCommitValue(e.target.checked)}
        />
        <span className={styles.checkText}>{checked ? "是" : "否"}</span>
      </label>
    );
  }

  if (row.type === "select") {
    // 当前值不在 options 时保留原内容（标红由 invalid 行承担）
    const opts = row.options ?? [];
    const all = draft.text !== "" && !opts.includes(draft.text) ? [draft.text, ...opts] : opts;
    return (
      <select
        className={styles.control}
        value={draft.text}
        disabled={disabled}
        aria-label={row.label}
        data-property-input={row.key}
        onChange={(e) => onChange(e.target.value)}
        onBlur={() => onCommit(draft.text)}
        onKeyDown={(e) => {
          if (e.key === "Enter") {
            e.preventDefault();
            onCommit(draft.text);
          }
          if (e.key === "Escape") onRevert();
        }}
      >
        <option value="">—</option>
        {all.map((opt) => (
          <option key={opt} value={opt}>
            {opt}
          </option>
        ))}
      </select>
    );
  }

  if (row.type === "multi_select" || row.type === "note_refs") {
    const items = Array.isArray(row.value) ? row.value : [];
    return (
      <div className={styles.multi}>
        <ul className={styles.chips}>
          {items.map((item) => (
            <li key={item} className={styles.chip}>
              {item}
              {row.type === "note_refs" && !options.has(item) && (
                <span className={styles.missing}>未找到</span>
              )}
              <Button size="icon"
                type="button"
                className={styles.chipRemove}
                aria-label={`移除 ${item}`}
                disabled={disabled}
                onClick={() =>
                  void onCommitValue(items.filter((x) => x !== item))
                }
              >
                <CloseIcon />
              </Button>
            </li>
          ))}
        </ul>
        <input
          className={styles.control}
          value={draft.text}
          disabled={disabled}
          placeholder={row.type === "note_refs" ? "输入路径，回车添加" : "输入后回车添加"}
          aria-label={row.label}
          data-property-input={row.key}
          list={row.type === "note_refs" ? "property-doc-paths" : undefined}
          onChange={(e) => onChange(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "Enter") {
              e.preventDefault();
              const t = draft.text.trim();
              if (t !== "" && !items.includes(t)) {
                void onCommitValue([...items, t]);
                onChange("");
              }
            }
            if (e.key === "Escape") onRevert();
          }}
        />
      </div>
    );
  }

  const isPath = row.type === "note_ref";
  const missing =
    isPath &&
    typeof row.value === "string" &&
    row.value !== "" &&
    !options.has(row.value);
  return (
    <div className={styles.pathWrap}>
      <input
        className={styles.control}
        value={draft.text}
        disabled={disabled}
        aria-label={row.label}
        placeholder={
          row.type === "date" ? "YYYY-MM-DD" : isPath ? "库内相对路径" : undefined
        }
        data-property-input={row.key}
        list={isPath ? "property-doc-paths" : undefined}
        inputMode={row.type === "number" ? "decimal" : undefined}
        onChange={(e) => onChange(e.target.value)}
        onBlur={() => onCommit(draft.text)}
        onKeyDown={(e) => {
          if (e.key === "Enter") {
            e.preventDefault();
            onCommit(draft.text);
          }
          if (e.key === "Escape") onRevert();
        }}
      />
      {missing && (
        <span className={styles.missing} role="status">
          未找到
        </span>
      )}
    </div>
  );
}

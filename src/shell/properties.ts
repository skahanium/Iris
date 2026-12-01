// 属性面板纯逻辑（M1b S3）：字段装配、值文本化、客户端校验、草稿比较。
// 界面无关，供 PropertiesPanel 与测试共享。

import type { PropertiesSnapshot } from "../ipc/bindings/PropertiesSnapshot";
import type { TypesSnapshot } from "../ipc/bindings/TypesSnapshot";

/** IPC 契约值形态（commands 冻结）。 */
export type PropValue = string | number | boolean | string[] | null;

/** 面板一行字段（展示视图，含未赋值的注册表空行）。 */
export interface FieldRow {
  key: string;
  /** 界面标签：iris.yaml 的 label，缺失回退键名 */
  label: string;
  /** 小字附注的键名 */
  keyName: string;
  type: string;
  /** select 的 options（注册表定义） */
  options: string[] | null;
  value: PropValue;
  /** 文件中已赋值（可删除） */
  assigned: boolean;
  /** 只读（未知属性 / unsupported / 未知类型笔记） */
  readonly: boolean;
  /** 值与声明类型不符等（面板标红，保留原内容） */
  invalid: boolean;
}

export interface TypesView {
  /** 类型名列表（类型引导用） */
  names: string[];
  /** label 映射（类型选择器显示） */
  labels: Record<string, string>;
  /** iris.yaml 缺失或为空：提示配置 */
  empty: boolean;
  /** malformed（INVALID_REGISTRY） */
  malformed: boolean;
}

export function typesView(types: TypesSnapshot | null, malformed: boolean): TypesView {
  const names = types ? Object.keys(types.types) : [];
  const labels: Record<string, string> = {};
  for (const name of names) {
    labels[name] = name;
  }
  return { names, labels, empty: names.length === 0, malformed };
}

/** 注册表字段定义（label 回退键名）。 */
function propDef(
  types: TypesSnapshot | null,
  noteType: string | null,
  key: string,
): { type: string; label: string; options: string[] | null } {
  const def = noteType ? types?.types[noteType]?.properties[key] : undefined;
  return {
    type: def?.type ?? "unknown",
    label: def?.label ?? key,
    options: def?.options ?? null,
  };
}

/**
 * 装配字段行：注册表声明字段（含未赋值空行）+ 文件中已赋值键。
 * 未知属性只读；值与声明类型不符标 invalid。
 */
export function buildRows(
  snapshot: PropertiesSnapshot | null,
  types: TypesSnapshot | null,
): FieldRow[] {
  if (!snapshot) return [];
  const noteType = snapshot.type;
  const assigned = new Map(snapshot.properties.map((p) => [p.key, p]));
  const rows: FieldRow[] = [];
  const seen = new Set<string>();

  // 注册表字段（按注册表顺序）：已赋值/空行占位
  const declared = noteType ? (types?.types[noteType]?.properties ?? {}) : {};
  const declaredOrder = noteType
    ? (types?.types[noteType]?.property_order ?? Object.keys(declared))
    : [];
  const orderedKeys = [
    ...declaredOrder.filter((key) => key in declared),
    ...Object.keys(declared).filter((key) => !declaredOrder.includes(key)),
  ];
  for (const key of orderedKeys) {
    if (key === "type") continue; // type 是身份选择器，单独一行
    seen.add(key);
    const def = propDef(types, noteType, key);
    const prop = assigned.get(key);
    rows.push(makeRow(key, def, prop ?? null, snapshot, false));
  }
  // type 是普通属性但语义特殊：用注册表类型名做下拉，允许更换类型。
  if (noteType !== null) {
    seen.add("type");
    const typeProp = assigned.get("type");
    const names = types ? Object.keys(types.types) : [];
    const current = typeof typeProp?.value === "string" ? typeProp.value : null;
    const options = current && !names.includes(current) ? [current, ...names] : names;
    rows.push({
      key: "type",
      label: "类型",
      keyName: "type",
      type: "select",
      options,
      value: typeProp?.value ?? null,
      assigned: typeProp !== undefined,
      readonly: false,
      invalid: false,
    });
  }
  // 文件中的其余键（未知属性只读）
  for (const prop of snapshot.properties) {
    if (seen.has(prop.key)) continue;
    seen.add(prop.key);
    const def = propDef(types, noteType, prop.key);
    rows.push(makeRow(prop.key, def, prop, snapshot, true));
  }
  return rows;
}

function makeRow(
  key: string,
  def: { type: string; label: string; options: string[] | null },
  prop: { key: string; type: string; value: PropValue } | null,
  snapshot: PropertiesSnapshot,
  unknown: boolean,
): FieldRow {
  const value = prop?.value ?? null;
  const type = prop?.type ?? def.type;
  const invalid = snapshot.warnings.some(
    (w) => w.includes(`\`${key}\``) && (w.includes("值与声明类型不符") || w.includes("options")),
  );
  const unsupported = snapshot.warnings.some(
    (w) => w.includes(`\`${key}\``) && w.includes("不支持结构"),
  );
  return {
    key,
    label: def.label,
    keyName: key,
    type,
    options: def.options,
    value,
    assigned: prop !== null,
    readonly: unknown || unsupported || type === "unknown",
    invalid,
  };
}

/** 只读提示：未知类型 / 坏注册表 / 坏 frontmatter 的面板级状态。 */
export function panelReadonly(
  snapshot: PropertiesSnapshot | null,
  types: TypesView,
): { readonly: boolean; hint: string | null } {
  if (!snapshot) return { readonly: false, hint: null };
  if (types.malformed) {
    return { readonly: true, hint: "iris.yaml 无法解析，属性只读。请修正后重新打开。" };
  }
  if (snapshot.type !== null && types.empty) {
    return { readonly: true, hint: "类型注册表为空：请在 vault 根编辑 iris.yaml 后重试。" };
  }
  // 未知类型：直接查注册表（type 键自身固定 text，不能按字段类型推断）
  if (snapshot.type !== null && !types.names.includes(snapshot.type)) {
    return { readonly: true, hint: "笔记类型不在注册表，属性只读。" };
  }
  return { readonly: false, hint: null };
}

/** 读取失败态：无 type、无属性、有警告 ⇒ 唯一来源是 frontmatter 解析错误。 */
export function readError(snapshot: PropertiesSnapshot | null): string | null {
  if (!snapshot) return null;
  if (snapshot.type === null && snapshot.properties.length === 0 && snapshot.warnings.length > 0) {
    return snapshot.warnings[0];
  }
  return null;
}

/** 值 → 输入框文本（null → 空串；数组 → 逗号串用于多行编辑）。 */
export function valueToText(value: PropValue): string {
  if (value === null || value === undefined) return "";
  if (Array.isArray(value)) return value.join(", ");
  return String(value);
}

/**
 * 文本 → 值（按类型）。`undefined` = 客户端校验失败；`null` = 删除键。
 *
 * 空值语义（spec §2.5）：text 空串与列表空数组保留为键；其余类型
 * （number/date/select/note_ref）没有有意义的空值，清空即删除。
 */
export function textToValue(type: string, text: string): PropValue | undefined {
  const t = text.trim();
  switch (type) {
    case "number": {
      if (t === "") return null; // 清空 = 删除
      const n = Number(t);
      return Number.isFinite(n) ? n : undefined;
    }
    case "date":
      if (t === "") return null;
      return /^\d{4}-\d{2}-\d{2}$/.test(t) ? t : undefined;
    case "checkbox":
      return t === "true";
    case "select":
      return t === "" ? null : t;
    case "note_ref":
      return t === "" ? null : t;
    case "multi_select":
    case "note_refs":
      return t === "" ? [] : t.split(",").map((s) => s.trim()).filter((s) => s !== "");
    default:
      // text / unknown：空串保留为键（与删除语义不同）
      return text;
  }
}

/** 客户端校验文案（就地提示；空串 = 通过）。 */
export function validateText(type: string, text: string): string {
  const t = text.trim();
  if (type === "number" && t !== "" && !Number.isFinite(Number(t))) {
    return "请输入数字";
  }
  if (type === "date" && t !== "" && !/^\d{4}-\d{2}-\d{2}$/.test(t)) {
    return "日期格式为 YYYY-MM-DD";
  }
  if (type === "text" && /[\n\r]/.test(text)) {
    return "文本为单行";
  }
  return "";
}

/** 草稿是否需要提交（与当前值比较）；`undefined`（无效）不提交。 */
export function isDirtyValue(current: PropValue, next: PropValue | undefined): boolean {
  if (next === undefined) return false;
  if (next === null) return current !== null; // 删除仅在已赋值时是变更
  if (Array.isArray(current) && Array.isArray(next)) {
    return current.length !== next.length || current.some((v, i) => v !== next[i]);
  }
  return current !== next;
}

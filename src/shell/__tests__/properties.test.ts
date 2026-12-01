import { describe, expect, it } from "vitest";
import type { PropertiesSnapshot } from "../../ipc/bindings/PropertiesSnapshot";
import type { TypesSnapshot } from "../../ipc/bindings/TypesSnapshot";
import {
  buildRows,
  isDirtyValue,
  panelReadonly,
  readError,
  textToValue,
  typesView,
  validateText,
  valueToText,
} from "../properties";

function types(overrides: Partial<TypesSnapshot> = {}): TypesSnapshot {
  return {
    dialect: 1,
    types: {
      source: {
        properties: {
          title: { type: "text", label: "标题" },
          year: { type: "number" },
          status: { type: "select", options: ["待读", "在读"] },
          tags: { type: "multi_select" },
          advisor: { type: "note_ref" },
        },
        property_order: ["title", "year", "status", "tags", "advisor"],
      },
    },
    warnings: [],
    ...overrides,
  };
}

function snap(overrides: Partial<PropertiesSnapshot> = {}): PropertiesSnapshot {
  return {
    doc: "a.md",
    type: "source",
    properties: [],
    warnings: [],
    ...overrides,
  };
}

describe("buildRows", () => {
  it("注册表字段空行占位；label 缺失回退键名；已赋值键显示值", () => {
    const rows = buildRows(
      snap({
        properties: [
          { key: "title", type: "text", value: "样例" },
          { key: "my_note", type: "unknown", value: "x" },
        ],
      }),
      types(),
    );
    const byKey = Object.fromEntries(rows.map((r) => [r.key, r]));
    // 注册表字段全部出现（含未赋值空行）
    expect(Object.keys(byKey).sort()).toEqual([
      "advisor",
      "my_note",
      "status",
      "tags",
      "title",
      "type",
      "year",
    ]);
    expect(byKey.title.label).toBe("标题"); // iris.yaml label
    expect(byKey.year.label).toBe("year"); // 回退键名
    expect(byKey.year.assigned).toBe(false);
    expect(byKey.year.value).toBeNull();
    // type 是类型选择器，不按未知属性只读
    expect(byKey.type.type).toBe("select");
    expect(byKey.type.readonly).toBe(false);
    expect(byKey.type.options).toEqual(["source"]);
    // 未知属性只读
    expect(byKey.my_note.readonly).toBe(true);
    expect(byKey.title.readonly).toBe(false);
  });

  it("值与声明类型不符标 invalid", () => {
    const rows = buildRows(
      snap({
        properties: [{ key: "year", type: "number", value: "abc" }],
        warnings: ["键 `year`：值与声明类型不符"],
      }),
      types(),
    );
    expect(rows.find((r) => r.key === "year")?.invalid).toBe(true);
  });

  it("无类型笔记返回空行（类型引导在外层处理）", () => {
    const rows = buildRows(snap({ type: null, properties: [] }), types());
    expect(rows).toEqual([]);
  });
});

describe("面板级只读与读取失败", () => {
  it("malformed 注册表只读并提示", () => {
    const g = panelReadonly(snap({ properties: [{ key: "title", type: "text", value: "x" }] }), {
      ...typesView(types(), true),
    });
    expect(g.readonly).toBe(true);
    expect(g.hint).toContain("iris.yaml");
  });

  it("未知类型笔记只读（快照含 type 键时仍生效）", () => {
    const s = snap({
      type: "diary",
      properties: [
        { key: "type", type: "text", value: "diary" },
        { key: "title", type: "unknown", value: "x" },
      ],
      warnings: ["笔记类型 `diary` 不在注册表，属性只读"],
    });
    const g = panelReadonly(s, typesView(types(), false));
    expect(g.readonly).toBe(true);
  });

  it("读取失败态：无 type、无属性、有警告", () => {
    expect(readError(snap({ type: null, warnings: ["frontmatter 未闭合"] }))).toBe(
      "frontmatter 未闭合",
    );
    expect(readError(snap({ type: null, warnings: [] }))).toBeNull();
    expect(readError(snap({ warnings: ["别的"] }))).toBeNull();
  });
});

describe("值文本化与校验", () => {
  it("valueToText / textToValue 往返", () => {
    expect(valueToText(null)).toBe("");
    expect(valueToText(["a", "b"])).toBe("a, b");
    expect(textToValue("number", " 4.5 ")).toBe(4.5);
    expect(textToValue("number", "abc")).toBeUndefined();
    expect(textToValue("date", "2017-05-01")).toBe("2017-05-01");
    expect(textToValue("date", "2017/5/1")).toBeUndefined();
    expect(textToValue("multi_select", "a, b ,")).toEqual(["a", "b"]);
    expect(textToValue("text", " x ")).toBe(" x ");
  });

  it("空值语义：text/列表保留；其余类型清空即删除", () => {
    expect(textToValue("text", "")).toBe("");
    expect(textToValue("multi_select", "")).toEqual([]);
    expect(textToValue("number", "")).toBeNull();
    expect(textToValue("date", "")).toBeNull();
    expect(textToValue("select", "")).toBeNull();
    expect(textToValue("note_ref", "")).toBeNull();
  });

  it("validateText 就地提示", () => {
    expect(validateText("number", "abc")).toBe("请输入数字");
    expect(validateText("date", "2017/5/1")).toBe("日期格式为 YYYY-MM-DD");
    expect(validateText("text", "a\nb")).toBe("文本为单行");
    expect(validateText("text", "ok")).toBe("");
  });

  it("isDirtyValue 区分空值与删除", () => {
    expect(isDirtyValue(null, "")).toBe(true); // text 空输入提交 ""（写入空值）
    expect(isDirtyValue("", "")).toBe(false);
    expect(isDirtyValue(null, null)).toBe(false); // 未赋值 + 删除 = no-op
    expect(isDirtyValue("x", null)).toBe(true); // 已赋值 + 删除 = 变更
    expect(isDirtyValue(["a"], ["a"])).toBe(false);
    expect(isDirtyValue(["a"], ["a", "b"])).toBe(true);
    expect(isDirtyValue(1, undefined)).toBe(false); // 无效不提交
  });
});

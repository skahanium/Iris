import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { PropertiesSnapshot } from "../../ipc/bindings/PropertiesSnapshot";
import type { TypesSnapshot } from "../../ipc/bindings/TypesSnapshot";
import { PropertiesPanel } from "../PropertiesPanel";

function types(): TypesSnapshot {
  return {
    dialect: 1,
    types: {
      source: {
        properties: {
          title: { type: "text", label: "标题" },
          year: { type: "number" },
          read: { type: "checkbox" },
          status: { type: "select", options: ["待读", "在读"] },
          tags: { type: "multi_select" },
        },
        property_order: ["title", "year", "read", "status", "tags"],
      },
    },
    warnings: [],
  };
}

function snap(overrides: Partial<PropertiesSnapshot> = {}): PropertiesSnapshot {
  return {
    doc: "a.md",
    type: "source",
    properties: [
      { key: "title", type: "text", value: "样例" },
      { key: "year", type: "number", value: 2017 },
    ],
    warnings: [],
    ...overrides,
  };
}

function renderPanel(
  overrides: Partial<Parameters<typeof PropertiesPanel>[0]> = {},
) {
  const onCommit = vi.fn(async () => true);
  const onChooseType = vi.fn(async () => true);
  const utils = render(
    <PropertiesPanel
      doc="a.md"
      snapshot={snap()}
      types={types()}
      typesMalformed={false}
      state="ready"
      busy={false}
      docPaths={["a.md", "mentor.md"]}
      onCommit={onCommit}
      onChooseType={onChooseType}
      {...overrides}
    />,
  );
  return { ...utils, onCommit, onChooseType };
}

afterEach(cleanup);

describe("PropertiesPanel", () => {
  it("字段行：label + 键名小字 + 值；注册表未赋值空行占位", () => {
    renderPanel();
    expect(screen.getByText("标题")).toBeTruthy();
    expect(screen.getByText("title")).toBeTruthy();
    // year 已赋值 2017
    const year = screen.getByLabelText("year") as HTMLInputElement;
    expect(year.value).toBe("2017");
    // 注册表 status 未赋值 → 空行占位
    expect(screen.getByLabelText("status")).toBeTruthy();
  });

  it("type 行是类型选择器；只读行不提供删除入口", () => {
    const { onCommit } = renderPanel({
      snapshot: snap({
        properties: [
          { key: "type", type: "text", value: "source" },
          { key: "title", type: "text", value: "样例" },
          { key: "my_note", type: "unknown", value: "x" },
        ],
      }),
    });
    const typeSelect = screen.getByLabelText("类型") as HTMLSelectElement;
    expect(typeSelect.value).toBe("source");
    expect(screen.getByLabelText("删除字段 标题")).toBeTruthy();
    expect(screen.queryByLabelText("删除字段 类型")).toBeNull();
    expect(screen.queryByLabelText("删除字段 my_note")).toBeNull();

    fireEvent.change(typeSelect, { target: { value: "source" } });
    fireEvent.blur(typeSelect);
    // 同值不提交
    expect(onCommit).not.toHaveBeenCalled();
  });

  it("无类型笔记显示类型引导；设置后写 type", async () => {
    const { onChooseType } = renderPanel({
      snapshot: snap({ type: null, properties: [] }),
    });
    expect(screen.getByText(/还没有信息字段/)).toBeTruthy();
    const select = screen.getByLabelText("类型") as HTMLSelectElement;
    fireEvent.change(select, { target: { value: "source" } });
    fireEvent.click(screen.getByText("设置"));
    expect(onChooseType).toHaveBeenCalledWith("source");
  });

  it("Enter 提交文本字段；Esc 还原", () => {
    const { onCommit } = renderPanel();
    const title = screen.getByLabelText("标题") as HTMLInputElement;
    fireEvent.change(title, { target: { value: "新标题" } });
    fireEvent.keyDown(title, { key: "Enter" });
    expect(onCommit).toHaveBeenCalledWith("title", "新标题");
    // Esc 还原草稿
    fireEvent.change(title, { target: { value: "x" } });
    fireEvent.keyDown(title, { key: "Escape" });
    expect((screen.getByLabelText("标题") as HTMLInputElement).value).toBe("样例");
  });

  it("number 非法值就地提示且不提交", () => {
    const { onCommit } = renderPanel();
    const year = screen.getByLabelText("year") as HTMLInputElement;
    fireEvent.change(year, { target: { value: "abc" } });
    fireEvent.keyDown(year, { key: "Enter" });
    expect(onCommit).not.toHaveBeenCalled();
    expect(screen.getByText("请输入数字")).toBeTruthy();
  });

  it("checkbox 立即提交；删除字段提交 null；清空输入提交空串（保留键）", () => {
    const { onCommit } = renderPanel({
      snapshot: snap({
        properties: [
          { key: "title", type: "text", value: "样例" },
          { key: "read", type: "checkbox", value: false },
        ],
      }),
    });
    // checkbox 开关立即提交
    fireEvent.click(screen.getByLabelText("read"));
    expect(onCommit).toHaveBeenCalledWith("read", true);
    // 已赋值字段有删除入口 → 提交 null
    fireEvent.click(screen.getByLabelText("删除字段 标题"));
    expect(onCommit).toHaveBeenCalledWith("title", null);
    // 清空输入提交 ""（保留键，与删除语义不同）
    const title = screen.getByLabelText("标题") as HTMLInputElement;
    fireEvent.change(title, { target: { value: "" } });
    fireEvent.blur(title);
    expect(onCommit).toHaveBeenCalledWith("title", "");
  });

  it("multi_select 回车添加、点击移除", () => {
    const { onCommit } = renderPanel({
      snapshot: snap({
        properties: [{ key: "tags", type: "multi_select", value: ["注意力"] }],
      }),
    });
    fireEvent.click(screen.getByLabelText("移除 注意力"));
    expect(onCommit).toHaveBeenCalledWith("tags", []);
    cleanup();
    const add = renderPanel({
      snapshot: snap({ properties: [{ key: "tags", type: "multi_select", value: [] }] }),
    });
    fireEvent.change(screen.getByPlaceholderText("输入后回车添加"), {
      target: { value: "架构" },
    });
    fireEvent.keyDown(screen.getByPlaceholderText("输入后回车添加"), { key: "Enter" });
    expect(add.onCommit).toHaveBeenCalledWith("tags", ["架构"]);
  });

  it("添加字段菜单列出未赋值字段；未知属性只读", () => {
    const { onCommit } = renderPanel({
      snapshot: snap({
        properties: [
          { key: "title", type: "text", value: "x" },
          { key: "my_note", type: "unknown", value: "y" },
        ],
      }),
    });
    fireEvent.click(screen.getByText("添加字段"));
    // 未赋值的注册表字段在菜单中
    expect(screen.getByRole("menuitem", { name: /year/ })).toBeTruthy();
    // 未知属性只读：控件禁用而非隐藏（s3 §4.4）
    const unknown = screen.getByLabelText("my_note") as HTMLInputElement;
    expect(unknown.disabled).toBe(true);
    expect(onCommit).not.toHaveBeenCalled();
  });

  it("坏 frontmatter：无法读取属性 + 只读提示", () => {
    renderPanel({
      snapshot: snap({
        type: null,
        properties: [],
        warnings: ["属性解析失败：…"],
      }),
    });
    expect(screen.getByText("无法读取属性")).toBeTruthy();
    expect(screen.getByText(/只读处理/)).toBeTruthy();
  });

  it("加载失败与加载中状态", () => {
    renderPanel({ state: "loading", snapshot: null });
    expect(screen.getByText("正在读取属性…")).toBeTruthy();
    cleanup();
    renderPanel({ state: "error", snapshot: null, loadError: "索引不可用" });
    expect(screen.getByText("索引不可用")).toBeTruthy();
  });

  it("note_ref 缺失目标标「未找到」", () => {
    renderPanel({
      snapshot: snap({
        properties: [{ key: "advisor", type: "note_ref", value: "ghost.md" }],
      }),
    });
    const input = screen.getByLabelText("advisor") as HTMLInputElement;
    expect(input.value).toBe("ghost.md");
    expect(screen.getByText("未找到")).toBeTruthy();
  });

  it("busy 时控件禁用", () => {
    renderPanel({ busy: true });
    expect((screen.getByLabelText("标题") as HTMLInputElement).disabled).toBe(true);
  });
});

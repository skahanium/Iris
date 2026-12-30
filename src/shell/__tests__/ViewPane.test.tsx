import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/react";
import { ViewPane } from "../ViewPane";
import type { ViewQueryResult } from "../../ipc/bindings/ViewQueryResult";
import type { ViewNoteModel } from "../../ipc/bindings/ViewNoteModel";
import type { PropValue } from "../properties";

const h = vi.hoisted(() => ({
  viewNoteModel: vi.fn(),
  viewQuery: vi.fn(),
  viewStateGet: vi.fn(),
  setViewState: vi.fn(),
  typesGet: vi.fn(),
}));

vi.mock("../../ipc/commands", () => ({
  viewNoteModel: h.viewNoteModel,
  viewQuery: h.viewQuery,
  viewStateGet: h.viewStateGet,
  setViewState: h.setViewState,
  typesGet: h.typesGet,
}));

/** 内核 `view_note_model` 对同一份视图笔记的输出（v0.12.15 / B6b：外壳不再解析原文）。 */
function note(overrides: Partial<ViewNoteModel> = {}): ViewNoteModel {
  return {
    name: "文献库",
    layout: "table",
    folder: "library/",
    row_type: null,
    iris: {
      query: 'where: type = "source" and rating >= 4\nsort: rating desc, title asc\ncolumns: [title, rating, status, tags]',
      start_line: 8,
      end_line: 12,
    },
    explanation: "评分 ≥4 的文献。",
    sort: [
      ["rating", true],
      ["title", false],
    ],
    errors: [],
    warnings: [],
    ...overrides,
  };
}

function result(overrides: Partial<ViewQueryResult> = {}): ViewQueryResult {
  return {
    name: "文献库",
    layout: "table",
    group: null,
    folder: null,
    row_type: null,
    columns: ["title", "rating", "status", "tags"],
    rows: [
      {
        path: "lit-000.md",
        fields: {
          title: "注意力机制",
          rating: 5,
          status: "已读",
          tags: ["注意力", "架构"],
        },
      },
      {
        path: "lit-003.md",
        fields: {
          title: "强化学习基础",
          rating: 4,
          status: "在读",
          tags: [],
        },
      },
      {
        path: "lit-005.md",
        fields: { title: "知识图谱", rating: 4.5, status: null },
      },
    ],
    errors: [],
    warnings: [],
    truncated: false,
    excluded_parse_errors: 0,
    ...overrides,
  };
}

const TYPES = {
  dialect: 1,
  types: {
    source: {
      properties: {
        title: { type: "text", label: "标题" },
        rating: { type: "number", label: "评分" },
        status: {
          type: "select",
          label: "状态",
          options: ["待读", "在读", "已读"],
        },
      },
      property_order: ["title", "rating", "status"],
    },
  },
  warnings: [],
};

function renderPane(overrides: Partial<Parameters<typeof ViewPane>[0]> = {}) {
  const props = {
    docPath: "文献库.md",
    refreshKey: 0,
    onOpenDoc: vi.fn(),
    onMarker: vi.fn(),
    ...overrides,
  };
  render(<ViewPane {...props} />);
  return props;
}

beforeEach(() => {
  h.viewNoteModel.mockReset();
  h.viewQuery.mockReset();
  h.viewStateGet.mockReset();
  h.setViewState.mockReset();
  h.typesGet.mockReset();
  h.viewQuery.mockResolvedValue(result());
  h.viewNoteModel.mockResolvedValue(note());
  h.viewStateGet.mockResolvedValue({ version: 1, views: {} });
  h.setViewState.mockResolvedValue({ version: 1, views: {} });
  h.typesGet.mockResolvedValue(TYPES);
});

afterEach(cleanup);

describe("ViewPane", () => {
  it("渲染列/行、注册表 label、数组与空值，并展示说明文字", async () => {
    renderPane();
    await screen.findByRole("table");
    screen.getByText("标题");
    screen.getByText("评分");
    screen.getByText("注意力机制");
    screen.getByText("注意力、架构");
    expect(screen.getAllByText("—").length).toBeGreaterThan(0);
    screen.getByText("评分 ≥4 的文献。");
    expect(screen.getByTestId("view-meta").textContent).toContain("3 行");
    // 图标已换成 PlusIcon（aria-hidden），可见文本只剩「新建行」。
    screen.getByRole("button", { name: /新建行/ });
    expect(
      (screen.getByRole("button", { name: /新建行/ }) as HTMLButtonElement).disabled,
    ).toBe(
      true,
    );
  });

  it("行点击/Enter 跳转笔记", async () => {
    const props = renderPane();
    await screen.findByRole("table");
    const row = screen.getByText("注意力机制").closest("tr")!;
    fireEvent.click(row);
    expect(props.onOpenDoc).toHaveBeenCalledWith("lit-000.md");
    const row2 = screen.getByText("强化学习基础").closest("tr")!;
    fireEvent.keyDown(row2, { key: "Enter" });
    expect(props.onOpenDoc).toHaveBeenLastCalledWith("lit-003.md");
    expect(props.onMarker).toHaveBeenCalledWith("view_row_open", {
      path: "lit-003.md",
    });
  });

  it("表头排序 asc → desc → 清除，并写本地状态", async () => {
    const props = renderPane();
    await screen.findByRole("table");
    const button = screen.getByRole("button", { name: "按「评分」排序" });
    screen.getByText("评分");
    // 文件 sort=rating desc，初始指示在评分列。
    expect(
      screen.getByText("评分").closest("th")?.getAttribute("aria-sort"),
    ).toBe("descending");

    fireEvent.click(button);
    await waitFor(() =>
      expect(h.setViewState).toHaveBeenCalledWith("文献库.md", {
        sort: { field: "rating", dir: "asc" },
        clearSort: false,
      }),
    );
    expect(props.onMarker).toHaveBeenCalledWith("view_sorted", {
      path: "文献库.md",
      field: "rating",
      dir: "asc",
    });
    expect(
      screen.getByText("评分").closest("th")?.getAttribute("aria-sort"),
    ).toBe("ascending");

    fireEvent.click(button);
    await waitFor(() =>
      expect(h.setViewState).toHaveBeenLastCalledWith("文献库.md", {
        sort: { field: "rating", dir: "desc" },
        clearSort: false,
      }),
    );
    fireEvent.click(button);
    await waitFor(() =>
      expect(h.setViewState).toHaveBeenLastCalledWith("文献库.md", {
        sort: null,
        clearSort: true,
      }),
    );
  });

  it("键盘调整列宽并写 .iris 状态", async () => {
    const props = renderPane();
    await screen.findByRole("table");
    const resizer = screen.getByRole("separator", {
      name: "调整「标题」列宽",
    });
    expect(resizer.getAttribute("aria-valuenow")).toBe("220");
    fireEvent.keyDown(resizer, { key: "ArrowRight" });
    expect(resizer.getAttribute("aria-valuenow")).toBe("228");
    await waitFor(
      () =>
        expect(h.setViewState).toHaveBeenCalledWith("文献库.md", {
          columns: { title: 228 },
        }),
      { timeout: 1200 },
    );
    await waitFor(() =>
      expect(props.onMarker).toHaveBeenCalledWith("view_state_saved", {
        path: "文献库.md",
        columns: { title: 228 },
        sort: null,
        clearSort: false,
        collapse: null,
      }),
    );
  });

  it("拖拽列宽并可用 Esc 取消（不写本地状态）", async () => {
    const proto = HTMLElement.prototype as unknown as {
      setPointerCapture?: (id: number) => void;
      releasePointerCapture?: (id: number) => void;
    };
    const prevSet = proto.setPointerCapture;
    const prevRelease = proto.releasePointerCapture;
    proto.setPointerCapture = vi.fn();
    proto.releasePointerCapture = vi.fn();
    try {
      renderPane();
      await screen.findByRole("table");
      const resizer = screen.getByRole("separator", {
        name: "调整「标题」列宽",
      });
      fireEvent.pointerDown(resizer, { pointerId: 1, clientX: 100 });
      fireEvent.pointerMove(resizer, { pointerId: 1, clientX: 140 });
      expect(resizer.getAttribute("aria-valuenow")).toBe("260");
      fireEvent.keyDown(document, { key: "Escape" });
      expect(resizer.getAttribute("aria-valuenow")).toBe("220");
      expect(h.setViewState).not.toHaveBeenCalled();
    } finally {
      proto.setPointerCapture = prevSet;
      proto.releasePointerCapture = prevRelease;
    }
  });

  it("载入已保存的列宽与排序", async () => {
    h.viewStateGet.mockResolvedValue({
      version: 1,
      views: {
        "文献库.md": {
          columns: { title: 300 },
          sort: { field: "rating", dir: "desc" },
        },
      },
    });
    renderPane();
    await screen.findByRole("table");
    expect(
      screen.getByRole("separator", { name: "调整「标题」列宽" }).getAttribute(
        "aria-valuenow",
      ),
    ).toBe("300");
    expect(
      screen.getByText("评分").closest("th")?.getAttribute("aria-sort"),
    ).toBe("descending");
  });

  it("C8：列宽防抖合并——快速多次调宽只落盘一次", async () => {
    vi.useFakeTimers();
    try {
      renderPane();
      await vi.advanceTimersByTimeAsync(0);
      // 等待表格渲染（异步 query）
      await vi.advanceTimersByTimeAsync(50);
      // v0.11.4：此前是 `queryByRole` + `if (!sep) return;`——表格因任何原因不渲染时本用例
      // 以**通过**收场，「防抖只落盘一次」零覆盖。同提交（7a50a2b）刚把 SettingsPanel 的
      // `expect.any(Array)` 匹配空数组当作缺陷 C7 修掉，这里是同型空转。
      // 改 `getByRole`：找不到即抛（用例红），且类型收窄为非 null。
      const sep = screen.getByRole("separator", { name: "调整「标题」列宽" });
      // 模拟键盘调宽 3 次（每次触发 debounce）
      for (let i = 0; i < 3; i++) {
        fireEvent.keyDown(sep, { key: "ArrowRight" });
        await vi.advanceTimersByTimeAsync(10);
      }
      // 防抖 250ms 内不应落盘
      expect(h.setViewState).not.toHaveBeenCalled();
      // 超过防抖窗口后应恰好落盘一次
      await vi.advanceTimersByTimeAsync(300);
      expect(h.setViewState).toHaveBeenCalledTimes(1);
      expect(h.setViewState).toHaveBeenCalledWith("文献库.md", {
        columns: expect.objectContaining({ title: expect.any(Number) }),
      });
    } finally {
      vi.useRealTimers();
    }
  });

  it("空态与截断提示", async () => {
    h.viewQuery.mockResolvedValue(result({ rows: [], truncated: true }));
    renderPane();
    expect(await screen.findByText("没有符合条件的笔记")).toBeTruthy();
    expect(screen.getByTestId("view-meta").textContent).toContain("已截断");
    expect(screen.queryByRole("table")).toBeNull();
  });

  it("查询语法错误就地显示，不渲染表格", async () => {
    h.viewQuery.mockResolvedValue(
      result({ rows: [], errors: ["第 1 行 where：缺少右操作数"] }),
    );
    renderPane();
    const alert = await screen.findByRole("alert");
    expect(alert.textContent).toContain("第 1 行 where");
    expect(screen.queryByRole("table")).toBeNull();
  });

  it("警告不清行集：显示提示并保留表格", async () => {
    h.viewQuery.mockResolvedValue(
      result({ warnings: ["未知布局 `diagram`，按 table 处理"] }),
    );
    renderPane();
    await screen.findByRole("table");
    const status = screen.getByRole("status");
    expect(status.textContent).toContain("未知布局");
    expect(screen.queryByRole("alert")).toBeNull();
  });

  // v0.15.2 步骤 08：摘要 / 错误 / 警告 / 截断 / 空态的可读呈现。
  it("查询摘要渲染结构化短标签，原文保留在展开源码中", async () => {
    renderPane();
    await screen.findByRole("table");
    const details = screen.getByTestId("view-query-details");
    const summary = details.querySelector("summary")!;
    // 标签：布局 / 筛选 / 排序 / 列（字段名经注册表 label 投影）
    expect(
      summary.querySelector('[data-query-tag="layout"]')!.textContent,
    ).toBe("表格");
    const where = summary.querySelector('[data-query-tag="where"]')!;
    expect(where.textContent).toContain("筛选");
    expect(where.textContent).toContain("rating >= 4");
    const sort = summary.querySelector('[data-query-tag="sort"]')!;
    expect(sort.textContent).toContain("排序");
    expect(sort.textContent).toContain("评分 ↓");
    expect(sort.textContent).toContain("标题 ↑");
    const columns = summary.querySelector('[data-query-tag="columns"]')!;
    expect(columns.textContent).toContain("列");
    expect(columns.textContent).toContain("标题、评分、状态、tags");
    // 摘要本身不再是原始 DSL 单行
    expect(summary.textContent).not.toContain("where:");
    expect(summary.textContent).not.toContain("sort:");
    expect(summary.textContent).not.toContain("columns: [");
    // 展开区仍完整保留原文
    const source = details.querySelector("pre")!;
    expect(source.textContent).toContain('where: type = "source" and rating >= 4');
    expect(source.textContent).toContain(
      "columns: [title, rating, status, tags]",
    );
    expect(summary.textContent).toContain("展开原文");
    fireEvent.click(summary);
    await waitFor(() =>
      expect(details.hasAttribute("open")).toBe(true),
    );
    expect(details.querySelector("summary")!.textContent).toContain("收起原文");
  });

  it("查询错误按行号拆成徽标并给出「编辑源码」入口", async () => {
    h.viewQuery.mockResolvedValue(
      result({
        rows: [],
        errors: [
          "第 1 行 where：缺少右操作数",
          "看板视图缺少 group 子句",
          "frontmatter 无法解析",
        ],
      }),
    );
    const onEditSource = vi.fn();
    renderPane({ onEditSource });
    const alert = await screen.findByRole("alert");
    await waitFor(() => {
      const items = [...alert.querySelectorAll("[data-error-badge]")];
      expect(items.map((el) => el.getAttribute("data-error-badge"))).toEqual([
        "第 1 行",
        "第 8–12 行",
        "frontmatter",
      ]);
    });
    const items = [...alert.querySelectorAll("[data-error-badge]")];
    expect(items[0].textContent).toContain("where：缺少右操作数");
    // 原有文案不丢字（「第 N 行 …」仍可整句读到）
    expect(alert.textContent).toContain("第 1 行 where：缺少右操作数");
    expect(alert.textContent).toContain("看板视图缺少 group 子句");
    expect(alert.textContent).toContain("frontmatter 无法解析");
    const edit = within(alert).getByRole("button", { name: "编辑源码" });
    fireEvent.click(edit);
    expect(onEditSource).toHaveBeenCalledTimes(1);
  });

  it("警告提示条带「警告」标签与壳面容器，且不清行集", async () => {
    h.viewQuery.mockResolvedValue(
      result({ warnings: ["未知布局 `diagram`，按 table 处理"] }),
    );
    renderPane();
    await screen.findByRole("table");
    const notice = document.querySelector<HTMLElement>("[data-view-warnings]")!;
    expect(notice).toBeTruthy();
    expect(notice.getAttribute("role")).toBe("status");
    expect(within(notice).getByText("警告")).toBeTruthy();
    expect(notice.textContent).toContain("未知布局");
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("truncated=true（无 limit 子句）时说明 5000 行服务端上限，不引导去调不存在的 limit", async () => {
    h.viewQuery.mockResolvedValue(result({ truncated: true }));
    renderPane();
    await screen.findByRole("table");
    expect(screen.getByTestId("view-meta").textContent).toContain("已截断");
    const notice = document.querySelector<HTMLElement>("[data-view-truncated]")!;
    expect(notice).toBeTruthy();
    expect(within(notice).getByText("已截断")).toBeTruthy();
    expect(notice.textContent).toContain("5000 行");
    expect(notice.textContent).not.toContain("limit");
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("truncated=true（有 limit 子句）时建议调大 limit", async () => {
    h.viewNoteModel.mockResolvedValue(
      note({
        iris: {
          query: "limit: 20\ncolumns: [title]",
          start_line: 8,
          end_line: 10,
        },
      }),
    );
    h.viewQuery.mockResolvedValue(result({ truncated: true }));
    renderPane();
    await screen.findByRole("table");
    const notice = document.querySelector<HTMLElement>("[data-view-truncated]")!;
    expect(notice.textContent).toContain("limit");
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("0 行空态给出放宽条件的引导与「编辑源码」入口", async () => {
    h.viewQuery.mockResolvedValue(result({ rows: [] }));
    const onEditSource = vi.fn();
    renderPane({ onEditSource });
    const empty = await waitFor(() => {
      const el = document.querySelector<HTMLElement>("[data-view-empty]");
      if (!el) throw new Error("空态尚未渲染");
      return el;
    });
    expect(within(empty).getByText("没有符合条件的笔记")).toBeTruthy();
    expect(empty.textContent).toContain("放宽筛选条件");
    expect(screen.queryByRole("table")).toBeNull();
    fireEvent.click(within(empty).getByRole("button", { name: "编辑源码" }));
    expect(onEditSource).toHaveBeenCalledTimes(1);
  });

  it("警告 / 截断 / 解析失败提示条同区叠放，互不遮挡且表格照常", async () => {
    h.viewQuery.mockResolvedValue(
      result({
        warnings: ["未知布局 `diagram`，按 table 处理"],
        truncated: true,
        excluded_parse_errors: 2,
      }),
    );
    renderPane();
    await screen.findByRole("table");
    const warnings = document.querySelector("[data-view-warnings]");
    const truncated = document.querySelector("[data-view-truncated]");
    const excluded = document.querySelector("[data-view-excluded]");
    expect(warnings && truncated && excluded).toBeTruthy();
    const parent = warnings!.parentElement!;
    expect(parent).toBe(truncated!.parentElement);
    expect(parent).toBe(excluded!.parentElement);
    const children = [...parent.children];
    expect(children.indexOf(warnings!)).toBeLessThan(children.indexOf(truncated!));
    expect(children.indexOf(truncated!)).toBeLessThan(children.indexOf(excluded!));
  });

  it("查询摘要折叠态读写 .iris（默认折叠，展开后持久化）", async () => {
    h.viewStateGet.mockResolvedValue({
      version: 1,
      views: {
        "文献库.md": {
          columns: {},
          sort: null,
          collapse: { query: false },
        },
      },
    });
    renderPane();
    await screen.findByRole("table");
    const details = screen.getByTestId("view-query-details");
    expect(details.hasAttribute("open")).toBe(true);
    // 收起 → 写 collapse.query=true
    const summary = details.querySelector("summary");
    expect(summary).toBeTruthy();
    fireEvent.click(summary!);
    await waitFor(() =>
      expect(h.setViewState).toHaveBeenCalledWith("文献库.md", {
        collapse: { query: true },
      }),
    );
  });

  it("空 iris 块（无任何子句、无行）的摘要显示「（空查询）」而非只剩布局标签", async () => {
    h.viewNoteModel.mockResolvedValue(
      note({
        iris: { query: "", start_line: 8, end_line: 8 },
        sort: [],
      }),
    );
    h.viewQuery.mockResolvedValue(result({ rows: [], columns: [] }));
    renderPane();
    const summary = (await screen.findByTestId("view-query-details")).querySelector(
      "summary",
    )!;
    expect(summary.querySelector('[data-query-tag="empty"]')?.textContent).toBe(
      "（空查询）",
    );
  });

  it("错误文案「第 N 行：…」的冒号属于位置分隔，正文不再以冒号开头", async () => {
    h.viewQuery.mockResolvedValue(
      result({
        rows: [],
        errors: ["第 11 行：重复的 sort 子句"],
      }),
    );
    renderPane();
    const alert = await screen.findByRole("alert");
    const item = alert.querySelector("[data-error-badge]")!;
    expect(item.getAttribute("data-error-badge")).toBe("第 11 行");
    expect(item.textContent).toContain("重复的 sort 子句");
    expect(item.textContent).not.toContain("：重复");
  });

  it("B6b：多 iris 块 → 摘要区显示有误且不出源码，说明文字照常（内核语义）", async () => {
    h.viewNoteModel.mockResolvedValue(
      note({
        iris: null,
        errors: ["存在多个 iris 查询块"],
        sort: [],
      }),
    );
    renderPane();
    await screen.findByRole("table");
    expect(screen.queryByTestId("view-query-details")).toBeNull();
    screen.getByText("iris 查询块有误");
    screen.getByText("评分 ≥4 的文献。");
  });

  it("B6b：缺 iris 块 → 提示缺块，不渲染摘要", async () => {
    h.viewNoteModel.mockResolvedValue(
      note({ iris: null, errors: ["缺少 iris 查询块"], sort: [] }),
    );
    renderPane();
    await screen.findByRole("table");
    expect(screen.queryByTestId("view-query-details")).toBeNull();
    screen.getByText("iris 查询块有误");
  });

  it("B6b：fileSort 来自内核模型（表头初始排序指示）", async () => {
    renderPane();
    await screen.findByRole("table");
    const rating = screen.getByRole("columnheader", { name: /评分/ });
    expect(rating.getAttribute("aria-sort")).toBe("descending");
  });

  it("IPC 失败显示错误与重试", async () => {
    h.viewQuery
      .mockRejectedValueOnce({ code: "INDEX_UNAVAILABLE", message: "索引不可用" })
      .mockResolvedValueOnce(result());
    renderPane();
    const alert = await screen.findByRole("alert");
    expect(alert.textContent).toContain("索引不可用");
    fireEvent.click(within(alert).getByRole("button", { name: "重试" }));
    expect(await screen.findByRole("table")).toBeTruthy();
    expect(h.viewQuery).toHaveBeenCalledTimes(2);
  });

  it("看板有 group 时渲染 BoardPane；无 group 回退表格", async () => {
    // 无 group：回退表格（不渲染看板）
    h.viewQuery.mockResolvedValue(result({ layout: "board", group: null }));
    const first = renderPane();
    await screen.findByRole("table");
    expect(screen.queryByTestId("view-board")).toBeNull();
    cleanup();

    // 有 group：渲染看板列
    h.viewQuery.mockResolvedValue(
      result({
        layout: "board",
        group: "status",
        columns: ["title", "status"],
      }),
    );
    renderPane();
    await screen.findByTestId("view-board");
    screen.getByText("已读");
    expect(screen.queryByRole("table")).toBeNull();
    void first;
  });

  it("单元格点击进编辑并走 property.set；首列点击打开笔记", async () => {
    const onCommitProperty = vi.fn(async () => true);
    const props = renderPane({ onCommitProperty });
    await screen.findByRole("table");
    // 首列（title）点击 → 打开，不进编辑
    fireEvent.click(screen.getByText("注意力机制"));
    expect(screen.queryByRole("textbox")).toBeNull();
    expect(props.onOpenDoc).toHaveBeenCalledWith("lit-000.md");
    // rating 列点击 → 进编辑
    fireEvent.click(screen.getByText("5"));
    const input = await screen.findByRole("spinbutton");
    fireEvent.change(input, { target: { value: "3" } });
    fireEvent.blur(input);
    // 第 4 个参数是写前值，供上层提供单步撤销（spec §3.3）。
    await waitFor(() =>
      expect(onCommitProperty).toHaveBeenCalledWith("lit-000.md", "rating", 3, 5),
    );
  });

  it("单元格编辑 Esc 还原、写失败保留草稿", async () => {
    const onCommitProperty = vi.fn(async () => false);
    renderPane({ onCommitProperty });
    await screen.findByRole("table");
    fireEvent.click(screen.getByText("5"));
    const input = await screen.findByRole("spinbutton");
    fireEvent.change(input, { target: { value: "2" } });
    fireEvent.keyDown(input, { key: "Escape" });
    // Esc 取消：不再调用 commit
    await waitFor(() => expect(screen.queryByRole("spinbutton")).toBeNull());
    expect(onCommitProperty).not.toHaveBeenCalled();
  });

  // v0.15.2 步骤 06：表格呈现的可断言状态（样式在 CSS module，测试锁的是状态标记与文本）。
  it("空值单元格带 data-empty 标记（占位弱化），有值的不带", async () => {
    renderPane();
    await screen.findByRole("table");
    const statusCells = [
      ...document.querySelectorAll<HTMLElement>('td[data-field="status"]'),
    ];
    // lit-005 的 status 是 null → 占位「—」弱化；lit-000 的「已读」不带标记。
    const empty = statusCells.filter((cell) => cell.getAttribute("data-empty") === "true");
    const filled = statusCells.filter((cell) => cell.getAttribute("data-empty") !== "true");
    expect(empty.length).toBeGreaterThan(0);
    expect(empty.every((cell) => cell.textContent === "—")).toBe(true);
    expect(filled.length).toBeGreaterThan(0);
    expect(filled.some((cell) => cell.textContent === "已读")).toBe(true);
  });

  it("编辑中的行带 data-editing（面表达选中态），退出编辑后清除", async () => {
    const onCommitProperty = vi.fn(async () => true);
    renderPane({ onCommitProperty });
    await screen.findByRole("table");
    fireEvent.click(screen.getByText("5"));
    await screen.findByRole("spinbutton");
    const row = screen.getByText("注意力机制").closest("tr")!;
    expect(row.getAttribute("data-editing")).toBe("true");
    // 其它行不带
    const other = screen.getByText("强化学习基础").closest("tr")!;
    expect(other.getAttribute("data-editing")).toBeNull();
    // 退出编辑（Esc）→ 标记清除
    fireEvent.keyDown(screen.getByRole("spinbutton"), { key: "Escape" });
    await waitFor(() =>
      expect(screen.getByText("注意力机制").closest("tr")!.getAttribute("data-editing")).toBeNull(),
    );
  });

  it("新建行按钮调用 onAddRow（folder 与 row_type 齐备时）", async () => {
    h.viewQuery.mockResolvedValue(
      result({ folder: "library/", row_type: "source" }),
    );
    const onAddRow = vi.fn(async () => {});
    renderPane({ onAddRow });
    await screen.findByRole("table");
    fireEvent.click(screen.getByRole("button", { name: /新建行/ }));
    await waitFor(() => expect(onAddRow).toHaveBeenCalled());
  });

  it("缺 folder 或 row_type 时禁用「新建行」，并在按钮旁可见说明原因（ADR-0015）", async () => {
    h.viewQuery.mockResolvedValue(result({ folder: null, row_type: "source" }));
    const onAddRow = vi.fn(async () => {});
    renderPane({ onAddRow });
    await screen.findByRole("table");
    const btn = screen.getByRole("button", { name: /新建行/ });
    expect((btn as HTMLButtonElement).disabled).toBe(true);
    expect(btn.getAttribute("title")).toContain("folder");
    expect(screen.getByText("视图未声明 folder，无法新建行")).toBeTruthy();
    fireEvent.click(btn);
    expect(onAddRow).not.toHaveBeenCalled();

    h.viewQuery.mockResolvedValue(result({ folder: "library/", row_type: null }));
    renderPane({ onAddRow });
    await screen.findAllByRole("table");
    const btn2 = screen.getAllByRole("button", { name: /新建行/ }).at(-1)!;
    expect((btn2 as HTMLButtonElement).disabled).toBe(true);
    expect(btn2.getAttribute("title")).toContain("行类型");
    expect(screen.getAllByText("视图未声明行类型，无法新建行").length).toBeGreaterThan(0);
  });

  it("refreshKey 变化触发重查（外部修改 / 重索引的失效信号，v0.15.2 步骤 02）", async () => {
    const props = {
      docPath: "文献库.md",
      refreshKey: 0,
      onOpenDoc: vi.fn(),
      onMarker: vi.fn(),
    };
    const view = render(<ViewPane {...props} />);
    await screen.findByRole("table");
    const before = h.viewQuery.mock.calls.length;

    // 上层 bumpViewRefresh（doc.changed / index.ready 合并后）→ 视图必须重查并换上新股集。
    h.viewQuery.mockResolvedValue(result({ rows: [] }));
    view.rerender(<ViewPane {...props} refreshKey={1} />);
    await waitFor(() => expect(h.viewQuery.mock.calls.length).toBeGreaterThan(before));
    await waitFor(() => expect(screen.getByTestId("view-meta").textContent).toContain("0 行"));
  });

  it("看板拖拽换列调用 onMoveRow 写回 group 属性", async () => {
    h.viewQuery.mockResolvedValue(
      result({
        layout: "board",
        group: "status",
        columns: ["title", "status"],
        rows: [
          { path: "lit-000.md", fields: { title: "注意力机制", status: "已读" } },
        ],
      }),
    );
    const onCommitProperty = vi.fn(async () => true);
    renderPane({ onCommitProperty });
    const board = await screen.findByTestId("view-board");
    within(board).getByText("已读");
    // 键盘 ←/→ 换列（拖拽的键盘等价）：已读（末列）← 移到 在读
    const card = within(board).getByRole("button", { name: /注意力机制/ });
    fireEvent.keyDown(card, { key: "ArrowLeft" });
    await waitFor(() =>
      expect(onCommitProperty).toHaveBeenCalledWith(
        "lit-000.md",
        "status",
        "在读",
        "已读",
      ),
    );
  });

  it("看板 multi_select 换列只移除当前成员，保留其它成员（不写 null 删整列）", async () => {
    h.viewQuery.mockResolvedValue(
      result({
        layout: "board",
        group: "tags",
        columns: ["title", "tags"],
        rows: [
          {
            path: "lit-000.md",
            fields: { title: "注意力机制", tags: ["注意力", "架构"] },
          },
        ],
      }),
    );
    const onCommitProperty = vi.fn(
      async (
        _doc: string,
        _key: string,
        _value: PropValue | null,
        _previous?: PropValue | null,
      ) => true,
    );
    renderPane({ onCommitProperty });
    const board = await screen.findByTestId("view-board");
    const card = within(board).getByRole("button", { name: /注意力机制/ });
    // 「注意力」列 → 键盘右移到下一列
    fireEvent.keyDown(card, { key: "ArrowRight" });
    await waitFor(() => expect(onCommitProperty).toHaveBeenCalled());
    const [, key, value] = onCommitProperty.mock.calls[0];
    expect(key).toBe("tags");
    // 保留「架构」，只把「注意力」换成目标列；不得是 null（那会删掉整个列表）
    expect(value).not.toBeNull();
    expect(Array.isArray(value)).toBe(true);
    expect(value).toContain("架构");
    expect(value).not.toContain("注意力");
  });

  // v0.15.2 步骤 07：看板呈现的状态标记与文案（样式在 CSS module，测试锁状态与文本）。
  it("看板卡片分标题与元信息两层；空值元信息不占位，分组与标题字段不重复进元信息", async () => {
    h.viewQuery.mockResolvedValue(
      result({
        layout: "board",
        group: "status",
        columns: ["title", "status", "rating"],
        rows: [
          {
            path: "lit-000.md",
            fields: { title: "注意力机制", status: "已读", rating: 5 },
          },
          {
            path: "lit-005.md",
            fields: { title: "知识图谱", status: "已读", rating: null },
          },
        ],
      }),
    );
    renderPane();
    const board = await screen.findByTestId("view-board");
    const filled = within(board).getByRole("button", { name: /注意力机制/ });
    expect(
      filled.querySelector('[data-board-card-title="true"]')!.textContent,
    ).toBe("注意力机制");
    const meta = filled.querySelector('[data-board-card-meta="true"]');
    expect(meta).not.toBeNull();
    expect(meta!.textContent).toBe("5");
    // 分组值在列头、标题在第一层——都不重复出现在元信息里
    expect(meta!.textContent).not.toContain("已读");
    expect(meta!.textContent).not.toContain("注意力机制");

    // rating 为 null：元信息整层缺席（不留「—」占位）
    const empty = within(board).getByRole("button", { name: /知识图谱/ });
    expect(empty.querySelector('[data-board-card-meta="true"]')).toBeNull();
    expect(empty.textContent).toBe("知识图谱");
  });

  it("空列给出落区提示；未分组列带 data-ungrouped 且空时提示移出分组", async () => {
    h.viewQuery.mockResolvedValue(
      result({
        layout: "board",
        group: "status",
        columns: ["title", "status"],
        rows: [{ path: "lit-005.md", fields: { title: "知识图谱", status: null } }],
      }),
    );
    renderPane();
    const board = await screen.findByTestId("view-board");
    // options 声明序建列：待读/在读/已读 为空列
    const emptyNormal = board.querySelector<HTMLElement>(
      '[data-board-column="待读"]',
    )!;
    expect(emptyNormal.getAttribute("data-ungrouped")).toBeNull();
    expect(
      emptyNormal.querySelector('[data-empty-hint="true"]')!.textContent,
    ).toBe("拖到此处");
    expect(emptyNormal.textContent).not.toContain("移出分组");

    // 有卡片的「未分组」列带标记
    const ungrouped = board.querySelector<HTMLElement>(
      '[data-board-column="未分组"]',
    )!;
    expect(ungrouped.getAttribute("data-ungrouped")).toBe("true");
    expect(within(ungrouped).getByText("知识图谱")).toBeTruthy();
    cleanup();

    // 分组字段没有 options 且所有行都有值 → 尾部「未分组」为空列，提示移出分组
    h.typesGet.mockResolvedValue({
      dialect: 1,
      types: {
        source: {
          properties: {
            title: { type: "text", label: "标题" },
            authors: { type: "text", label: "作者" },
          },
          property_order: ["title", "authors"],
        },
      },
      warnings: [],
    });
    h.viewQuery.mockResolvedValue(
      result({
        layout: "board",
        group: "authors",
        columns: ["title", "authors"],
        rows: [
          {
            path: "lit-000.md",
            fields: { title: "注意力机制", authors: "Ashish" },
          },
        ],
      }),
    );
    renderPane();
    const board2 = await screen.findByTestId("view-board");
    const emptyUngrouped = board2.querySelector<HTMLElement>(
      '[data-board-column="未分组"]',
    )!;
    expect(emptyUngrouped.getAttribute("data-ungrouped")).toBe("true");
    expect(
      emptyUngrouped.querySelector('[data-empty-hint="true"]')!.textContent,
    ).toBe("拖到此处移出分组");
  });

  it("看板拖拽过程给出可见反馈：拖动卡片标 data-dragging，悬停列标 data-over，结束后清除", async () => {
    h.viewQuery.mockResolvedValue(
      result({
        layout: "board",
        group: "status",
        columns: ["title", "status"],
        rows: [
          { path: "lit-000.md", fields: { title: "注意力机制", status: "已读" } },
        ],
      }),
    );
    renderPane();
    const board = await screen.findByTestId("view-board");
    const card = within(board).getByRole("button", { name: /注意力机制/ });
    const target = board.querySelector<HTMLElement>(
      '[data-board-column="待读"]',
    )!;
    expect(card.getAttribute("data-dragging")).toBeNull();
    expect(target.getAttribute("data-over")).toBeNull();

    fireEvent.dragStart(card);
    expect(card.getAttribute("data-dragging")).toBe("true");
    fireEvent.dragOver(target);
    expect(target.getAttribute("data-over")).toBe("true");

    fireEvent.dragEnd(card);
    expect(card.getAttribute("data-dragging")).toBeNull();
    expect(target.getAttribute("data-over")).toBeNull();
  });

  it("看板换列写回失败时保留卡片并给出可读提示（role=alert）", async () => {
    h.viewQuery.mockResolvedValue(
      result({
        layout: "board",
        group: "status",
        columns: ["title", "status"],
        rows: [
          { path: "lit-000.md", fields: { title: "注意力机制", status: "已读" } },
        ],
      }),
    );
    const onCommitProperty = vi.fn(async () => false);
    renderPane({ onCommitProperty });
    const board = await screen.findByTestId("view-board");
    const card = within(board).getByRole("button", { name: /注意力机制/ });
    fireEvent.keyDown(card, { key: "ArrowLeft" });
    const alert = await screen.findByRole("alert");
    expect(alert.textContent).toBe("换列写入失败，卡片未移动");
    // 写回失败不假装移动：卡片仍在原列
    const from = board.querySelector<HTMLElement>('[data-board-column="已读"]')!;
    expect(within(from).getByText("注意力机制")).toBeTruthy();
  });

  it("行级类型错误保留行并标警", async () => {
    h.viewQuery.mockResolvedValue(
      result({
        rows: [
          {
            path: "bad.md",
            fields: { title: "坏值", rating: "abc" },
            error: "字段类型不符",
          },
        ],
      }),
    );
    renderPane();
    await screen.findByRole("table");
    const row = screen.getByText("坏值").closest("tr")!;
    expect(row.getAttribute("data-error")).toBe("true");
    within(row).getByLabelText("字段类型不符");
  });

  // v0.15.2 步骤 03 / debt C51：解析失败未入集的笔记必须在视图内可见。
  it("excluded_parse_errors > 0 时顶部提示条给出计数与查看入口", async () => {
    h.viewQuery.mockResolvedValue(result({ excluded_parse_errors: 3 }));
    const onShowParseErrors = vi.fn();
    renderPane({ onShowParseErrors });
    await screen.findByRole("table");

    const notice = document.querySelector("[data-view-excluded]")!;
    expect(notice.textContent).toContain("3 篇笔记因解析失败未入集");
    fireEvent.click(within(notice as HTMLElement).getByRole("button", { name: "查看解析错误" }));
    expect(onShowParseErrors).toHaveBeenCalledTimes(1);
  });

  it("excluded_parse_errors 为 0 时不显示提示条", async () => {
    renderPane({ onShowParseErrors: vi.fn() });
    await screen.findByRole("table");
    expect(document.querySelector("[data-view-excluded]")).toBeNull();
  });

  it("未给 onShowParseErrors 时只显示计数，不摆死控件", async () => {
    h.viewQuery.mockResolvedValue(result({ excluded_parse_errors: 2 }));
    renderPane();
    await screen.findByRole("table");
    const notice = document.querySelector("[data-view-excluded]")!;
    expect(notice.textContent).toContain("2 篇笔记因解析失败未入集");
    expect(
      within(notice as HTMLElement).queryByRole("button", { name: "查看解析错误" }),
    ).toBeNull();
  });

  it("提示条计数随重查更新（修好一篇后 3 → 2）", async () => {
    h.viewQuery.mockResolvedValue(result({ excluded_parse_errors: 3 }));
    const props = {
      docPath: "文献库.md",
      refreshKey: 0,
      onOpenDoc: vi.fn(),
      onMarker: vi.fn(),
      onShowParseErrors: vi.fn(),
    };
    const view = render(<ViewPane {...props} />);
    await screen.findByRole("table");
    expect(document.querySelector("[data-view-excluded]")?.textContent).toContain("3 篇");

    h.viewQuery.mockResolvedValue(result({ excluded_parse_errors: 2 }));
    view.rerender(<ViewPane {...props} refreshKey={1} />);
    await waitFor(() =>
      expect(document.querySelector("[data-view-excluded]")?.textContent).toContain("2 篇"),
    );
  });
});

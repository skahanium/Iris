import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { ComponentProps } from "react";
import { UnifiedSearch } from "../UnifiedSearch";
import type { DocMeta } from "../../ipc/bindings/DocMeta";
import type { FileEntry } from "../../ipc/bindings/FileEntry";

const { searchFullText } = vi.hoisted(() => ({ searchFullText: vi.fn() }));

vi.mock("../../ipc/commands", () => ({ searchFullText }));

const docs: DocMeta[] = [
  { rel_path: "dir/alpha.md", title: "alpha", size: 1, mtime_ms: 0 },
  { rel_path: "beta.md", title: "beta", size: 1, mtime_ms: 0 },
  { rel_path: "gamma.md", title: "gamma", size: 1, mtime_ms: 0 },
];

/** 文件清单：`tag:` 等筛选语法按 FileEntry.tags 过滤；附件同标签但不应出现在文档区。 */
const entries: FileEntry[] = [
  { rel_path: "dir/alpha.md", kind: "md", size: 1, mtime_ms: 0, tags: [] },
  { rel_path: "beta.md", kind: "md", size: 1, mtime_ms: 0, tags: ["重要"] },
  { rel_path: "gamma.md", kind: "md", size: 1, mtime_ms: 0, tags: ["重要", "草稿"] },
  { rel_path: "assets/fig.png", kind: "attachment", size: 3, mtime_ms: 0, tags: ["重要"] },
];

function hit(overrides: Record<string, unknown> = {}) {
  return {
    path: "docs/a.md",
    title: "注意力",
    address: "#1/¶2",
    snippet: "中文段落包含注意力机制。",
    ranges: [{ start: 6, end: 11 }],
    score: 1,
    short_query: false,
    ...overrides,
  };
}

beforeEach(() => {
  searchFullText.mockReset();
  searchFullText.mockResolvedValue([]);
});

afterEach(cleanup);

function setup(props: Partial<ComponentProps<typeof UnifiedSearch>> = {}) {
  const onPickDoc = vi.fn();
  const onPickHit = vi.fn();
  const onClose = vi.fn();
  render(
    <UnifiedSearch
      docs={docs}
      entries={entries}
      recent={[]}
      onPickDoc={onPickDoc}
      onPickHit={onPickHit}
      onClose={onClose}
      {...props}
    />,
  );
  const input = screen.getByRole("combobox", { name: "搜索笔记与内容" });
  return { input, onPickDoc, onPickHit, onClose };
}

const docList = () => document.getElementById("unified-doc-list") as HTMLUListElement;
const hitList = () => document.getElementById("unified-hit-list") as HTMLUListElement;
const optionTexts = () => within(docList()).getAllByRole("option").map((o) => o.textContent);
/** 内容区标题带右侧的状态文字（搜索中 / 计数 / 短查询提示 / 错误）。 */
const contentStatus = () => within(hitList().parentElement!).getByRole("status");
const activeId = (input: HTMLElement) => input.getAttribute("aria-activedescendant");
const sleep = (ms: number) => new Promise<void>((resolve) => setTimeout(resolve, ms));

describe("UnifiedSearch（v0.11.19 统一搜索浮层）", () => {
  it("输入框自动聚焦；空查询时文档区最近优先、其余随后，内容区提示输入关键词", () => {
    const { input } = setup({ recent: ["gamma.md"] });
    expect(document.activeElement).toBe(input);
    const options = within(docList()).getAllByRole("option");
    expect(options[0].textContent).toBe("gamma");
    expect(within(docList()).getByText("dir/alpha")).toBeTruthy();
    expect(within(docList()).getByText("beta")).toBeTruthy();
    // 单个 combobox 同时控制两个 listbox（文档 / 内容）
    expect(input.getAttribute("aria-controls")).toBe("unified-doc-list unified-hit-list");
    expect(contentStatus().textContent).toBe("输入关键词开始搜索");
    expect(searchFullText).not.toHaveBeenCalled();
  });

  it("文档名模糊过滤并高亮命中；Enter 打开文档；Esc 关闭；Tab 无行为", () => {
    const { input, onPickDoc, onClose } = setup();
    fireEvent.change(input, { target: { value: "beta" } });
    const options = within(docList()).getAllByRole("option");
    expect(options).toHaveLength(1);
    expect(within(options[0]).getByText("beta").tagName).toBe("MARK");
    expect(activeId(input)).toBe("unified-doc-0");
    fireEvent.keyDown(input, { key: "Enter" });
    expect(onPickDoc).toHaveBeenCalledWith("beta.md");

    fireEvent.keyDown(input, { key: "Escape" });
    expect(onClose).toHaveBeenCalled();
    fireEvent.keyDown(input, { key: "Tab" });
    expect(onClose).toHaveBeenCalledTimes(1);
  });

  it("内容区：防抖后展示结果，ranges 渲染为 mark，点击交给宿主", async () => {
    searchFullText.mockResolvedValue([hit()]);
    const { input, onPickHit } = setup();
    fireEvent.change(input, { target: { value: "注意力机制" } });
    await waitFor(() => expect(searchFullText).toHaveBeenCalledWith("注意力机制"));
    expect(await within(hitList()).findByText("注意力")).toBeTruthy();
    expect(hitList().querySelector("mark")?.textContent).toBe("注意力机制");
    const result = hitList().querySelector<HTMLElement>("[data-search-result]");
    expect(result).toBeTruthy();
    fireEvent.click(result!);
    expect(onPickHit).toHaveBeenCalledWith(expect.objectContaining({ path: "docs/a.md" }));
  });

  it("查询变化后保留上一轮内容结果但标记过期；过期期间 Enter / 点击都不打开旧命中", async () => {
    searchFullText.mockResolvedValue([hit()]);
    const { input, onPickHit } = setup();
    fireEvent.change(input, { target: { value: "注意力机制" } });
    expect(await within(hitList()).findByText("注意力")).toBeTruthy();

    let resolveSecond: (rows: unknown[]) => void = () => undefined;
    searchFullText.mockReturnValueOnce(
      new Promise<unknown[]>((resolve) => {
        resolveSecond = resolve;
      }),
    );
    fireEvent.change(input, { target: { value: "新的查询" } });
    // 上一轮结果**继续渲染**（此前每次按键都清空，连续打字时列表反复
    // 「清空 → 150ms 空白 → 弹出」闪烁），但列表标记 stale 且禁止打开旧命中。
    expect(within(hitList()).getByText("注意力")).toBeTruthy();
    expect(hitList().getAttribute("data-stale")).toBe("true");
    expect(contentStatus().textContent).toBe("搜索中…");

    fireEvent.keyDown(input, { key: "Enter" });
    expect(onPickHit).not.toHaveBeenCalled();
    fireEvent.click(hitList().querySelector<HTMLElement>("[data-search-result]")!);
    expect(onPickHit).not.toHaveBeenCalled();

    resolveSecond([]);
    expect(await within(hitList()).findByText("没有匹配的内容。")).toBeTruthy();
    expect(hitList().hasAttribute("data-stale")).toBe(false);
  });

  it("↑↓ 是跨两区的统一游标：从文档区末尾进入内容区，Enter 按所在区分别打开", async () => {
    searchFullText.mockResolvedValue([
      hit(),
      hit({ path: "docs/b.md", title: "第二", address: null }),
    ]);
    const { input, onPickDoc, onPickHit } = setup();
    fireEvent.change(input, { target: { value: "a" } });
    await waitFor(() => expect(hitList().querySelectorAll("[data-search-result]")).toHaveLength(2));
    // 文档区 3 条（dir/alpha / beta / gamma 都含 a）；内容结果异步到达**不抢游标**
    expect(within(docList()).getAllByRole("option")).toHaveLength(3);
    expect(activeId(input)).toBe("unified-doc-0");

    fireEvent.keyDown(input, { key: "ArrowDown" });
    expect(activeId(input)).toBe("unified-doc-1");
    fireEvent.keyDown(input, { key: "ArrowDown" });
    fireEvent.keyDown(input, { key: "ArrowDown" });
    expect(activeId(input)).toBe("unified-hit-0");
    fireEvent.keyDown(input, { key: "ArrowDown" });
    expect(activeId(input)).toBe("unified-hit-1");
    fireEvent.keyDown(input, { key: "ArrowDown" });
    expect(activeId(input)).toBe("unified-hit-1"); // 末尾夹紧
    fireEvent.keyDown(input, { key: "Enter" });
    expect(onPickHit).toHaveBeenCalledWith(expect.objectContaining({ path: "docs/b.md" }));
    expect(onPickDoc).not.toHaveBeenCalled();

    fireEvent.keyDown(input, { key: "ArrowUp" });
    fireEvent.keyDown(input, { key: "ArrowUp" });
    fireEvent.keyDown(input, { key: "ArrowUp" });
    expect(activeId(input)).toBe("unified-doc-1");
    const second = docList().children[1].textContent ?? "";
    fireEvent.keyDown(input, { key: "Enter" });
    expect(onPickDoc).toHaveBeenCalledWith(`${second}.md`);
  });

  it("⌘⇧F 锚定（anchor=content）：首批内容结果到达时游标落进内容区，Enter 直接打开命中", async () => {
    searchFullText.mockResolvedValue([hit()]);
    const { input, onPickHit } = setup({ anchor: "content" });
    fireEvent.change(input, { target: { value: "a" } });
    await waitFor(() => expect(hitList().querySelectorAll("[data-search-result]")).toHaveLength(1));
    // 同一查询下不锚定时游标在 unified-doc-0（见上一条）；锚定把它放进内容区。
    // 锚定在结果提交后的 effect 里生效，故等一拍再读。
    expect(within(docList()).getAllByRole("option")).toHaveLength(3);
    await waitFor(() => expect(activeId(input)).toBe("unified-hit-0"));
    fireEvent.keyDown(input, { key: "Enter" });
    expect(onPickHit).toHaveBeenCalledWith(expect.objectContaining({ path: "docs/a.md" }));
  });

  it("⌘⇧F 锚定：改写查询后游标仍回内容区首条——过期结果只作占位，新结果到达后 Enter 打开新命中", async () => {
    searchFullText.mockResolvedValue([hit()]);
    const { input, onPickDoc, onPickHit } = setup({ anchor: "content" });
    fireEvent.change(input, { target: { value: "a" } });
    await waitFor(() => expect(activeId(input)).toBe("unified-hit-0"));

    // 此前锚定只消费一次：改写查询后游标被重置回文档区（这里文档区仍有匹配 dir/alpha）
    searchFullText.mockResolvedValue([
      hit({ path: "docs/new.md", title: "新命中", address: "#3/¶1" }),
    ]);
    fireEvent.change(input, { target: { value: "al" } });
    expect(within(docList()).getAllByRole("option")).toHaveLength(1);
    expect(hitList().getAttribute("data-stale")).toBe("true");
    expect(activeId(input)).toBe("unified-hit-0"); // 先落在仍在渲染的上一轮结果上
    await waitFor(() => expect(within(hitList()).getByText("新命中")).toBeTruthy());
    expect(hitList().hasAttribute("data-stale")).toBe(false);
    expect(activeId(input)).toBe("unified-hit-0");
    fireEvent.keyDown(input, { key: "Enter" });
    expect(onPickHit).toHaveBeenCalledWith(expect.objectContaining({ path: "docs/new.md" }));
    expect(onPickDoc).not.toHaveBeenCalled();
  });

  it("⌘⇧F 锚定：用户已用方向键走进文档区后，新到的结果不抢游标", async () => {
    let resolveFirst: (rows: unknown[]) => void = () => undefined;
    searchFullText.mockReturnValueOnce(
      new Promise<unknown[]>((resolve) => {
        resolveFirst = resolve;
      }),
    );
    const { input, onPickDoc, onPickHit } = setup({ anchor: "content" });
    fireEvent.change(input, { target: { value: "a" } });
    await waitFor(() => expect(searchFullText).toHaveBeenCalledWith("a"));
    // 结果未到：家还在文档区首行
    expect(activeId(input)).toBe("unified-doc-0");
    fireEvent.keyDown(input, { key: "ArrowDown" });
    expect(activeId(input)).toBe("unified-doc-1");
    resolveFirst([hit()]);
    await waitFor(() => expect(hitList().querySelectorAll("[data-search-result]")).toHaveLength(1));
    expect(activeId(input)).toBe("unified-doc-1");
    fireEvent.keyDown(input, { key: "Enter" });
    expect(onPickDoc).toHaveBeenCalledTimes(1);
    expect(onPickHit).not.toHaveBeenCalled();
  });

  it("⌘⇧F 锚定：顶上按 ↑（游标没动）不算用户移动，结果到达后仍落位内容区", async () => {
    let resolveFirst: (rows: unknown[]) => void = () => undefined;
    searchFullText.mockReturnValueOnce(
      new Promise<unknown[]>((resolve) => {
        resolveFirst = resolve;
      }),
    );
    const { input } = setup({ anchor: "content" });
    fireEvent.change(input, { target: { value: "a" } });
    await waitFor(() => expect(searchFullText).toHaveBeenCalledWith("a"));
    fireEvent.keyDown(input, { key: "ArrowUp" });
    expect(activeId(input)).toBe("unified-doc-0");
    resolveFirst([hit()]);
    await waitFor(() => expect(hitList().querySelectorAll("[data-search-result]")).toHaveLength(1));
    await waitFor(() => expect(activeId(input)).toBe("unified-hit-0"));
  });

  it("⌘⇧F 锚定：改写后的查询没有内容命中时，游标退到文档区首行（不是被夹到末行）", async () => {
    searchFullText.mockResolvedValue([hit()]);
    const { input, onPickDoc, onPickHit } = setup({ anchor: "content" });
    fireEvent.change(input, { target: { value: "a" } });
    await waitFor(() => expect(activeId(input)).toBe("unified-hit-0"));
    // "aa" 在文档区有两行匹配（gamma / dir/alpha）：若只被夹紧会停在末行
    searchFullText.mockResolvedValue([]);
    fireEvent.change(input, { target: { value: "aa" } });
    expect(await within(hitList()).findByText("没有匹配的内容。")).toBeTruthy();
    expect(within(docList()).getAllByRole("option")).toHaveLength(2);
    // 行序由评分决定，这里只关心「首行而非末行」：读实际行序，不写死
    const [first, last] = [...docList().children].map((li) => li.textContent);
    expect(first).not.toBe(last);
    // 落位在结果提交后的 effect 里生效（夹紧 → 回家两次更新），等一拍再读
    await waitFor(() => expect(activeId(input)).toBe("unified-doc-0"));
    fireEvent.keyDown(input, { key: "Enter" });
    expect(onPickDoc).toHaveBeenCalledWith(`${first}.md`);
    expect(onPickHit).not.toHaveBeenCalled();
  });

  it("文档区多词查询：按空白拆词、各词 AND（原筛选框语义），各词都高亮", () => {
    const { input } = setup({
      docs: [
        { rel_path: "知识图谱.md", title: "知识图谱", size: 1, mtime_ms: 0 },
        { rel_path: "知识管理.md", title: "知识管理", size: 1, mtime_ms: 0 },
      ],
      entries: [],
    });
    // 此前整串模糊匹配把空格当成要逐字命中的字符，这里搜不到任何文档
    fireEvent.change(input, { target: { value: "知识 图谱" } });
    expect(optionTexts()).toEqual(["知识图谱"]);
    // 两词的命中下标相邻，合成一个高亮段
    expect([...docList().querySelectorAll("mark")].map((m) => m.textContent)).toEqual([
      "知识图谱",
    ]);
  });

  it("文档区 `-词` 排除与 `~词` 子序列走模糊匹配：命中高亮保留", () => {
    const { input } = setup();
    const marks = () => [...docList().querySelectorAll("mark")].map((m) => m.textContent);
    // `dir/alpha` 的 a 紧跟 `/`（词边界加分），排在 gamma 前
    fireEvent.change(input, { target: { value: "a -beta" } });
    expect(optionTexts()).toEqual(["dir/alpha", "gamma"]);
    expect(marks()).toEqual(["a", "a"]);
    fireEvent.change(input, { target: { value: "~gma" } });
    expect(optionTexts()).toEqual(["gamma"]);
    expect(marks()).toEqual(["g", "m", "a"]);
  });

  it("原筛选框语法并入文档区：tag: 精确成员、-词 排除、~词 子序列；纯语法查询不发起内容搜索", async () => {
    const { input } = setup();
    fireEvent.change(input, { target: { value: "tag:重要" } });
    // 附件 fig.png 同样带「重要」，但文档区只列笔记
    expect(optionTexts()).toEqual(["beta", "gamma"]);
    expect(contentStatus().textContent).toBe("无内容查询词");
    await sleep(220); // 越过 150ms 防抖窗口，确认确实没有发起内容搜索
    expect(searchFullText).not.toHaveBeenCalled();

    fireEvent.change(input, { target: { value: "all: a -beta" } });
    expect(optionTexts()).toEqual(["dir/alpha", "gamma"]);
    // 内容区只收自由词：`all:` 前缀与 `-beta` 取反词都不进 FTS 查询
    await waitFor(() => expect(searchFullText).toHaveBeenCalledWith("a"));

    fireEvent.change(input, { target: { value: "~gma" } });
    expect(optionTexts()).toEqual(["gamma"]);
  });

  it("两区都空：Enter 不选择任何东西；点击背景关闭", async () => {
    const { input, onPickDoc, onPickHit, onClose } = setup();
    fireEvent.change(input, { target: { value: "zzz" } });
    expect(within(docList()).getByText("没有匹配的文档。")).toBeTruthy();
    expect(await within(hitList()).findByText("没有匹配的内容。")).toBeTruthy();
    fireEvent.keyDown(input, { key: "Enter" });
    expect(onPickDoc).not.toHaveBeenCalled();
    expect(onPickHit).not.toHaveBeenCalled();
    fireEvent.mouseDown(screen.getByTestId("unified-search-backdrop"));
    expect(onClose).toHaveBeenCalled();
  });

  it("短查询显示回退提示与结果计数；测试标记 search_results；Enter 打开选中结果", async () => {
    searchFullText.mockResolvedValue([hit({ short_query: true, address: null })]);
    const onMarker = vi.fn();
    const { input, onPickHit } = setup({ onMarker });
    fireEvent.change(input, { target: { value: "中文" } });
    await waitFor(() => expect(searchFullText).toHaveBeenCalledWith("中文"));
    expect(contentStatus().textContent).toMatch(/^1 条/);
    expect(contentStatus().textContent).toMatch(/短查询由字符扫描提供/);
    expect(onMarker).toHaveBeenCalledWith(
      "search_results",
      expect.objectContaining({ short: true }),
    );
    fireEvent.keyDown(input, { key: "Enter" });
    expect(onPickHit).toHaveBeenCalledWith(expect.objectContaining({ address: null }));
  });

  it("内容搜索失败时在内容区标题带显示错误信息", async () => {
    searchFullText.mockRejectedValueOnce({ message: "索引不可用" });
    const { input } = setup();
    fireEvent.change(input, { target: { value: "再试" } });
    // 错误要越过 150ms 防抖才到达
    await waitFor(() => expect(contentStatus().textContent).toContain("索引不可用"));
    expect(within(hitList()).queryByText("没有匹配的内容。")).toBeNull();
  });

  it("onMeasured 上报「查询变化 → 文档区结果渲染」的耗时与条数", async () => {
    const onMeasured = vi.fn();
    const { input } = setup({ onMeasured });
    fireEvent.change(input, { target: { value: "beta" } });
    await waitFor(() => expect(onMeasured).toHaveBeenCalledWith(expect.any(Number), 1));
  });

  it("组合输入态不响应键盘", () => {
    const { input, onPickDoc, onClose } = setup();
    fireEvent.keyDown(input, { key: "Enter", isComposing: true });
    fireEvent.keyDown(input, { key: "Escape", isComposing: true });
    expect(onPickDoc).not.toHaveBeenCalled();
    expect(onClose).not.toHaveBeenCalled();
  });

  it("统一搜索：组合态与 compositionend 宽限内 Esc 不关闭", () => {
    const { input, onClose } = setup();
    fireEvent.compositionStart(input);
    fireEvent.keyDown(input, { key: "Escape" });
    fireEvent.compositionEnd(input);
    fireEvent.keyDown(input, { key: "Escape" });
    expect(onClose).not.toHaveBeenCalled();
  });
});

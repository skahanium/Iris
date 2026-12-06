// S6 导出浮层测试：格式/目标、进度、失败态可执行指引（失败注入矩阵）、
// 取消语义（关闭浮层即止，任务由命令层继续——此处只验证关闭回调）。

import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";

const listenMock = vi.fn();
const collectMock = vi.fn();
const exportMock = vi.fn();
const saveMock = vi.fn();

vi.mock("../../ipc/events", () => ({
  listenKernel: (name: string, handler: (payload: never) => void) => {
    listenMock(name, handler);
    return Promise.resolve(() => {});
  },
}));
vi.mock("../../ipc/exportAssets", () => ({
  collectExportAssets: (...args: unknown[]) => collectMock(...args),
}));
vi.mock("../../ipc/commands", () => ({
  exportDoc: (...args: unknown[]) => exportMock(...args),
}));
vi.mock("@tauri-apps/plugin-dialog", () => ({
  save: (...args: unknown[]) => saveMock(...args),
}));

import { ExportDialog } from "../ExportDialog";

function setup(overrides: Partial<Parameters<typeof ExportDialog>[0]> = {}) {
  const ensureSaved = vi.fn(async () => true);
  const onClose = vi.fn();
  const onDone = vi.fn();
  const onMarker = vi.fn();
  render(
    <ExportDialog
      open
      docPath="论文/综述.md"
      initialFormat="docx"
      ensureSaved={ensureSaved}
      onClose={onClose}
      onDone={onDone}
      onMarker={onMarker}
      {...overrides}
    />,
  );
  return { ensureSaved, onClose, onDone, onMarker };
}

beforeEach(() => {
  collectMock.mockResolvedValue({ ok: true, assets: [] });
});

afterEach(() => {
  cleanup();
  vi.clearAllMocks();
});

describe("导出浮层：常规态", () => {
  it("渲染格式单选与目标输入；目标为空时导出禁用", () => {
    setup();
    expect(screen.getByRole("radio", { name: "docx" })).toBeTruthy();
    expect(screen.getByRole("radio", { name: "PDF" })).toBeTruthy();
    expect(screen.getByPlaceholderText("选择导出目标（须在库外）")).toBeTruthy();
    expect(
      (screen.getByRole("button", { name: "导出" }) as HTMLButtonElement).disabled,
    ).toBe(true);
  });

  it("命令预置格式（initialFormat）", () => {
    setup({ initialFormat: "pdf" });
    expect(
      screen.getByRole("radio", { name: "PDF" }).getAttribute("aria-checked"),
    ).toBe("true");
  });

  it("选取…写回目标路径", async () => {
    saveMock.mockResolvedValue("/tmp/out/综述.docx");
    setup();
    fireEvent.click(screen.getByRole("button", { name: "选取…" }));
    await waitFor(() =>
      expect(
        (screen.getByPlaceholderText("选择导出目标（须在库外）") as HTMLInputElement).value,
      ).toBe("/tmp/out/综述.docx"),
    );
  });
});

describe("导出浮层：成功与进度", () => {
  it("导出成功 → onDone + 关闭；进度事件驱动阶段/百分比", async () => {
    let resolveExport!: (v: { path: string; format: string }) => void;
    exportMock.mockReturnValue(
      new Promise((r) => {
        resolveExport = r;
      }),
    );
    const { ensureSaved, onClose, onDone, onMarker } = setup();
    fireEvent.change(screen.getByPlaceholderText("选择导出目标（须在库外）"), {
      target: { value: "/tmp/out/综述.docx" },
    });
    fireEvent.click(screen.getByRole("button", { name: "导出" }));
    await waitFor(() => expect(exportMock).toHaveBeenCalled());
    // 进度态：命令进行中，事件驱动阶段文案与百分比
    const progressHandler = listenMock.mock.calls.find(
      (c) => c[0] === "export.progress",
    )?.[1] as (p: { phase: string; pct: number }) => void;
    progressHandler({ phase: "typst", pct: 62 });
    await waitFor(() => expect(screen.getByText("编译 PDF · Typst")).toBeTruthy());
    expect(screen.getByText("62%")).toBeTruthy();
    resolveExport({ path: "/tmp/out/综述.docx", format: "docx" });
    await waitFor(() => expect(onDone).toHaveBeenCalledWith("/tmp/out/综述.docx"));
    expect(ensureSaved).toHaveBeenCalled();
    expect(onClose).toHaveBeenCalled();
    expect(onMarker).toHaveBeenCalledWith("export_ui_start", expect.anything());
    expect(onMarker).toHaveBeenCalledWith(
      "export_ui_done",
      expect.objectContaining({ path: "/tmp/out/综述.docx" }),
    );
  });
});

describe("导出浮层：失败态可执行指引（失败注入矩阵）", () => {
  async function failCase(code: string, message: string) {
    exportMock.mockRejectedValue({ code, message });
    setup();
    fireEvent.change(screen.getByPlaceholderText("选择导出目标（须在库外）"), {
      target: { value: "/tmp/out/综述.pdf" },
    });
    fireEvent.click(screen.getByRole("button", { name: "导出" }));
    await waitFor(() => expect(screen.getByRole("button", { name: "重试" })).toBeTruthy());
  }

  it("EXPORT_DEPENDENCY：标题+修复指引来自错误消息", async () => {
    await failCase("EXPORT_DEPENDENCY", "需要 Pandoc 3.14，当前未找到。请重新安装 Iris。");
    expect(screen.getByText("导出依赖不可用")).toBeTruthy();
    expect(screen.getByText(/请重新安装 Iris/)).toBeTruthy();
  });

  it("EXPORT_FAILED：导出失败 + 明细", async () => {
    await failCase("EXPORT_FAILED", "Typst 编译失败：未定义的标签 x");
    expect(screen.getByText("导出失败")).toBeTruthy();
    expect(screen.getByText(/未定义的标签/)).toBeTruthy();
  });

  it("IO：无法写入目标 + 可执行指引", async () => {
    await failCase("IO", "Permission denied");
    expect(screen.getByText("无法写入目标")).toBeTruthy();
    expect(screen.getByText(/检查目标路径是否可写/)).toBeTruthy();
  });

  it("mermaid 渲染失败显式中断，不落空图", async () => {
    collectMock.mockResolvedValue({ ok: false, message: "mermaid 渲染失败（#1/¶3）：语法错误" });
    setup();
    fireEvent.change(screen.getByPlaceholderText("选择导出目标（须在库外）"), {
      target: { value: "/tmp/out/综述.pdf" },
    });
    fireEvent.click(screen.getByRole("button", { name: "导出" }));
    await waitFor(() => expect(screen.getByText("导出失败")).toBeTruthy());
    expect(screen.getByText(/mermaid 渲染失败（#1\/¶3）/)).toBeTruthy();
    expect(exportMock).not.toHaveBeenCalled();
  });

  it("保存失败中止导出并给出指引", async () => {
    const ensureSaved = vi.fn(async () => false);
    setup({ ensureSaved });
    fireEvent.change(screen.getByPlaceholderText("选择导出目标（须在库外）"), {
      target: { value: "/tmp/out/综述.pdf" },
    });
    fireEvent.click(screen.getByRole("button", { name: "导出" }));
    await waitFor(() => expect(screen.getByText("无法写入目标")).toBeTruthy());
    expect(screen.getByText(/保存未完成/)).toBeTruthy();
    expect(exportMock).not.toHaveBeenCalled();
  });

  it("失败态可重试（重试再次执行导出）", async () => {
    exportMock.mockRejectedValueOnce({ code: "IO", message: "disk full" });
    exportMock.mockResolvedValueOnce({ path: "/tmp/out/综述.pdf", format: "pdf" });
    const { onDone } = setup();
    fireEvent.change(screen.getByPlaceholderText("选择导出目标（须在库外）"), {
      target: { value: "/tmp/out/综述.pdf" },
    });
    fireEvent.click(screen.getByRole("button", { name: "导出" }));
    await waitFor(() => expect(screen.getByRole("button", { name: "重试" })).toBeTruthy());
    fireEvent.click(screen.getByRole("button", { name: "重试" }));
    await waitFor(() => expect(onDone).toHaveBeenCalled());
    expect(exportMock).toHaveBeenCalledTimes(2);
  });
});

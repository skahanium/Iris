// S6 导出浮层测试：格式/目标、进度、失败态可执行指引（失败注入矩阵）、
// 取消语义（关闭浮层即止，任务由命令层继续——此处只验证关闭回调）。

import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";

const listenMock = vi.fn();
const collectMock = vi.fn();
const exportMock = vi.fn();
const cancelMock = vi.fn();
const saveMock = vi.fn();

vi.mock("../../ipc/events", () => ({
  listenKernel: (
    name: string,
    handler: (payload: never) => void,
    options?: { runId?: string },
  ) => {
    listenMock(name, handler, options);
    return Promise.resolve(() => {});
  },
}));
vi.mock("../../ipc/exportAssets", () => ({
  collectExportAssets: (...args: unknown[]) => collectMock(...args),
}));
vi.mock("../../ipc/commands", () => ({
  exportDoc: (...args: unknown[]) => exportMock(...args),
  newRunId: () => "run-test",
  cancelCommand: (...args: unknown[]) => cancelMock(...args),
}));
vi.mock("@tauri-apps/plugin-dialog", () => ({
  save: (...args: unknown[]) => saveMock(...args),
}));

import { ExportDialog } from "../ExportDialog";

function setup(overrides: Partial<Parameters<typeof ExportDialog>[0]> = {}) {
  const ensureSaved = vi.fn(async () => true);
  const onClose = vi.fn();
  const onDone = vi.fn();
  const onFail = vi.fn();
  const onMarker = vi.fn();
  render(
    <ExportDialog
      open
      docPath="论文/综述.md"
      initialFormat="docx"
      ensureSaved={ensureSaved}
      renderMermaid={async () => ({ ok: true, svg: "<svg/>" })}
      onClose={onClose}
      onDone={onDone}
      onFail={onFail}
      onMarker={onMarker}
      {...overrides}
    />,
  );
  return { ensureSaved, onClose, onDone, onFail, onMarker };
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
    screen.getByRole("radio", { name: "docx" });
    screen.getByRole("radio", { name: "PDF" });
    screen.getByPlaceholderText("选择导出目标（须在库外）");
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
    // 进度态：命令进行中，事件驱动阶段文案与百分比。
    // M6-7D 起订阅只在本次运行期间建立（runId 就绪后），且按 runId 过滤。
    await waitFor(() =>
      expect(listenMock.mock.calls.some((c) => c[0] === "export.progress")).toBe(true),
    );
    const progressCall = listenMock.mock.calls.find((c) => c[0] === "export.progress");
    expect(progressCall?.[2]).toEqual({ runId: "run-test" });
    const progressHandler = progressCall?.[1] as (p: { phase: string; pct: number }) => void;
    progressHandler({ phase: "typst", pct: 62 });
    await waitFor(() => screen.getByText("编译 PDF · Typst"));
    screen.getByText("62%");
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
    await waitFor(() => screen.getByRole("button", { name: "重试" }));
  }

  it("EXPORT_DEPENDENCY：标题+修复指引来自错误消息", async () => {
    await failCase("EXPORT_DEPENDENCY", "需要 Pandoc 3.14，当前未找到。请重新安装 Iris。");
    screen.getByText("导出依赖不可用");
    screen.getByText(/请重新安装 Iris/);
  });

  it("EXPORT_FAILED：导出失败 + 明细", async () => {
    await failCase("EXPORT_FAILED", "Typst 编译失败：未定义的标签 x");
    screen.getByText("导出失败");
    screen.getByText(/未定义的标签/);
  });

  it("TIMED_OUT：导出超时给出可执行指引（M6-7D）", async () => {
    await failCase("TIMED_OUT", "操作超时");
    screen.getByText("导出超时");
    screen.getByText(/超过 300 秒预算/);
  });

  it("IO：无法写入目标 + 可执行指引", async () => {
    await failCase("IO", "Permission denied");
    screen.getByText("无法写入目标");
    screen.getByText(/检查目标路径是否可写/);
  });

  it("mermaid 渲染失败显式中断，不落空图", async () => {
    collectMock.mockResolvedValue({ ok: false, message: "mermaid 渲染失败（#1/¶3）：语法错误" });
    setup();
    fireEvent.change(screen.getByPlaceholderText("选择导出目标（须在库外）"), {
      target: { value: "/tmp/out/综述.pdf" },
    });
    fireEvent.click(screen.getByRole("button", { name: "导出" }));
    await waitFor(() => screen.getByText("导出失败"));
    screen.getByText(/mermaid 渲染失败（#1\/¶3）/);
    expect(exportMock).not.toHaveBeenCalled();
  });

  it("保存失败中止导出并给出指引（独立 code，不伪装成「无法写入目标」）", async () => {
    const ensureSaved = vi.fn(async () => false);
    setup({ ensureSaved });
    fireEvent.change(screen.getByPlaceholderText("选择导出目标（须在库外）"), {
      target: { value: "/tmp/out/综述.pdf" },
    });
    fireEvent.click(screen.getByRole("button", { name: "导出" }));
    // 此前抛 code:"IO" 被归到「无法写入目标」（指引指向改路径/磁盘，与真实修复动作
    // 无关）且被本测试锁死。
    await waitFor(() => screen.getByText("保存未完成"));
    expect(screen.queryByText("无法写入目标")).toBeNull();
    screen.getByText(/先解决保存失败/);
    expect(exportMock).not.toHaveBeenCalled();
  });

  it("失败态不把内核原始输出当指引：guidance 不含 backtrace，明细折叠", async () => {
    exportMock.mockRejectedValueOnce({
      code: "EXPORT_FAILED",
      message:
        "Pandoc 转换失败：[WARNING] ... HasCallStack backtrace: collectBacktraces, " +
        "called at libraries/ghc-internal/src/GHC/Internal/Exception.hs:169:13",
    });
    setup();
    fireEvent.change(screen.getByPlaceholderText("选择导出目标（须在库外）"), {
      target: { value: "/tmp/out/综述.pdf" },
    });
    fireEvent.click(screen.getByRole("button", { name: "导出" }));
    await waitFor(() => screen.getByText("导出失败"));
    const guidance = document.querySelector("[id='export-dialog-fail']");
    expect(guidance?.textContent ?? "").not.toContain("HasCallStack");
    expect(guidance?.textContent ?? "").not.toContain("ghc-internal");
    // 原始明细在 <details> 里，默认收起
    const details = document.querySelector("details");
    expect(details).toBeTruthy();
    expect(details?.hasAttribute("open")).toBe(false);
    expect(details?.textContent ?? "").toContain("HasCallStack");
  });

  it("导出失败时宿主收到 onFail（关闭浮层后组件已卸载，setFail 无效）", async () => {
    exportMock.mockRejectedValueOnce({ code: "IO", message: "disk full" });
    const { onFail } = setup();
    fireEvent.change(screen.getByPlaceholderText("选择导出目标（须在库外）"), {
      target: { value: "/tmp/out/综述.pdf" },
    });
    fireEvent.click(screen.getByRole("button", { name: "导出" }));
    await waitFor(() => expect(onFail).toHaveBeenCalled());
    expect(onFail.mock.calls[0][0]).toBe("无法写入目标");
    expect(onFail.mock.calls[0][1]).toContain("可写");
  });

  it("进度按 phase 去重上报全部阶段（此前只报首个）", async () => {
    // M6-7D：订阅只在本次运行期间存在，导出必须停在进行中才能拿到 handler。
    exportMock.mockReturnValue(new Promise(() => undefined));
    const { onMarker } = setup();
    fireEvent.change(screen.getByPlaceholderText("选择导出目标（须在库外）"), {
      target: { value: "/tmp/out/综述.docx" },
    });
    fireEvent.click(screen.getByRole("button", { name: "导出" }));
    await waitFor(() =>
      expect(listenMock.mock.calls.some((c) => c[0] === "export.progress")).toBe(true),
    );
    const handler = listenMock.mock.calls.find((c) => c[0] === "export.progress")?.[1] as (p: {
      phase: string;
      pct: number;
    }) => void;
    for (const [phase, pct] of [
      ["prepare", 10],
      ["filter", 20],
      ["pandoc", 60],
      ["write", 90],
      ["write", 100],
    ] as const) {
      handler({ phase, pct });
    }
    const phases = onMarker.mock.calls
      .filter((c) => c[0] === "export_ui_progress")
      .map((c) => (c[1] as { phase: string }).phase);
    // 4 个不同阶段各报一次；同 phase 重复（write 90→100）不重复报
    expect(phases).toEqual(["prepare", "filter", "pandoc", "write"]);
  });

  it("切换格式同步目标扩展名（否则先选 .docx 再切 PDF 必然 INVALID_PARAMS）", () => {
    setup();
    const input = screen.getByPlaceholderText("选择导出目标（须在库外）");
    fireEvent.change(input, { target: { value: "/tmp/out/综述.docx" } });
    fireEvent.click(screen.getByRole("radio", { name: "PDF" }));
    expect((input as HTMLInputElement).value).toBe("/tmp/out/综述.pdf");
  });

  it("a11y：radiogroup / label / progressbar / alert", async () => {
    setup();
    screen.getByRole("radiogroup");
    screen.getByLabelText("目标");
    exportMock.mockRejectedValueOnce({ code: "IO", message: "disk full" });
    fireEvent.change(screen.getByPlaceholderText("选择导出目标（须在库外）"), {
      target: { value: "/tmp/out/综述.pdf" },
    });
    fireEvent.click(screen.getByRole("button", { name: "导出" }));
    await waitFor(() => screen.getByRole("alert"));
    screen.getByRole("alertdialog");
  });

  it("失败态可重试（重试再次执行导出）", async () => {
    exportMock.mockRejectedValueOnce({ code: "IO", message: "disk full" });
    exportMock.mockResolvedValueOnce({ path: "/tmp/out/综述.pdf", format: "pdf" });
    const { onDone } = setup();
    fireEvent.change(screen.getByPlaceholderText("选择导出目标（须在库外）"), {
      target: { value: "/tmp/out/综述.pdf" },
    });
    fireEvent.click(screen.getByRole("button", { name: "导出" }));
    await waitFor(() => screen.getByRole("button", { name: "重试" }));
    fireEvent.click(screen.getByRole("button", { name: "重试" }));
    await waitFor(() => expect(onDone).toHaveBeenCalled());
    expect(exportMock).toHaveBeenCalledTimes(2);
  });

  it("取消导出：请求取消当前运行，受理后按终态 CANCELLED 关闭", async () => {
    let rejectExport!: (e: unknown) => void;
    exportMock.mockReturnValue(
      new Promise((_resolve, reject) => {
        rejectExport = reject;
      }),
    );
    cancelMock.mockResolvedValue({ accepted: true, reason: "cancelling" });
    const { onClose } = setup({ initialDest: "/tmp/out.docx" });
    fireEvent.click(screen.getByRole("button", { name: "导出" }));
    await waitFor(() => screen.getByRole("button", { name: "取消导出" }));
    fireEvent.click(screen.getByRole("button", { name: "取消导出" }));
    await waitFor(() => expect(cancelMock).toHaveBeenCalledWith("run-test"));
    expect(exportMock.mock.calls[0]?.[5]).toBe("run-test");
    rejectExport({ code: "CANCELLED", message: "操作已取消" });
    await waitFor(() => expect(onClose).toHaveBeenCalled());
  });
});

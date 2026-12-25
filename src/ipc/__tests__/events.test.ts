// M6-7D：listenKernel 的 runId 过滤——并发运行互不串线，watcher 来源（runId 为 null）不被误收。

import { afterEach, describe, expect, it, vi } from "vitest";

type Handler = (event: { payload: { name: string; payload: unknown } }) => void;

const listen = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/event", () => ({ listen }));

import { KERNEL_EVENT, listenKernel } from "../events";

function emit(name: string, payload: unknown) {
  const handler = listen.mock.calls.at(-1)?.[1] as Handler;
  handler({ payload: { name, payload } });
}

afterEach(() => {
  listen.mockReset();
});

describe("listenKernel（M6-7D runId 过滤）", () => {
  it("订阅的是单一传输事件 iris:kernel", () => {
    listenKernel("export.progress", () => undefined);
    expect(listen).toHaveBeenCalledWith(KERNEL_EVENT, expect.any(Function));
  });

  it("不给 runId 时按逻辑名投递（既有语义不变）", () => {
    const seen: unknown[] = [];
    listenKernel("export.progress", (p) => seen.push(p));
    emit("export.progress", { phase: "prepare", pct: 10, runId: "run-a" });
    emit("index.ready", { docs: 1, blocks: 2, runId: null });
    expect(seen).toEqual([{ phase: "prepare", pct: 10, runId: "run-a" }]);
  });

  it("给了 runId 时只投递该次运行的事件", () => {
    const seen: unknown[] = [];
    listenKernel<{ phase: string }>(
      "export.progress",
      (p) => seen.push(p),
      { runId: "run-a" },
    );
    emit("export.progress", { phase: "prepare", pct: 10, runId: "run-b" });
    emit("export.progress", { phase: "prepare", pct: 10, runId: null });
    emit("export.progress", { phase: "pandoc", pct: 60, runId: "run-a" });
    expect(seen).toEqual([{ phase: "pandoc", pct: 60, runId: "run-a" }]);
  });
});

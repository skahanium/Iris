//! 内核事件的前端订阅入口。
//!
//! Tauri 事件名只允许字母、数字、`-`、`/`、`:`、`_`，不能使用契约中的点号
//! 事件名（如 `index.ready`）。因此传输层统一走单个合法事件 `iris:kernel`，
//! 载荷内保留逻辑事件名；契约与订阅方看到的仍是点号名称。

import { listen } from "@tauri-apps/api/event";

export const KERNEL_EVENT = "iris:kernel";

export type KernelEnvelope<T = unknown> = {
  name: string;
  payload: T;
};

/** 带 runId 的事件载荷（index.progress / index.ready / index.error / export.progress / export.done）。 */
export type RunScoped = { runId?: string | null };

/**
 * 订阅一个逻辑事件。给了 `options.runId` 时只投递**该次运行**的事件——
 * 并发导出 / 重建靠它互不串线；watcher 等非命令来源的 `runId` 为 `null`，按运行过滤时被丢弃。
 */
export function listenKernel<T>(
  name: string,
  handler: (payload: T) => void,
  options?: { runId?: string },
): Promise<() => void> {
  return listen<KernelEnvelope<T>>(KERNEL_EVENT, (event) => {
    if (event.payload?.name !== name) return;
    const payload = event.payload.payload;
    if (options?.runId) {
      const runId = (payload as RunScoped | null | undefined)?.runId;
      if (runId !== options.runId) return;
    }
    handler(payload);
  });
}

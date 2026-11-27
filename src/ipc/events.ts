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

export function listenKernel<T>(
  name: string,
  handler: (payload: T) => void,
): Promise<() => void> {
  return listen<KernelEnvelope<T>>(KERNEL_EVENT, (event) => {
    if (event.payload?.name === name) handler(event.payload.payload);
  });
}

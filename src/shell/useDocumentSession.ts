// 文档会话身份：path / coordinator / epoch 必须原子更新。
// 切换、外部事件和异步读取都以同一个 epoch 判断是否仍属于当前文档。

import { useCallback, useRef } from "react";
import type { SaveCoordinator } from "../editor/autosave";

// 文档域状态 hook（useDocumentState.ts）需要保存状态类型；沿用本文件已登记的
// shell→editor 类型依赖，不新增 R6 登记。
export type { DocStatus } from "../editor/autosave";

export interface DocSession {
  path: string;
  coordinator: SaveCoordinator;
  epoch: number;
}

export function useDocSession() {
  const ref = useRef<DocSession | null>(null);
  const seq = useRef(0);

  const activate = useCallback((path: string, coordinator: SaveCoordinator) => {
    seq.current += 1;
    const session: DocSession = { path, coordinator, epoch: seq.current };
    ref.current = session;
    return session;
  }, []);

  const clear = useCallback(() => {
    seq.current += 1;
    ref.current = null;
  }, []);

  const isCurrent = useCallback((session: DocSession | null) => {
    return session !== null && ref.current === session;
  }, []);

  return { ref, activate, clear, isCurrent };
}

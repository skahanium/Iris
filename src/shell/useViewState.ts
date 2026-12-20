// 视图域状态（M6-5 外壳解耦）：数据库视图清单、视图源码态、写回撤销槽位与
// 视图落点 / 重命名 / 移动弹窗。视图内容本身仍以文件为唯一真相。

import { useState } from "react";
import type { PropValue } from "./properties";

export interface ViewListItem {
  path: string;
  name: string;
  layout: "table" | "board";
}

export interface RelocateDialogState {
  mode: "rename" | "move";
  path: string;
  error: string | null;
}

export interface ViewUndoSlot {
  doc: string;
  key: string;
  previous: PropValue | null;
}

export function useViewState() {
  const [viewPaths, setViewPaths] = useState<ReadonlySet<string>>(() => new Set());
  const [viewItems, setViewItems] = useState<ViewListItem[]>([]);
  const [viewRefresh, setViewRefresh] = useState(0);
  const [viewSourceMode, setViewSourceMode] = useState(false);
  // 视图写回的单步撤销槽位（spec §3.3：单元格与看板拖拽写后必须提供撤销提示）。
  const [viewUndo, setViewUndo] = useState<ViewUndoSlot | null>(null);
  /** 新建视图缺少落点时的选择弹窗（v0.10.2）：此前只弹一句 toast 就结束。 */
  const [viewFolderDialog, setViewFolderDialog] = useState<{ error: string | null } | null>(
    null,
  );
  const [relocateDialog, setRelocateDialog] = useState<RelocateDialogState | null>(null);
  return {
    viewPaths,
    setViewPaths,
    viewItems,
    setViewItems,
    viewRefresh,
    setViewRefresh,
    viewSourceMode,
    setViewSourceMode,
    viewUndo,
    setViewUndo,
    viewFolderDialog,
    setViewFolderDialog,
    relocateDialog,
    setRelocateDialog,
  };
}

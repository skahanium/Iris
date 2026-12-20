// 文档域状态（M6-5 外壳解耦）：库信息、活动文档、标签页、权威文本与保存状态。
// 编辑器缓冲是权威；这里只存外壳展示与切换所需的那一份索引。

import { useState } from "react";
import { loadRecentVaults, type RecentVault } from "./recentVaults";
import type { DocTab } from "./tabs";
import type { DocStatus } from "./useDocumentSession";
import type { VaultInfo } from "../ipc/bindings/VaultInfo";

export type NavLock = "idle" | "opening" | "selecting" | "reloading";

export function useDocumentState() {
  const [vault, setVault] = useState<VaultInfo | null>(null);
  /** 最近打开的库（应用级缓存）：首次启动空态的入口。 */
  const [recentVaults, setRecentVaults] = useState<RecentVault[]>(() =>
    loadRecentVaults(),
  );
  const [selected, setSelected] = useState<string | null>(null);
  const [openTabs, setOpenTabs] = useState<DocTab[]>([]);
  const [editorText, setEditorText] = useState("");
  // v0.12.12 / A69：权威文本替换令牌。`editorText` 只在权威替换时推进；普通打字
  // 不碰它（权威是编辑器缓冲），所以光看 text 等值无法区分「缓冲被改脏」。
  const [docRevision, setDocRevision] = useState(0);
  const [editorFocus, setEditorFocus] = useState(false);
  const [sourceMode, setSourceMode] = useState(false);
  const [focusMode, setFocusMode] = useState(false);
  const [docStatus, setDocStatus] = useState<DocStatus | null>(null);
  const [conflictPath, setConflictPath] = useState<string | null>(null);
  const [missingPath, setMissingPath] = useState<string | null>(null);
  const [navLock, setNavLock] = useState<NavLock>("idle");
  return {
    vault,
    setVault,
    recentVaults,
    setRecentVaults,
    selected,
    setSelected,
    openTabs,
    setOpenTabs,
    editorText,
    setEditorText,
    docRevision,
    setDocRevision,
    editorFocus,
    setEditorFocus,
    sourceMode,
    setSourceMode,
    focusMode,
    setFocusMode,
    docStatus,
    setDocStatus,
    conflictPath,
    setConflictPath,
    missingPath,
    setMissingPath,
    navLock,
    setNavLock,
  };
}

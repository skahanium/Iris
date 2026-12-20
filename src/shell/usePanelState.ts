// 面板域状态（M6-5 外壳解耦）：右侧面板开关/页签、链接派生数据、索引逃生舱与
// 属性写回锁。App.tsx 只保留跨域编排；本 hook 承载这一组 useState 的初始值与 setter。

import { useState } from "react";
import type { PanelTab } from "./BacklinksPanel";
import type { DanglingSnapshot } from "./danglingRefresh";

export function usePanelState() {
  const [panelOpen, setPanelOpen] = useState(false);
  const [panelMounted, setPanelMounted] = useState(false);
  const [panelClosing, setPanelClosing] = useState(false);
  const [panelTab, setPanelTab] = useState<PanelTab>("backlinks");
  const [danglingRaws, setDanglingRaws] = useState<DanglingSnapshot["dangling"]>(
    () => new Set(),
  );
  const [linkViewMap, setLinkViewMap] = useState<DanglingSnapshot["views"]>(
    () => new Map(),
  );
  const [missingAssetMap, setMissingAssetMap] = useState<DanglingSnapshot["missing"]>(
    () => new Map(),
  );
  const [invalidLinkMap, setInvalidLinkMap] = useState<DanglingSnapshot["invalid"]>(
    () => new Map(),
  );
  // 索引不可用/查询失败时的逃生舱：保留原文（S4 §4.4），不隐藏内容。
  const [preserveRaw, setPreserveRaw] = useState(false);
  // 属性写回期间锁编辑器：写前 ensureSaved、写后 attachDoc；若异步窗口内继续
  // 输入，attachDoc 会覆盖未保存字节（spec §3.1 活动缓冲自写）。
  const [propertyWriting, setPropertyWriting] = useState(false);
  return {
    panelOpen,
    setPanelOpen,
    panelMounted,
    setPanelMounted,
    panelClosing,
    setPanelClosing,
    panelTab,
    setPanelTab,
    danglingRaws,
    setDanglingRaws,
    linkViewMap,
    setLinkViewMap,
    missingAssetMap,
    setMissingAssetMap,
    invalidLinkMap,
    setInvalidLinkMap,
    preserveRaw,
    setPreserveRaw,
    propertyWriting,
    setPropertyWriting,
  };
}

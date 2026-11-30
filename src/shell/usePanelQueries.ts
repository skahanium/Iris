// 右侧面板数据：反链/大纲的 seq、debounce、当前块与过期清空。
// 文档切换必须先失效旧数据，不能让上一篇的标题/反链继续可点击。

import { useCallback, useEffect, useRef, useState } from "react";
import type { RefObject } from "react";
import type { EditorView } from "@codemirror/view";
import type { LinkRecord } from "../ipc/bindings/LinkRecord";
import type { OutlineItem } from "../ipc/bindings/OutlineItem";
import { backlinksFor, blockAt, outline } from "../ipc/commands";
import type { BacklinksState, PanelTab } from "./BacklinksPanel";

export interface PanelQueriesOptions {
  doc: string | null;
  open: boolean;
  tab: PanelTab;
  viewRef: RefObject<EditorView | null>;
  onMarker?: (step: string, data?: Record<string, unknown>) => void;
}

export function usePanelQueries({
  doc,
  open,
  tab,
  viewRef,
  onMarker,
}: PanelQueriesOptions) {
  const [backlinkItems, setBacklinkItems] = useState<LinkRecord[]>([]);
  const [backlinkState, setBacklinkState] = useState<BacklinksState>({ kind: "idle" });
  const [outlineItems, setOutlineItems] = useState<OutlineItem[]>([]);
  const [outlineState, setOutlineState] = useState<BacklinksState>({ kind: "idle" });
  const [currentBlockId, setCurrentBlockId] = useState<string | null>(null);
  const backlinkSeqRef = useRef(0);
  const outlineSeqRef = useRef(0);
  const currentBlockSeqRef = useRef(0);
  const backlinkTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null);
  const outlineTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null);
  const currentBlockTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null);
  const openRef = useRef(open);
  const tabRef = useRef(tab);
  const docRef = useRef(doc);
  openRef.current = open;
  tabRef.current = tab;
  docRef.current = doc;
  const markerRef = useRef(onMarker);
  markerRef.current = onMarker;

  const clearTimers = useCallback(() => {
    for (const ref of [backlinkTimerRef, outlineTimerRef, currentBlockTimerRef]) {
      if (ref.current !== null) clearTimeout(ref.current);
      ref.current = null;
    }
  }, []);

  const refreshBacklinks = useCallback(
    async (reason: string) => {
      if (!openRef.current || tabRef.current !== "backlinks" || !doc) {
        setBacklinkItems([]);
        setBacklinkState({ kind: "idle" });
        return;
      }
      const seq = ++backlinkSeqRef.current;
      setBacklinkState({ kind: "loading" });
      const started = performance.now();
      try {
        const items = await backlinksFor(doc);
        if (
          seq !== backlinkSeqRef.current ||
          docRef.current !== doc ||
          !openRef.current ||
          tabRef.current !== "backlinks"
        ) {
          return;
        }
        setBacklinkItems(items);
        setBacklinkState({ kind: "ready" });
        if (markerRef.current) {
          void markerRef.current("backlinks_loaded", {
            doc,
            reason,
            count: items.length,
            dangling: items.filter((item) => item.status === "dangling").length,
            groups: new Set(items.map((item) => item.source_doc)).size,
            ms: Math.round(performance.now() - started),
            items: items.map((item) => ({
              source_doc: item.source_doc,
              source_block: item.source_block,
              snapshot: item.snapshot,
              status: item.status,
              target_block: item.target_block,
            })),
          });
        }
      } catch (e: unknown) {
        if (seq !== backlinkSeqRef.current || docRef.current !== doc) return;
        setBacklinkItems([]);
        setBacklinkState({ kind: "error", message: errorText(e) });
        if (markerRef.current) {
          void markerRef.current("backlinks_error", {
            doc,
            reason,
            message: errorText(e),
          });
        }
      }
    },
    [doc],
  );

  const refreshOutline = useCallback(
    async (reason: string) => {
      if (!openRef.current || tabRef.current !== "outline" || !doc) {
        setOutlineItems([]);
        setOutlineState({ kind: "idle" });
        return;
      }
      const seq = ++outlineSeqRef.current;
      setOutlineState({ kind: "loading" });
      const started = performance.now();
      try {
        const items = await outline(doc);
        if (
          seq !== outlineSeqRef.current ||
          docRef.current !== doc ||
          !openRef.current ||
          tabRef.current !== "outline"
        ) {
          return;
        }
        setOutlineItems(items);
        setOutlineState({ kind: "ready" });
        if (markerRef.current) {
          void markerRef.current("outline_loaded", {
            doc,
            reason,
            count: items.length,
            ms: Math.round(performance.now() - started),
            headings: items.map((item) => ({
              level: item.level,
              text: item.text,
              address: item.address,
              block_id: item.block_id,
            })),
          });
        }
      } catch (e: unknown) {
        if (seq !== outlineSeqRef.current || docRef.current !== doc) return;
        setOutlineItems([]);
        setOutlineState({ kind: "error", message: errorText(e) });
        if (markerRef.current) {
          void markerRef.current("outline_error", {
            doc,
            reason,
            message: errorText(e),
          });
        }
      }
    },
    [doc],
  );

  const scheduleBacklinksRefresh = useCallback(
    (reason: string) => {
      if (!openRef.current || tabRef.current !== "backlinks") return;
      if (backlinkTimerRef.current !== null) clearTimeout(backlinkTimerRef.current);
      backlinkTimerRef.current = setTimeout(() => {
        backlinkTimerRef.current = null;
        void refreshBacklinks(reason);
      }, 120);
    },
    [refreshBacklinks],
  );

  const scheduleOutlineRefresh = useCallback(
    (reason: string) => {
      if (!openRef.current || tabRef.current !== "outline") return;
      if (outlineTimerRef.current !== null) clearTimeout(outlineTimerRef.current);
      outlineTimerRef.current = setTimeout(() => {
        outlineTimerRef.current = null;
        void refreshOutline(reason);
      }, 120);
    },
    [refreshOutline],
  );

  const schedulePanelRefresh = useCallback(
    (reason: string) => {
      scheduleBacklinksRefresh(reason);
      scheduleOutlineRefresh(reason);
    },
    [scheduleBacklinksRefresh, scheduleOutlineRefresh],
  );

  const syncCurrentBlock = useCallback(
    async (offset?: number) => {
      const path = doc;
      const view = viewRef.current;
      if (!openRef.current || tabRef.current !== "backlinks") return;
      if (!path || !view || !view.dom.isConnected) return;
      const seq = ++currentBlockSeqRef.current;
      const at = offset ?? view.state.selection.main.head;
      try {
        const block = await blockAt(path, at);
        if (seq !== currentBlockSeqRef.current || docRef.current !== path) return;
        setCurrentBlockId(block.block_id);
        if (markerRef.current) {
          void markerRef.current("backlink_current_block", {
            doc: path,
            offset: at,
            address: block.address,
            block_id: block.block_id,
          });
        }
      } catch (e: unknown) {
        if (seq !== currentBlockSeqRef.current || docRef.current !== path) return;
        if (markerRef.current) {
          void markerRef.current("cursor_block_error", {
            doc: path,
            offset: at,
            message: errorText(e),
          });
        }
      }
    },
    [doc, viewRef],
  );

  // 文档/面板/Tab 变化：先失效旧数据，再按当前 Tab 查询。
  useEffect(() => {
    clearTimers();
    setBacklinkItems([]);
    setBacklinkState({ kind: "idle" });
    setOutlineItems([]);
    setOutlineState({ kind: "idle" });
    setCurrentBlockId(null);
    if (!open) return;
    if (tab === "outline") {
      void refreshOutline("open");
      return;
    }
    void refreshBacklinks("open");
    const raf = requestAnimationFrame(() => {
      if (openRef.current && tabRef.current === "backlinks") {
        void syncCurrentBlock();
      }
    });
    return () => cancelAnimationFrame(raf);
  }, [open, tab, doc, refreshBacklinks, refreshOutline, syncCurrentBlock, clearTimers]);

  useEffect(() => () => clearTimers(), [clearTimers]);

  return {
    backlinkItems,
    backlinkState,
    outlineItems,
    outlineState,
    currentBlockId,
    refreshBacklinks,
    refreshOutline,
    schedulePanelRefresh,
    scheduleBacklinksRefresh,
    scheduleOutlineRefresh,
    syncCurrentBlock,
  };
}

function errorText(e: unknown): string {
  if (e && typeof e === "object" && "message" in e) {
    return String((e as { message: unknown }).message);
  }
  return String(e);
}

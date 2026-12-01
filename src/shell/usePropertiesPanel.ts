// 属性面板数据与写回（M1b S3）：properties_get/types_get 加载、单键写回、
// 单步撤销。文档切换按 epoch 失效旧数据（与 usePanelQueries 同思路）；
// 写回经注入的 syncWrite（App 提供 setPropertyAndSync 协议实现）。

import { useCallback, useEffect, useRef, useState } from "react";
import type { PropertiesSnapshot } from "../ipc/bindings/PropertiesSnapshot";
import type { TypesSnapshot } from "../ipc/bindings/TypesSnapshot";
import { propertiesGet, typesGet } from "../ipc/commands";
import type { PropValue } from "./properties";
import type { PropertiesLoadState } from "./PropertiesPanel";

export interface PropertiesWriteResult {
  hash: string;
  key: string;
  value: unknown;
}

export interface PropertiesPanelData {
  doc: string | null;
  snapshot: PropertiesSnapshot | null;
  types: TypesSnapshot | null;
  typesMalformed: boolean;
  state: PropertiesLoadState;
  loadError: string;
  busy: boolean;
  /** 单步撤销槽位（仅最近一次写入） */
  undo: { key: string; previous: PropValue } | null;
  commit: (key: string, value: PropValue | null) => Promise<boolean>;
  chooseType: (type: string) => Promise<boolean>;
  undoLast: () => Promise<void>;
  clearUndo: () => void;
  refresh: (reason: string) => void;
}

export interface PropertiesPanelOptions {
  doc: string | null;
  open: boolean;
  tab: string;
  /** 写回协议：ensureSaved → property.set → readDoc/attachDoc（spec §3.1） */
  syncWrite: (
    doc: string,
    key: string,
    value: PropValue | null,
  ) => Promise<PropertiesWriteResult | null>;
  onMarker?: (step: string, data?: Record<string, unknown>) => void;
}

export function usePropertiesPanel({
  doc,
  open,
  tab,
  syncWrite,
  onMarker,
}: PropertiesPanelOptions): PropertiesPanelData {
  const [snapshot, setSnapshot] = useState<PropertiesSnapshot | null>(null);
  const [types, setTypes] = useState<TypesSnapshot | null>(null);
  const [typesMalformed, setTypesMalformed] = useState(false);
  const [state, setState] = useState<PropertiesLoadState>("idle");
  const [loadError, setLoadError] = useState("");
  const [busy, setBusy] = useState(false);
  const [undo, setUndo] = useState<{ key: string; previous: PropValue } | null>(null);
  const seqRef = useRef(0);
  const docRef = useRef(doc);
  const openRef = useRef(open);
  const tabRef = useRef(tab);
  const markerRef = useRef(onMarker);
  const syncWriteRef = useRef(syncWrite);
  docRef.current = doc;
  openRef.current = open;
  tabRef.current = tab;
  markerRef.current = onMarker;
  syncWriteRef.current = syncWrite;

  // E1 仅：输出字段/类型按钮的视口矩形，避免验收脚本依赖 Tab 顺序。
  const emitGeometry = useCallback((path: string) => {
    let tries = 0;
    const measure = () => {
      const rect = (el: Element) => {
        const r = el.getBoundingClientRect();
        return { x: r.x, y: r.y, w: r.width, h: r.height };
      };
      const fields = Array.from(
        document.querySelectorAll<HTMLElement>("[data-property-input]"),
      ).map((el) => ({
        key: el.dataset.propertyInput ?? "",
        ...rect(el),
      }));
      // React 提交与 rAF 有先后抖动；字段还没挂上时再等一帧，避免 E1
      // 读到空几何后点到旧坐标。
      if (fields.length === 0 && tries < 10) {
        tries += 1;
        requestAnimationFrame(measure);
        return;
      }
      const buttons = Array.from(
        document.querySelectorAll<HTMLElement>('[data-marker="property_type_confirm"]'),
      ).map((el) => ({ key: "type_confirm", ...rect(el) }));
      void markerRef.current?.("properties_geometry", { doc: path, fields, buttons });
    };
    requestAnimationFrame(measure);
  }, []);

  const refresh = useCallback(
    (reason: string) => {
      const active = () =>
        openRef.current && tabRef.current === "properties" && docRef.current === doc;
      if (!doc || !open || tab !== "properties") {
        setSnapshot(null);
        setState("idle");
        return;
      }
      const seq = ++seqRef.current;
      setState("loading");
      void (async () => {
        try {
          // 类型注册表与属性并行读取；注册表 malformed 只影响只读提示
          const [typesResult, snap] = await Promise.all([
            typesGet()
              .then((t) => ({ t, malformed: false }))
              .catch((e: unknown) => {
                const code = (e as { code?: string })?.code ?? "";
                return { t: null, malformed: code === "INVALID_REGISTRY" };
              }),
            propertiesGet(doc),
          ]);
          if (seq !== seqRef.current || !active()) return;
          setTypes(typesResult.t);
          setTypesMalformed(typesResult.malformed);
          setSnapshot(snap);
          setState("ready");
          setLoadError("");
          if (markerRef.current) {
            void markerRef.current("properties_loaded", {
              doc,
              reason,
              count: snap.properties.length,
            });
            emitGeometry(doc);
          }
        } catch (e: unknown) {
          if (seq !== seqRef.current || !active()) return;
          setSnapshot(null);
          setState("error");
          setLoadError((e as { message?: string })?.message ?? "无法读取属性");
          if (markerRef.current) {
            void markerRef.current("properties_error", {
              doc,
              reason,
              message: (e as { message?: string })?.message ?? "",
            });
          }
        }
      })();
    },
    [doc, open, tab, emitGeometry],
  );

  // 文档切换/开合/换 tab 时加载或失效
  useEffect(() => {
    setUndo(null);
    refresh("switch");
  }, [refresh]);

  const commit = useCallback(
    async (key: string, value: PropValue | null): Promise<boolean> => {
      const target = docRef.current;
      if (!target || busy) return false;
      const before = snapshot?.properties.find((p) => p.key === key)?.value ?? null;
      setBusy(true);
      try {
        const result = await syncWriteRef.current(target, key, value);
        if (!result) return false; // ensureSaved 取消等
        setUndo({ key, previous: before });
        // 写后按返回值就地刷新（面板为准），再按需拉取一次校准警告
        if (markerRef.current) {
          void markerRef.current(value === null ? "property_deleted" : "property_set", {
            doc: target,
            key,
            hash: result.hash,
          });
        }
        refresh("written");
        return true;
      } catch (e: unknown) {
        const code = (e as { code?: string })?.code ?? "";
        if (markerRef.current) {
          void markerRef.current("property_error", {
            doc: target,
            key,
            code,
            message: (e as { message?: string })?.message ?? "",
          });
        }
        // 冲突/失败：提示由宿主 toast；面板保留草稿不关闭（s3 §4.3）
        return false;
      } finally {
        setBusy(false);
      }
    },
    [busy, refresh, snapshot],
  );

  const chooseType = useCallback(
    async (type: string): Promise<boolean> => {
      const ok = await commit("type", type);
      if (ok && markerRef.current && docRef.current) {
        void markerRef.current("property_type_chosen", { doc: docRef.current, type });
      }
      return ok;
    },
    [commit],
  );

  const undoLast = useCallback(async () => {
    const slot = undo;
    if (!slot || !docRef.current) return;
    setUndo(null);
    const ok = await commit(slot.key, slot.previous);
    if (ok && markerRef.current) {
      void markerRef.current("property_undo", { doc: docRef.current, key: slot.key });
    } else if (markerRef.current) {
      void markerRef.current("property_undo_failed", { doc: docRef.current, key: slot.key });
    }
  }, [commit, undo]);

  const clearUndo = useCallback(() => setUndo(null), []);

  return {
    doc,
    snapshot,
    types,
    typesMalformed,
    state,
    loadError,
    busy,
    undo,
    commit,
    chooseType,
    undoLast,
    clearUndo,
    refresh,
  };
}

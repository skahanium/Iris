// 大纲当前标题高亮所需的光标偏移（v0.12.12 / B5）。
//
// 此前 `currentOffset` 是 App 的 state：选区每 120ms 去抖后 `setCurrentOffset` 一次，
// 整棵 App（含 20k 文件树）跟着重渲染——即使右侧面板关着或不在大纲 tab。把状态下沉到
// 面板自己订阅的一个极小 store：App 只写，`BacklinksPanel` 只读，App 不再因选区变化
// 而重渲染。按 App 实例创建（不放模块单例），测试之间互不泄漏。
import { useSyncExternalStore } from "react";

export interface OutlineOffsetStore {
  get: () => number | null;
  set: (offset: number | null) => void;
  subscribe: (listener: () => void) => () => void;
}

export function createOutlineOffsetStore(): OutlineOffsetStore {
  let value: number | null = null;
  const listeners = new Set<() => void>();
  return {
    get: () => value,
    set: (next) => {
      if (next === value) return;
      value = next;
      for (const listener of [...listeners]) listener();
    },
    subscribe: (listener) => {
      listeners.add(listener);
      return () => {
        listeners.delete(listener);
      };
    },
  };
}

/** 组件侧订阅（`useSyncExternalStore`）；未提供 store 时视为 null（无高亮）。 */
export function useOutlineOffset(store: OutlineOffsetStore | null | undefined): number | null {
  return useSyncExternalStore(
    store ? store.subscribe : () => () => {},
    store ? store.get : () => null,
    store ? store.get : () => null,
  );
}

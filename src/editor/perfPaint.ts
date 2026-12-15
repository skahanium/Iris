// B40 · 真实 keydown→paint 采样（v0.12.11）。
//
// 使用浏览器 Event Timing API（W3C；Safari 26.2+ / Chromium 支持）。
// `PerformanceEventTiming.duration` 是「事件时间戳 → 下一次绘制之后」的持续时间；
// 这正是 spec §4.2「击键到绘制」口径，不是 keydown→rAF 代理。
//
// 限制（如实记录）：`durationThreshold` 规范最小值 16ms——只上报 ≥16ms 的交互；
// 更快的事件不会产生 entry，因此本指标是**有下限的**趋势值（不是全量分布，也不得
// 与 keydown→rAF 的输入延迟混同）。`frame_proxy` 仍单独保留作趋势对照。
export interface EventTimingLike {
  entryType?: string;
  name?: string;
  duration?: number;
}

/** 从一条 PerformanceEntry 里取出 keydown 的 paint duration（ms）；不匹配返回 null。 */
export function paintDurationOfEvent(entry: EventTimingLike): number | null {
  if (entry.entryType !== "event" || entry.name !== "keydown") return null;
  if (typeof entry.duration !== "number" || !(entry.duration > 0)) return null;
  return entry.duration;
}

/**
 * 观察 keydown 的 Event Timing entry，命中时回调 `duration`（ms）。不支持 Event Timing
 * 或无法创建 observer 时返回 null（调用方无需假装有数据）。返回值是 cleanup。
 */
export function observeKeydownPaint(cb: (ms: number) => void): (() => void) | null {
  if (typeof PerformanceObserver === "undefined") return null;
  const supported =
    (PerformanceObserver as unknown as { supportedEntryTypes?: readonly string[] })
      .supportedEntryTypes ?? [];
  if (!supported.includes("event")) return null;
  let observer: PerformanceObserver;
  try {
    observer = new PerformanceObserver((list) => {
      for (const entry of list.getEntries()) {
        const ms = paintDurationOfEvent(entry as unknown as EventTimingLike);
        if (ms !== null) cb(ms);
      }
    });
    try {
      observer.observe({
        type: "event",
        buffered: false,
        durationThreshold: 16,
      } as unknown as PerformanceObserverInit);
    } catch {
      // 某些实现忽略 durationThreshold；退回 entryTypes 形态（仍由服务端精度决定）。
      observer.observe({ entryTypes: ["event"] });
    }
  } catch {
    return null;
  }
  return () => observer.disconnect();
}

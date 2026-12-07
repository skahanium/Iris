// 平台判据：唯一来源是内核命令 `app.about` 的 platform 字段（"{OS}-{ARCH}"）。
//
// 不用 navigator.userAgent：视觉回归的 mock 把 `app.about` 钉成 darwin，只有走它才能让
// 55 张基线稳定停在 macOS 分支（见 docs/design/README.md「视觉回归」）。首帧前由
// main.tsx 解析，因此 Windows 的自绘标题栏不会先渲染成 macOS 形态。

import { useSyncExternalStore } from "react";

import { executeCommand } from "../ipc/commands";

export type Platform = "macos" | "windows";

const DEFAULT_PLATFORM: Platform = "macos";
/**
 * 首帧等待上限。正常几毫秒就返回；设小值是因为 spec §4 的冷启动硬门槛是「2k 笔记 < 1s
 * 到可输入」，首帧不能被平台判据拖住——超时即先按 macOS 渲染，后台重试成功后经订阅纠正
 * （Windows 上表现为一次短暂的形态切换，好过阻塞启动）。
 */
const RESOLVE_TIMEOUT_MS = 250;

let current: Platform = DEFAULT_PLATFORM;
const listeners = new Set<() => void>();

/** 归一化 `app.about` 的 platform；未知值一律回退 macOS（保持既有形态）。 */
export function normalizePlatform(raw: unknown): Platform {
  const value = typeof raw === "string" ? raw.toLowerCase() : "";
  if (value.startsWith("windows")) return "windows";
  // 真机是 macos-aarch64；视觉回归 mock 是 darwin。
  if (value.startsWith("macos") || value.startsWith("darwin")) return "macos";
  return DEFAULT_PLATFORM;
}

function publish(next: Platform): void {
  if (next === current) return;
  current = next;
  if (typeof document !== "undefined") {
    document.documentElement.dataset.platform = next;
  }
  listeners.forEach((listener) => listener());
}

async function resolvePlatform(): Promise<Platform> {
  const info = (await executeCommand("app.about")) as { platform?: string } | null;
  return normalizePlatform(info?.platform);
}

function withTimeout<T>(promise: Promise<T>, ms: number): Promise<T> {
  return new Promise<T>((resolve, reject) => {
    const timer = setTimeout(() => reject(new Error("platform resolve timeout")), ms);
    promise.then(
      (value) => {
        clearTimeout(timer);
        resolve(value);
      },
      (error) => {
        clearTimeout(timer);
        reject(error);
      },
    );
  });
}

/** 首帧前调用：解析平台并写入 `documentElement.dataset.platform`。 */
export async function initPlatform(): Promise<Platform> {
  if (typeof document !== "undefined") {
    document.documentElement.dataset.platform = current;
  }
  try {
    publish(await withTimeout(resolvePlatform(), RESOLVE_TIMEOUT_MS));
  } catch {
    // 超时或失败：先按 macOS 渲染，后台重试一次，成功后经订阅纠正。
    void resolvePlatform()
      .then(publish)
      .catch(() => undefined);
  }
  return readPlatform();
}

export function readPlatform(): Platform {
  if (typeof document !== "undefined") {
    const attr = document.documentElement.dataset.platform;
    if (attr === "windows" || attr === "macos") return attr;
  }
  return current;
}

/** Windows 自绘标题栏（ADR-0026）：平台分支的唯一判断入口。 */
export function isWindowsChrome(): boolean {
  return readPlatform() === "windows";
}

export function subscribePlatform(listener: () => void): () => void {
  listeners.add(listener);
  return () => {
    listeners.delete(listener);
  };
}

/** 订阅平台判据：首帧已由 main.tsx 解析，此处只处理超时后的纠正。 */
export function usePlatform(): Platform {
  return useSyncExternalStore(subscribePlatform, readPlatform, readPlatform);
}

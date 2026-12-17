// 极简 CDP 客户端 + 超时解析（v0.12.18 B7a / debt C42；复核修复：可单测）。
//
// 拆出独立模块是为了让 `scripts/test-visual-cdp-timeout.mjs` 能用假 WebSocket
// 直接断言超时 reject、pending 清理与迟到响应忽略，而不必启动 Vite/Chrome。
import { Buffer } from "node:buffer";

export const DEFAULT_CDP_TIMEOUT_MS = 30000;

/**
 * 解析 `VR_CDP_TIMEOUT_MS`：必须有限且 > 0，否则回退 30000。
 * 旧实现 `Number(env ?? 30000)` 会把 `abc`/`0`/负数变成 NaN/0ms，令每条 CDP 调用
 * 立刻超时或行为未定义（B7a 复核修复）。
 */
export function parseCdpTimeoutMs(raw) {
  if (raw === undefined || raw === null || raw === "") return DEFAULT_CDP_TIMEOUT_MS;
  const n = Number(raw);
  return Number.isFinite(n) && n > 0 ? n : DEFAULT_CDP_TIMEOUT_MS;
}

/** 极简 CDP 客户端：只实现 send/on。 */
export class Cdp {
  constructor(wsUrl, timeoutMs = DEFAULT_CDP_TIMEOUT_MS) {
    this.ws = new WebSocket(wsUrl);
    this.timeoutMs =
      Number.isFinite(timeoutMs) && timeoutMs > 0 ? timeoutMs : DEFAULT_CDP_TIMEOUT_MS;
    this.seq = 0;
    this.pending = new Map();
    this.listeners = new Map();
    this.ready = new Promise((resolvePromise, rejectPromise) => {
      // v0.12.18 B7a：连接本身也要有死线（socket 永不 open 时旧实现会一直等）。
      const timer = setTimeout(
        () => rejectPromise(new Error(`CDP 连接超时（${this.timeoutMs}ms）：${wsUrl}`)),
        this.timeoutMs,
      );
      this.ws.addEventListener("open", () => {
        clearTimeout(timer);
        resolvePromise();
      });
      this.ws.addEventListener("error", (e) => {
        clearTimeout(timer);
        rejectPromise(new Error(`CDP 连接失败：${e.message ?? e}`));
      });
    });
    this.ws.addEventListener("message", (ev) => {
      const msg = JSON.parse(typeof ev.data === "string" ? ev.data : Buffer.from(ev.data).toString());
      if (msg.id !== undefined && this.pending.has(msg.id)) {
        const { resolve: ok, reject: fail, method: failedMethod } = this.pending.get(msg.id);
        this.pending.delete(msg.id);
        if (msg.error) fail(new Error(`${msg.error.message}（${msg.error.code}）@ ${failedMethod ?? "?"}`));
        else ok(msg.result);
        return;
      }
      if (msg.method) {
        const key = msg.sessionId ? `${msg.sessionId}:${msg.method}` : msg.method;
        for (const fn of this.listeners.get(key) ?? []) fn(msg.params);
      }
    });
  }

  async send(method, params = {}, sessionId) {
    await this.ready;
    const id = ++this.seq;
    const payload = { id, method, params };
    if (sessionId) payload.sessionId = sessionId;
    return new Promise((ok, fail) => {
      // v0.12.18 B7a（debt C42）：每条调用自带超时；超时即 reject 并从 pending 移除，
      // 之后迟到的响应找不到条目即被忽略（见 message 监听器）。
      const timer = setTimeout(() => {
        if (!this.pending.delete(id)) return;
        fail(
          new Error(`CDP 调用超时（${this.timeoutMs}ms）：${method}${sessionId ? ` @ ${sessionId}` : ""}`),
        );
      }, this.timeoutMs);
      this.pending.set(id, {
        resolve: (value) => {
          clearTimeout(timer);
          ok(value);
        },
        reject: (err) => {
          clearTimeout(timer);
          fail(err);
        },
        method,
      });
      try {
        this.ws.send(JSON.stringify(payload));
      } catch (err) {
        clearTimeout(timer);
        this.pending.delete(id);
        fail(err instanceof Error ? err : new Error(String(err)));
      }
    });
  }

  on(sessionId, method, fn) {
    const key = `${sessionId}:${method}`;
    if (!this.listeners.has(key)) this.listeners.set(key, []);
    this.listeners.get(key).push(fn);
  }

  close() {
    this.ws.close();
  }
}

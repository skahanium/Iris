#!/usr/bin/env node
// C42 CDP 超时夹具（v0.12.18 B7a 复核修复）。
//
// 直接针对 `visual-regression/cdp.mjs`：用假 WebSocket 断言连接/调用超时 reject、
// pending 清理、迟到响应忽略、send 抛错清理与超时参数校验；不启动 Vite/Chrome。
// 运行：node scripts/test-visual-cdp-timeout.mjs
import assert from "node:assert/strict";
import {
  Cdp,
  DEFAULT_CDP_TIMEOUT_MS,
  parseCdpTimeoutMs,
} from "./visual-regression/cdp.mjs";

class FakeWebSocket {
  static instances = [];

  constructor(url) {
    this.url = url;
    this.listeners = new Map();
    this.sent = [];
    this.throwOnSend = false;
    this.closed = false;
    FakeWebSocket.instances.push(this);
  }

  addEventListener(type, fn) {
    if (!this.listeners.has(type)) this.listeners.set(type, []);
    this.listeners.get(type).push(fn);
  }

  emit(type, event = {}) {
    for (const fn of this.listeners.get(type) ?? []) fn(event);
  }

  send(data) {
    if (this.throwOnSend) {
      this.throwOnSend = false;
      throw new Error("boom");
    }
    this.sent.push(data);
  }

  close() {
    this.closed = true;
  }

  lastId() {
    return JSON.parse(this.sent.at(-1)).id;
  }
}

globalThis.WebSocket = FakeWebSocket;
const lastWs = () => FakeWebSocket.instances.at(-1);
/** send() 先 await ready 再挂 pending；让出一个事件循环再断言。 */
const tick = () => new Promise((resolveTick) => setTimeout(resolveTick, 0));

// 1. 超时参数校验：旧实现 Number("abc"|"0"|"-5") 会变成 NaN/0。
assert.equal(parseCdpTimeoutMs(undefined), DEFAULT_CDP_TIMEOUT_MS);
assert.equal(parseCdpTimeoutMs(null), DEFAULT_CDP_TIMEOUT_MS);
assert.equal(parseCdpTimeoutMs(""), DEFAULT_CDP_TIMEOUT_MS);
assert.equal(parseCdpTimeoutMs("abc"), DEFAULT_CDP_TIMEOUT_MS);
assert.equal(parseCdpTimeoutMs("0"), DEFAULT_CDP_TIMEOUT_MS);
assert.equal(parseCdpTimeoutMs("-5"), DEFAULT_CDP_TIMEOUT_MS);
assert.equal(parseCdpTimeoutMs("250"), 250);
assert.equal(parseCdpTimeoutMs(75), 75);
console.log("PASS parseCdpTimeoutMs：非法/缺失回退 30000，正数原样保留");

// 2. 连接超时：socket 永不 open 时必须 reject，而不是无限等待。
const connTimeout = new Cdp("ws://conn-timeout", 40);
await assert.rejects(connTimeout.ready, /CDP 连接超时（40ms）：ws:\/\/conn-timeout/);
console.log("PASS 连接超时 reject（40ms）");

// 3. 连接错误：error 事件必须 reject 并清掉连接定时器。
const connError = new Cdp("ws://conn-error", 1000);
lastWs().emit("error", { message: "boom" });
await assert.rejects(connError.ready, /CDP 连接失败：boom/);
console.log("PASS 连接 error reject");

// 4. 调用超时：reject、pending 清空、迟到响应不复活。
const cdp = new Cdp("ws://call-timeout", 40);
const ws = lastWs();
ws.emit("open");
await cdp.ready;
const timed = cdp.send("Runtime.evaluate", { expression: "1" }, "S1");
await tick();
assert.equal(cdp.pending.size, 1);
await assert.rejects(timed, /CDP 调用超时（40ms）：Runtime\.evaluate @ S1/);
assert.equal(cdp.pending.size, 0);
const timedId = ws.lastId();
ws.emit("message", {
  data: JSON.stringify({ id: timedId, result: { value: 1 } }),
});
assert.equal(cdp.pending.size, 0);
console.log("PASS 调用超时 reject、pending 清理、迟到响应忽略");

// 5. 正常响应：resolve 并清理 pending / 定时器。
const normal = cdp.send("Browser.version");
await tick();
const normalId = ws.lastId();
ws.emit("message", {
  data: JSON.stringify({ id: normalId, result: { product: "FakeChrome" } }),
});
assert.deepEqual(await normal, { product: "FakeChrome" });
assert.equal(cdp.pending.size, 0);

// 6. send 同步抛错：reject 且不得留下 pending 条目。
ws.throwOnSend = true;
await assert.rejects(cdp.send("Broken.call"), /boom/);
assert.equal(cdp.pending.size, 0);
console.log("PASS 正常响应 resolve、send 抛错清理");

// 7. 事件监听按 sessionId + method 路由。
let seen = null;
cdp.on("S2", "Page.loadEventFired", (params) => {
  seen = params;
});
ws.emit("message", {
  data: JSON.stringify({
    method: "Page.loadEventFired",
    params: { timestamp: 1 },
    sessionId: "S2",
  }),
});
assert.deepEqual(seen, { timestamp: 1 });
console.log("PASS 事件监听路由");

console.log("C42 CDP 超时夹具：全部 PASS（7 组断言）");

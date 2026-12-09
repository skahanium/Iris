#!/usr/bin/env node
// v0.10.2 §8.2 手工验收清单的**机械化执行**（headless Chrome + mock IPC + CDP）。
//
// 与 `visual-regression.mjs` 的分工：那个脚本逐像素对拍基线；本脚本对每一条
// 手工验收项做**计算样式 / DOM 断言**，并把结果写成可审计的证据文本。
//
// 用法：node scripts/manual-acceptance-v0.10.2.mjs
// 输出：docs/m3f/evidence/v0.10.2/manual-acceptance.txt（以及控制台摘要）
//
// 判据来源：PLAN-v0.10.1-v0.10.2.md §8.2（15 项）+ docs/m3f/plan.md §4。

import { execFileSync, spawn } from "node:child_process";
import { mkdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { tmpdir } from "node:os";
import { rmSync } from "node:fs";

import { mockIpcSource } from "./visual-regression/mock-ipc.mjs";
import { DRIVER_SOURCE } from "./visual-regression/states.mjs";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "..");
const DEV_PORT = 5173;
const DEV_URL = `http://localhost:${DEV_PORT}/`;
// 证据目录按「当前里程碑 + 分支版本」推导（check-evidence-writes 规则 2 禁止写死
// docs/<milestone>/evidence/vX.Y.Z）。与 scripts/lib/evidence-out.sh 同源。
function deriveEvidenceDir() {
  const milestone =
    execFileSync("bash", [
      "-c",
      `sed -n 's/^CURRENT_MILESTONE_DIR="\\([^"]*\\)".*/\\1/p' "${join(ROOT, "scripts/check-doc-sync.sh")}" | head -1`,
    ])
      .toString()
      .trim() || "docs/m3";
  const version = execFileSync("bash", [join(ROOT, "scripts/check-version.sh"), "--print-expected"])
    .toString()
    .trim();
  return join(ROOT, milestone, "evidence", `v${version}`);
}
const EVIDENCE_DIR = deriveEvidenceDir();
const OUT = join(EVIDENCE_DIR, "manual-acceptance.txt");

const delay = (ms) => new Promise((r) => setTimeout(r, ms));

async function portOpen(port) {
  try {
    const res = await fetch(`http://localhost:${port}/`);
    return res.ok;
  } catch {
    return false;
  }
}

const cleanups = [];
function registerCleanup(fn) {
  cleanups.push(fn);
}
function runCleanups() {
  for (const fn of cleanups.splice(0)) {
    try {
      fn();
    } catch {
      /* best effort */
    }
  }
}
process.on("SIGTERM", () => {
  runCleanups();
  process.exit(143);
});
process.on("exit", runCleanups);

function killGroup(child) {
  try {
    process.kill(-child.pid, "SIGTERM");
  } catch {
    try {
      child.kill("SIGTERM");
    } catch {
      /* ignore */
    }
  }
}

async function startVite() {
  if (await portOpen(DEV_PORT)) return;
  const child = spawn(
    process.execPath,
    [join(ROOT, "node_modules/vite/bin/vite.js"), "--port", String(DEV_PORT), "--strictPort"],
    { cwd: ROOT, stdio: ["ignore", "pipe", "pipe"], detached: true },
  );
  registerCleanup(() => killGroup(child));
  for (let i = 0; i < 100; i += 1) {
    if (await portOpen(DEV_PORT)) return;
    await delay(100);
  }
  throw new Error("vite 60s 内未就绪");
}

const CHROME = "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome";

async function startChrome() {
  const profile = join(tmpdir(), `iris-ma-${Date.now()}`);
  const child = spawn(
    CHROME,
    [
      "--headless=new",
      "--remote-debugging-port=0",
      `--user-data-dir=${profile}`,
      "--no-first-run",
      "--no-default-browser-check",
      "--hide-scrollbars",
      "--disable-gpu",
      "--force-color-profile=srgb",
      "--disable-lcd-text",
      "about:blank",
    ],
    { stdio: ["ignore", "pipe", "pipe"], detached: true },
  );
  registerCleanup(() => {
    killGroup(child);
    rmSync(profile, { recursive: true, force: true });
  });
  const wsUrl = await new Promise((resolvePromise, rejectPromise) => {
    let buf = "";
    const timer = setTimeout(() => rejectPromise(new Error("Chrome 15s 内未给出端点")), 15000);
    const onData = (d) => {
      buf += d.toString();
      const m = /DevTools listening on (ws:\/\/[^\s]+)/.exec(buf);
      if (m) {
        clearTimeout(timer);
        resolvePromise(m[1]);
      }
    };
    child.stderr.on("data", onData);
    child.stdout.on("data", onData);
    child.on("exit", (code) => {
      clearTimeout(timer);
      rejectPromise(new Error(`Chrome 提前退出（${code}）：\n${buf}`));
    });
  });
  return wsUrl;
}

class Cdp {
  constructor(wsUrl) {
    this.ws = new WebSocket(wsUrl);
    this.seq = 0;
    this.pending = new Map();
    this.ready = new Promise((resolvePromise, rejectPromise) => {
      this.ws.addEventListener("open", () => resolvePromise());
      this.ws.addEventListener("error", (e) => rejectPromise(new Error(`CDP 失败：${e.message ?? e}`)));
    });
    this.ws.addEventListener("message", (ev) => {
      const msg = JSON.parse(typeof ev.data === "string" ? ev.data : Buffer.from(ev.data).toString());
      if (msg.id !== undefined && this.pending.has(msg.id)) {
        const { ok, fail, method } = this.pending.get(msg.id);
        this.pending.delete(msg.id);
        if (msg.error) fail(new Error(`${msg.error.message} @ ${method}`));
        else ok(msg.result);
      }
    });
  }
  async send(method, params = {}, sessionId) {
    await this.ready;
    const id = ++this.seq;
    const payload = { id, method, params };
    if (sessionId) payload.sessionId = sessionId;
    return new Promise((ok, fail) => {
      this.pending.set(id, { ok, fail, method });
      this.ws.send(JSON.stringify(payload));
    });
  }
  close() {
    this.ws.close();
  }
}

async function evaluate(cdp, sid, expression) {
  const res = await cdp.send(
    "Runtime.evaluate",
    { expression, returnByValue: true, awaitPromise: true },
    sid,
  );
  if (res.exceptionDetails) {
    throw new Error(res.exceptionDetails.exception?.description ?? res.exceptionDetails.text);
  }
  return res.result.value;
}

async function waitFor(cdp, sid, selector, timeoutMs = 8000) {
  const started = Date.now();
  while (Date.now() - started < timeoutMs) {
    if (await evaluate(cdp, sid, `Boolean(document.querySelector(${JSON.stringify(selector)}))`)) return;
    await delay(80);
  }
  const html = await evaluate(cdp, sid, "document.documentElement?.outerHTML?.slice(0, 800) ?? '(no html)'").catch(() => "(eval failed)");
  throw new Error(`等待超时：${selector}\n--- html ---\n${html}`);
}

async function mouse(cdp, sid, x, y, type = "mouseMoved") {
  await cdp.send(
    "Input.dispatchMouseEvent",
    { type, x, y, button: type === "mouseMoved" ? "none" : "left", clickCount: 1 },
    sid,
  );
}

async function clickSelector(cdp, sid, selector) {
  const box = await evaluate(
    cdp,
    sid,
    `(() => { const el = document.querySelector(${JSON.stringify(selector)});
      if (!el) return null;
      el.scrollIntoView({ block: "nearest" });
      const r = el.getBoundingClientRect();
      const x = Math.round(r.left + r.width / 2), y = Math.round(r.top + r.height / 2);
      const hit = document.elementFromPoint(x, y);
      return { x, y, hit: hit === el || el.contains(hit) }; })()`,
  );
  if (!box) throw new Error(`点击目标不存在：${selector}`);
  if (!box.hit) throw new Error(`点击目标被遮挡：${selector}`);
  await mouse(cdp, sid, box.x, box.y, "mouseMoved");
  await mouse(cdp, sid, box.x, box.y, "mousePressed");
  await mouse(cdp, sid, box.x, box.y, "mouseReleased");
  await delay(60);
}

async function key(cdp, sid, keyName, { shift = false, meta = false } = {}) {
  const code = keyName.length === 1 ? `Key${keyName.toUpperCase()}` : keyName;
  const modifiers = (shift ? 8 : 0) | (meta ? 4 : 0);
  await cdp.send(
    "Input.dispatchKeyEvent",
    { type: "keyDown", key: keyName, code, modifiers, windowsVirtualKeyCode: keyName.length === 1 ? keyName.toUpperCase().charCodeAt(0) : 0 },
    sid,
  );
  await cdp.send("Input.dispatchKeyEvent", { type: "keyUp", key: keyName, code, modifiers }, sid);
  await delay(40);
}

const results = [];
function record(id, name, pass, detail) {
  results.push({ id, name, pass, detail });
  console.log(`  ${pass ? "✓" : "✗"} ${id} ${name}${detail ? ` — ${detail}` : ""}`);
}

async function main() {
  await startVite();
  const wsUrl = await startChrome();
  const cdp = new Cdp(wsUrl);
  const { targetId } = await cdp.send("Target.createTarget", { url: "about:blank" });
  const { sessionId: sid } = await cdp.send("Target.attachToTarget", { targetId, flatten: true });
  registerCleanup(() => cdp.close());

  await cdp.send("Page.enable", {}, sid);
  await cdp.send("Runtime.enable", {}, sid);
  cdp.ws.addEventListener("message", (ev) => {
    const msg = JSON.parse(typeof ev.data === "string" ? ev.data : Buffer.from(ev.data).toString());
    if (msg.method === "Runtime.exceptionThrown") {
      const d = msg.params.exceptionDetails;
      console.error("[page]", d.exception?.description ?? d.text);
    }
    if (msg.method === "Runtime.consoleAPICalled" && msg.params.type === "error") {
      console.error("[console.error]", msg.params.args?.map((a) => a.value ?? a.description).join(" "));
    }
  });
  await cdp.send(
    "Emulation.setDeviceMetricsOverride",
    { width: 1200, height: 800, deviceScaleFactor: 2, mobile: false },
    sid,
  );
  await cdp.send(
    "Emulation.setEmulatedMedia",
    { features: [{ name: "prefers-color-scheme", value: "light" }] },
    sid,
  );
  await cdp.send(
    "Page.addScriptToEvaluateOnNewDocument",
    { source: `${mockIpcSource("darwin")}\n${DRIVER_SOURCE}` },
    sid,
  );
  await cdp.send(
    "Storage.clearDataForOrigin",
    { origin: new URL(DEV_URL).origin, storageTypes: "local_storage" },
    sid,
  );
  await cdp.send("Page.navigate", { url: DEV_URL }, sid);
  await waitFor(cdp, sid, "#root > div");

  // 记录 IPC 调用（用于断言 index.rebuild 的确认框与命令执行）。
  await evaluate(
    cdp,
    sid,
    `(() => {
      const orig = window.__TAURI_INTERNALS__.invoke;
      window.__invoked = [];
      window.__TAURI_INTERNALS__.invoke = (cmd, args) => {
        window.__invoked.push({ cmd, args });
        return orig(cmd, args);
      };
    })()`,
  );

  // —— 打开库 ——
  await evaluate(cdp, sid, `__vr.key("o", { meta: true })`);
  await waitFor(cdp, sid, '[role="treeitem"][aria-level="1"]');

  // 8a：无文档时导出按钮禁用
  const exportDisabledNoDoc = await evaluate(
    cdp,
    sid,
    `(() => { const b = document.querySelector('[data-chrome-export]');
      return b ? { disabled: b.disabled, label: b.getAttribute("title") } : null; })()`,
  );
  record(
    "8a",
    "顶栏导出按钮：无文档时禁用 + tooltip",
    Boolean(exportDisabledNoDoc?.disabled) && /先打开一篇文档/.test(exportDisabledNoDoc?.label ?? ""),
    JSON.stringify(exportDisabledNoDoc),
  );

  // 10：文件行修改时间
  const mtime = await evaluate(
    cdp,
    sid,
    `(() => { const row = document.querySelector('[data-file-path]');
      if (!row) return null;
      const spans = [...row.querySelectorAll("span")].map((s) => s.textContent || "");
      return spans; })()`,
  );
  record(
    "10",
    "文件行显示修改时间",
    Array.isArray(mtime) && mtime.some((t) => /^(今天|昨天|\d{2}-\d{2}|\d{4}-\d{2}-\d{2})$/.test(t)),
    JSON.stringify(mtime),
  );

  // 打开文档（注意力机制：含表格/公式/mermaid）
  await clickSelector(cdp, sid, '[data-file-path="文献/注意力机制.md"]');
  await waitFor(cdp, sid, ".cm-content");

  // 8b：有文档时导出按钮可用
  const exportEnabled = await evaluate(
    cdp,
    sid,
    `(() => { const b = document.querySelector('[data-chrome-export]');
      return b ? { disabled: b.disabled } : null; })()`,
  );
  record("8b", "顶栏导出按钮：有文档时可用", exportEnabled && exportEnabled.disabled === false, JSON.stringify(exportEnabled));

  // 1：浅色下选区可见（P0）
  // 编辑器不按指针点选（.cm-content 的中心点上可能命中文本行或滚动容器边缘），
  // 直接聚焦后走键盘 Cmd+A —— 与真实用户路径一致，且不依赖命中测试。
  await evaluate(
    cdp,
    sid,
    `(() => { const el = document.querySelector(".cm-content");
      if (el) el.focus(); return document.activeElement?.className || ""; })()`,
  );
  await cdp.send(
    "Input.dispatchKeyEvent",
    { type: "keyDown", key: "a", code: "KeyA", modifiers: 4, windowsVirtualKeyCode: 65 },
    sid,
  );
  await cdp.send("Input.dispatchKeyEvent", { type: "keyUp", key: "a", code: "KeyA", modifiers: 4 }, sid);
  await delay(120);
  const selection = await evaluate(
    cdp,
    sid,
    `(() => {
      const el = document.querySelector(".cm-selectionBackground");
      const paper = getComputedStyle(document.documentElement).getPropertyValue("--paper").trim();
      const token = getComputedStyle(document.documentElement).getPropertyValue("--selection").trim();
      if (!el) return { found: false, paper, token };
      const bg = getComputedStyle(el).backgroundColor;
      return { found: true, bg, paper, token, cls: el.className, style: el.getAttribute("style") };
    })()`,
  );
  // 选区层底色必须是半透明墨（不是纸白/全透明）
  const selVisible =
    selection.found &&
    /rgba?\(/.test(selection.bg) &&
    !/rgba\(0, 0, 0, 0\)/.test(selection.bg);
  record("1", "浅色下选中正文：选区可见", selVisible, JSON.stringify(selection));

  // 6：右栏 tab 激活指示线 = --text-secondary（不是 --ink）
  await evaluate(cdp, sid, `__vr.key("b", { meta: true, shift: true })`);
  await waitFor(cdp, sid, "#panel-tab-outline");
  await clickSelector(cdp, sid, "#panel-tab-outline");
  await delay(120);
  const tabColor = await evaluate(
    cdp,
    sid,
    `(() => {
      const t = document.querySelector('#panel-tab-outline');
      if (!t) return null;
      const cs = getComputedStyle(t);
      return { color: cs.borderBottomColor, w: cs.borderBottomWidth };
    })()`,
  );
  record(
    "6",
    "右栏 tab 激活线为 --text-secondary（非 --ink）",
    tabColor?.color === "rgb(87, 83, 76)",
    JSON.stringify(tabColor),
  );
  await evaluate(cdp, sid, `__vr.key("b", { meta: true, shift: true })`);
  await delay(120);

  // 4：侧栏选中行 + 悬停有反馈（cursor ring）
  const selRow = await evaluate(
    cdp,
    sid,
    `(() => {
      const el = document.querySelector('[data-file-path][data-selected="true"]');
      if (!el) return null;
      el.scrollIntoView({ block: "nearest" });
      const r = el.getBoundingClientRect();
      return { x: Math.round(r.left + r.width / 2), y: Math.round(r.top + r.height / 2) };
    })()`,
  );
  if (selRow) {
    await mouse(cdp, sid, selRow.x, selRow.y, "mouseMoved");
    await delay(160);
  }
  const rowHover = await evaluate(
    cdp,
    sid,
    `(() => {
      const el = document.querySelector('[data-file-path][data-selected="true"]');
      if (!el) return null;
      const cs = getComputedStyle(el);
      return { shadow: cs.boxShadow, bg: cs.backgroundColor };
    })()`,
  );
  record(
    "4",
    "侧栏选中行悬停有反馈（墨色环）",
    Boolean(rowHover) && rowHover.shadow !== "none",
    JSON.stringify(rowHover),
  );

  // 13 + 2 + 11 + 12：命令面板
  await evaluate(cdp, sid, `__vr.key("k", { meta: true })`);
  await waitFor(cdp, sid, "[data-modal]");
  await delay(200);

  const paletteText = await evaluate(
    cdp,
    sid,
    `(() => {
      const list = document.querySelector("#command-palette-list");
      return list ? list.textContent || "" : "";
    })()`,
  );
  const deadPresent = await evaluate(
    cdp,
    sid,
    `(() => ["folder.create","links.rewrite","view.state","view.addRow","export.typst","property.set"]
      .filter((id) => document.querySelector('[data-command-id="' + id + '"]')))()`,
  );
  const groupHeads = await evaluate(
    cdp,
    sid,
    `(() => [...document.querySelectorAll("#command-palette-list")].length
      ? [...document.querySelectorAll("#command-palette-list [role=presentation]")]
          .map((el) => (el.textContent || "").trim())
          .filter((t) => /^(应用|文档|文件夹|编辑器|检索|视图|导出|表格|块|链接|面板|索引|内部)/.test(t))
      : [])()`,
  );
  record(
    "11a",
    "面板分组可见 + 6 条死入口不出现",
    Array.isArray(deadPresent) &&
      deadPresent.length === 0 &&
      Array.isArray(groupHeads) &&
      groupHeads.length >= 3,
    `dead=${JSON.stringify(deadPresent)} groups=${JSON.stringify(groupHeads.slice(0, 6))}`,
  );

  const banned = ["宿主 UI", "spec §", "frontmatter", "hash 必填", "黄金样例", "GFM", ".iris/", "row_type", "块 ID", "冻结 ID"];
  const leaks = banned.filter((t) => (paletteText ?? "").includes(t));
  record("12", "命令面板文案无内核术语", leaks.length === 0, `leaks=${JSON.stringify(leaks)}`);

  const shortcutDebug = await evaluate(
    cdp,
    sid,
    `(() => {
      const row = document.querySelector('[data-command-id="app.openVault"]');
      const kbd = row?.querySelector("kbd");
      return { row: Boolean(row), kbd: kbd ? kbd.textContent : null,
               ids: [...document.querySelectorAll("#command-palette-list [data-command-id]")].slice(0, 3).map((x) => x.getAttribute("data-command-id")) };
    })()`,
  );
  const shortcutText = shortcutDebug?.kbd ?? null;
  record("13", "快捷键显示 ⌘ 写法", shortcutText === "⌘O", JSON.stringify(shortcutDebug));

  // 2：按 ↓ 后选中行有底色（--shell，而不是与纸面同色的 --raised）
  await key(cdp, sid, "ArrowDown");
  await delay(120);
  const selectedBg = await evaluate(
    cdp,
    sid,
    `(() => {
      const el = document.querySelector('#command-palette-list [data-selected="true"]');
      if (!el) return null;
      const cs = getComputedStyle(el);
      return { bg: cs.backgroundColor, shadow: cs.boxShadow };
    })()`,
  );
  record(
    "2",
    "⌘K 选中行有底色（--shell）",
    selectedBg?.bg === "rgb(230, 226, 218)",
    JSON.stringify(selectedBg),
  );

  // 3：鼠标扫过列表行有 hover 反馈（--shell）
  const itemBox = await evaluate(
    cdp,
    sid,
    `(() => {
      const el = [...document.querySelectorAll("#command-palette-list [role=option]")]
        .find((x) => x.getAttribute("data-selected") !== "true");
      if (!el) return null;
      el.scrollIntoView({ block: "nearest" });
      const r = el.getBoundingClientRect();
      return { x: Math.round(r.left + r.width / 2), y: Math.round(r.top + r.height / 2) };
    })()`,
  );
  let hoverBg = null;
  if (itemBox) {
    await mouse(cdp, sid, itemBox.x, itemBox.y, "mouseMoved");
    await delay(200);
    hoverBg = await evaluate(
      cdp,
      sid,
      `(() => {
        const el = document.elementFromPoint(${itemBox.x}, ${itemBox.y})?.closest("[role=option]");
        return el ? getComputedStyle(el).backgroundColor : null;
      })()`,
    );
  }
  record("3", "列表行 hover 有反馈（--shell）", hoverBg === "rgb(230, 226, 218)", JSON.stringify(hoverBg));

  // 11b：index.rebuild 触发确认框（mock dialog 返回 true，随后执行命令）
  await evaluate(
    cdp,
    sid,
    `(() => {
      const list = document.querySelector("#command-palette-list");
      return Boolean(list);
    })()`,
  );
  // 先展开内部组，再点 index.rebuild
  await evaluate(
    cdp,
    sid,
    `(() => { const b = [...document.querySelectorAll("[data-palette-internal-toggle]")][0];
      if (b) window.__vrPendingClick = b; })()`,
  );
  const toggleBox = await evaluate(
    cdp,
    sid,
    `(() => { const b = document.querySelector("[data-palette-internal-toggle]");
      if (!b) return null;
      b.scrollIntoView({ block: "nearest" });
      const r = b.getBoundingClientRect();
      return { x: Math.round(r.left + r.width / 2), y: Math.round(r.top + r.height / 2) }; })()`,
  );
  await delay(120);
  if (toggleBox) {
    await mouse(cdp, sid, toggleBox.x, toggleBox.y, "mouseMoved");
    await mouse(cdp, sid, toggleBox.x, toggleBox.y, "mousePressed");
    await mouse(cdp, sid, toggleBox.x, toggleBox.y, "mouseReleased");
    await delay(120);
  }
  const rebuildRow = await evaluate(
    cdp,
    sid,
    `Boolean(document.querySelector('[data-command-id="index.rebuild"]'))`,
  );
  if (rebuildRow) await clickSelector(cdp, sid, '[data-command-id="index.rebuild"]');
  await delay(400);
  const invoked = await evaluate(cdp, sid, "window.__invoked || []");
  const confirmed = invoked.some((c) => c.cmd === "plugin:dialog|message" || c.cmd === "plugin:dialog|confirm");
  const executed = invoked.some(
    (c) => c.cmd === "command_execute" && c.args?.request?.id === "index.rebuild",
  );
  record("11b", "index.rebuild 先确认后执行", confirmed && executed, `row=${rebuildRow} confirm=${confirmed} executed=${executed} invoked=${JSON.stringify(invoked.map((c) => c.cmd))}`);

  // 关闭面板
  await evaluate(cdp, sid, `__vr.key("Escape")`);
  await delay(200);

  // 5：筛选框键盘焦点环
  await evaluate(
    cdp,
    sid,
    `(() => { const row = document.querySelector('[data-file-path]');
      if (row) window.__vrPendingClick = row; })()`,
  );
  await clickSelector(cdp, sid, '[data-file-path]');
  // :focus-visible 的浏览器启发式：先有一次键盘交互，再聚焦——与键盘用户路径一致
  // （从树行按 Tab 会经过一长串工具栏按钮，逐个 tab 更脆；这里只验证「键盘聚焦时环可见」）。
  await key(cdp, sid, "Tab");
  const filterFocus = await evaluate(
    cdp,
    sid,
    `(() => {
      const el = document.querySelector('input[aria-label="筛选笔记"]');
      if (!el) return null;
      el.focus();
      const s = getComputedStyle(el);
      return { outline: s.outlineStyle, width: s.outlineWidth, color: s.outlineColor,
               focusVisible: el.matches(":focus-visible") };
    })()`,
  );
  record(
    "5",
    "筛选框键盘焦点环可见",
    Boolean(filterFocus) && filterFocus.focusVisible && filterFocus.outline !== "none" && filterFocus.width !== "0px",
    JSON.stringify(filterFocus),
  );

  // 9：⌘K → 新建视图（未选文件夹）→ 弹落点选择
  await evaluate(cdp, sid, `__vr.key("k", { meta: true })`);
  await waitFor(cdp, sid, "[data-modal]");
  await delay(150);
  await evaluate(
    cdp,
    sid,
    `(() => { const input = document.querySelector("[data-modal] input");
      if (input) input.focus(); })()`,
  );
  await cdp.send("Input.insertText", { text: "新建视图" }, sid);
  await delay(200);
  await key(cdp, sid, "Enter");
  await delay(400);
  const viewDialog = await evaluate(
    cdp,
    sid,
    `(() => {
      const h = [...document.querySelectorAll("h2")].find((x) => (x.textContent || "").includes("选择视图落点"));
      const input = document.querySelector('input[aria-label="文件夹（相对库根）"]');
      return { title: Boolean(h), input: Boolean(input) };
    })()`,
  );
  record("9", "新建视图无落点时弹选择弹窗", viewDialog.title && viewDialog.input, JSON.stringify(viewDialog));
  await evaluate(cdp, sid, `__vr.key("Escape")`);
  await delay(200);

  // 14：callout 已知类型不挂原名
  // 先确保模态（视图落点弹窗）已完全卸载，否则文件行会被遮罩挡住。
  await evaluate(
    cdp,
    sid,
    `(() => { const btn = [...document.querySelectorAll("[data-modal] button")]
        .find((b) => (b.textContent || "").trim() === "取消");
      if (btn) btn.click(); })()`,
  );
  await delay(300);
  await clickSelector(cdp, sid, '[data-file-path="文献/S4渲染.md"]');
  await delay(400);
  const callout = await evaluate(
    cdp,
    sid,
    `(() => {
      const wrap = document.querySelector('[data-longform="callout"] .cm-callout-tagwrap')
        || document.querySelector(".cm-callout-tagwrap");
      if (!wrap) return null;
      return { text: (wrap.textContent || "").trim(), types: wrap.querySelectorAll(".cm-callout-type").length };
    })()`,
  );
  record(
    "14",
    "callout 不再渲染原始类型关键字",
    Boolean(callout) && callout.types === 0,
    JSON.stringify(callout),
  );

  // 15：导出墨色 = 浅色 --ink（静态对拍由规则 1c 承担，这里复核运行时值）
  const ink = await evaluate(
    cdp,
    sid,
    `getComputedStyle(document.documentElement).getPropertyValue("--ink").trim()`,
  );
  record("15", "导出墨色与浅色 --ink 一致（规则 1c）", ink === "#1b1a18", `--ink=${ink}`);

  // —— 写证据 ——
  const passed = results.filter((r) => r.pass).length;
  const lines = [
    "# v0.10.2 §8.2 手工验收（机械执行）",
    "",
    `> 生成：${new Date().toISOString()} · 环境：headless Chrome + mock IPC + 1200×800@2 · 浅色`,
    `> 脚本：scripts/manual-acceptance-v0.10.2.mjs（CDP 真实指针 / 键盘 + 计算样式断言）`,
    `> 结果：${passed}/${results.length} 通过`,
    "",
    "| 项 | 验收内容 | 结果 | 证据 |",
    "|---|---|---|---|",
    ...results.map(
      (r) => `| ${r.id} | ${r.name} | ${r.pass ? "PASS" : "FAIL"} | \`${(r.detail ?? "").replace(/\|/g, "\\|")}\` |`,
    ),
    "",
    "## 未覆盖项（需真人 + 基线机）",
    "",
    "- 第 7 项（表格选中单元格可见）：需交互选中表格单元格；`.cm-table td.cm-table-sel` 已改为 `var(--shell)`，且规则 22 的白名单会拦住回退——本轮以门禁 + 代码审阅代替点选。",
    `- 第 15 项基线重拍：见 ${join(dirname(OUT), "visual-baseline.txt")}`,
  ];
  mkdirSync(dirname(OUT), { recursive: true });
  writeFileSync(OUT, lines.join("\n") + "\n");
  console.log(`\n证据已写入 ${OUT}（${passed}/${results.length}）`);
  // 脚本必须显式退出：Chrome 子进程 / CDP WebSocket / vite 都会保持事件循环，
  // 只设 exitCode 会让进程挂着不退（首轮实测：验收已通过，但 shell 一直等）。
  runCleanups();
  process.exit(passed === results.length ? 0 : 1);
}

main().catch((e) => {
  console.error(e);
  runCleanups();
  process.exit(1);
});

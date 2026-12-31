#!/usr/bin/env node
// 视觉回归：headless Chrome + mock Tauri IPC，按状态清单截图并与基线逐像素对拍。
//
// 用法：
//   node scripts/visual-regression.mjs --update          # 重写基线（改动视觉后执行）
//   node scripts/visual-regression.mjs                   # 与基线对拍，超阈值即失败
//   node scripts/visual-regression.mjs --only 03-editor  # 只跑一个状态
//   node scripts/visual-regression.mjs --threshold 0.002 # 允许 0.2% 像素变化
//
// 零新增依赖：PNG 解码用 node:zlib，CDP 走 Node 内置 WebSocket。
// v0.9.1 更正过期注释：本脚本自 v0.5.1 起**已进 gates.sh**（发布层的「视觉回归」一步），
// 原注释「不进 gates.sh」是错的。CI 不跑它——基线由单台开发机拍摄（字体 + 光栅化器
// 跨机器不可比），在 macos-latest 上结构性必红（实测 60/60 DIFF），故只在基线机本地
// 随发布门执行；SKIP 口径（平台无基线 → exit 77）不变。
//
// 平台维度（v0.6.2）：像素由「字体 + 光栅化器」决定，跨平台不可比——macOS 的
// SF Pro/苹方 + CoreText 与 Windows 的 Segoe UI/微软雅黑 + DirectWrite 出的像素不同，
// 所以基线按平台分目录，mock IPC 的 platform 随之切换（让该平台基线拍到的是该平台的
// 前端分支）：
//   darwin → docs/design/visual-baseline/（既有，零改动）
//   其他   → docs/design/visual-baseline-<process.platform>/（如 win32）
// 该平台基线目录不存在时显式 SKIP（exit 77），不伪装成 FAIL；生成方式是在该平台上
// 设 CHROME_PATH 后跑一次 --update。基线是长期资产，不是里程碑证据目录。
// 额外 Chrome 参数走 VR_CHROME_ARGS（逃生舱）：某些 Chromium 安装位置沙箱访问不到可执行
// 文件（"Sandbox cannot access executable … 拒绝访问"），需要 --no-sandbox 才能起 headless。

import { spawn } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

import { mockIpcSource } from "./visual-regression/mock-ipc.mjs";
import { decodePng, diffPng } from "./visual-regression/png.mjs";
import { DRIVER_SOURCE, STATES, VIEWPORTS as DEFAULT_VIEWPORTS } from "./visual-regression/states.mjs";
import { Cdp, parseCdpTimeoutMs } from "./visual-regression/cdp.mjs";
import { explainFrame, parseTokensCss, summarizeFrame } from "./visual-regression/explain.mjs";

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const PLATFORM = process.platform;
const MOCK_PLATFORM =
  PLATFORM === "win32" ? "windows-x86_64" : PLATFORM === "darwin" ? "darwin" : `${PLATFORM}-x86_64`;
/*
 * v0.9.0 S9：两个逃生舱，供「不改基线的评审拍摄」用——
 *   VR_BASELINE_DIR  把输出/对拍目录换到别处（评审档位不该污染长期基线资产）
 *   VR_VIEWPORTS     覆盖视口档位，形如 `name:1440x900x2,other:1024x768x2`
 * 视觉基线只覆盖 1200×800 与 800×560 两档；1440 / 1024 两档此前**从未**被看过，
 * v0.9.0 的人工复核就用这两个逃生舱拍到临时目录里。
 */
const BASELINE_DIR = process.env.VR_BASELINE_DIR
  ? resolve(process.env.VR_BASELINE_DIR)
  : PLATFORM === "darwin"
    ? join(ROOT, "docs/design/visual-baseline")
    : join(ROOT, `docs/design/visual-baseline-${PLATFORM}`);
const VIEWPORTS = process.env.VR_VIEWPORTS
  ? process.env.VR_VIEWPORTS.split(",")
      .map((spec) => {
        const [name, geo] = spec.split(":");
        const [width, height, deviceScaleFactor] = geo.split("x").map(Number);
        if (!name || !width || !height) throw new Error(`VR_VIEWPORTS 格式错误：${spec}`);
        return { name, width, height, deviceScaleFactor: deviceScaleFactor || 2 };
      })
  : DEFAULT_VIEWPORTS;

const DEV_PORT = 5173;
const DEV_URL = `http://localhost:${DEV_PORT}/`;

/*
 * v0.12.18 B7a（debt C42）：CDP 调用统一超时。2026-12-17 01:33 发布门跑视觉步骤时
 * 静默挂起 6 小时（128/154 捕获完成、medium 视口未跑完、无任何输出）——`waitFor` 的
 * 15s 死线依赖 `evaluate` 返回，若 CDP 响应永不回来（renderer 卡死 / Target 创建无响应）
 * 死线永不检查。单条 CDP 调用 30s 无响应即 reject（`VR_CDP_TIMEOUT_MS` 可调），按 ERROR
 * 记入汇总并走既有的「重试一次」；汇总后强制 `process.exit`，残留句柄不再挂住进程。
 */
const CDP_TIMEOUT_MS = parseCdpTimeoutMs(process.env.VR_CDP_TIMEOUT_MS);

const args = process.argv.slice(2);
const flag = (name) => args.includes(name);
const opt = (name, fallback) => {
  const i = args.indexOf(name);
  return i >= 0 && i + 1 < args.length ? args[i + 1] : fallback;
};

const UPDATE = flag("--update");
const ONLY = opt("--only", null);
const THRESHOLD = Number(opt("--threshold", "0.001"));
const KEEP = flag("--keep");
// v0.13.1 / M6-4：差异归因。--explain 对所有帧强制归因（默认只对超阈值帧）；
// --report 指定报告路径（默认 target/vr-report.json，不跟踪）。
const EXPLAIN = flag("--explain");
const REPORT_PATH = resolve(opt("--report", join(ROOT, "target/vr-report.json")));
const TOKENS_CSS_PATH = join(ROOT, "src/design/tokens.css");

// VR_CHROME_ARGS：追加给 headless Chrome 的参数（空格分隔）。默认空，macOS 行为不变。
const EXTRA_CHROME_ARGS = (process.env.VR_CHROME_ARGS ?? "").split(/\s+/).filter(Boolean);

const CHROME_CANDIDATES = [
  process.env.CHROME_PATH,
  "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
  "/Applications/Chromium.app/Contents/MacOS/Chromium",
  "/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge",
  "/usr/bin/google-chrome",
  "/usr/bin/chromium",
].filter(Boolean);

function findChrome() {
  for (const p of CHROME_CANDIDATES) if (existsSync(p)) return p;
  throw new Error(
    `找不到 Chrome/Chromium。设置 CHROME_PATH 或安装 Chrome。已尝试：\n  ${CHROME_CANDIDATES.join("\n  ")}`,
  );
}

const delay = (ms) => new Promise((r) => setTimeout(r, ms));

async function portOpen(port) {
  try {
    const res = await fetch(`http://localhost:${port}/`, { method: "GET" });
    return res.ok;
  } catch {
    return false;
  }
}

/** 起 vite dev（端口已占用则复用）。返回 stop 函数。 */
/*
 * v0.6.1：进程泄漏的两条根因
 *   a) `npx vite` 的包装进程：`child.kill()` 杀不到真正的 vite（见 startVite 注释）；
 *   b) runner 被外部杀掉（超时 / Ctrl-C / 后台任务被杀）时 `finally` 不执行，
 *      于是 dev server 与 headless Chrome 全部残留（实测发现一个存活 17 小时的 Chrome）。
 * 对策：独立进程组 + 杀整组；并在 SIGINT/SIGTERM/exit 上跑清理。
 */
const cleanups = [];

function registerCleanup(fn) {
  cleanups.push(fn);
}

/** 杀整个进程组（detached 才有组）；已退出则忽略。 */
function killGroup(child) {
  if (!child || child.exitCode !== null) return;
  try {
    process.kill(-child.pid, "SIGTERM");
  } catch {
    try {
      child.kill("SIGTERM");
    } catch {
      /* 已退出 */
    }
  }
}

function runCleanups() {
  while (cleanups.length > 0) {
    try {
      cleanups.pop()();
    } catch {
      /* 清理失败不阻断退出 */
    }
  }
}

process.on("SIGINT", () => {
  runCleanups();
  process.exit(130);
});
process.on("SIGTERM", () => {
  runCleanups();
  process.exit(143);
});
process.on("exit", runCleanups);

async function startVite() {
  if (await portOpen(DEV_PORT)) {
    console.log(`[vr] 复用已在运行的 dev server：${DEV_URL}`);
    return async () => {};
  }
  console.log("[vr] 启动 vite dev…");
  /*
   * v0.6.1 修：**不能**用 `npx vite`——`child.kill()` 只杀 npx 包装进程，真正的
   * `node vite.js` 孙子进程被 reparent 后存活，5173 一直被占（用户 `npx tauri dev`
   * 因此报「Port 5173 is already in use」）。直接 spawn node + vite 的 bin，
   * 并用 `detached` 独立进程组，停止时杀整组。
   */
  const child = spawn(
    process.execPath,
    [join(ROOT, "node_modules/vite/bin/vite.js"), "--port", String(DEV_PORT), "--strictPort"],
    { cwd: ROOT, stdio: ["ignore", "pipe", "pipe"], detached: true },
  );
  registerCleanup(() => killGroup(child));
  let log = "";
  child.stdout.on("data", (d) => (log += d.toString()));
  child.stderr.on("data", (d) => (log += d.toString()));
  for (let i = 0; i < 100; i += 1) {
    if (await portOpen(DEV_PORT)) {
      console.log("[vr] vite 就绪");
      return async () => {
        killGroup(child);
        await delay(200);
      };
    }
    if (child.exitCode !== null) throw new Error(`vite 退出：\n${log}`);
    await delay(100);
  }
  child.kill("SIGTERM");
  throw new Error(`vite 60s 内未就绪：\n${log}`);
}

/** 起 headless Chrome 并返回 CDP 浏览器 ws endpoint + stop 函数。 */
async function startChrome() {
  const bin = findChrome();
  const profile = join(tmpdir(), `iris-vr-${Date.now()}`);
  const child = spawn(
    bin,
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
      ...EXTRA_CHROME_ARGS,
      "about:blank",
    ],
    // v0.6.1：detached + 杀进程组——Chrome 的 renderer 子进程不会被 child.kill() 带走
    { stdio: ["ignore", "pipe", "pipe"], detached: true },
  );
  registerCleanup(() => killGroup(child));
  const wsUrl = await new Promise((resolvePromise, rejectPromise) => {
    let buf = "";
    const timer = setTimeout(() => rejectPromise(new Error("Chrome 15s 内未给出 DevTools 端点")), 15000);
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
  return {
    wsUrl,
    stop: async () => {
      // v0.6.1：杀进程组——renderer 子进程不被 child.kill() 带走
      killGroup(child);
      await delay(200);
      if (!KEEP) rmSync(profile, { recursive: true, force: true });
    },
  };
}

async function evaluate(cdp, sessionId, expression) {
  const res = await cdp.send(
    "Runtime.evaluate",
    { expression, returnByValue: true, awaitPromise: true },
    sessionId,
  );
  if (res.exceptionDetails) {
    const d = res.exceptionDetails;
    throw new Error(`页面内求值失败：${d.exception?.description ?? d.text}`);
  }
  return res.result.value;
}

/**
 * v0.9.0 S9：把 `__vr.click()` 登记的目标变成**真实指针点击**。
 *
 * 此前 driver 直接 `el.click()`：合成事件不走命中测试，也不触发 :hover / :active /
 * :focus-visible，于是「死控件」（点了没反应）、被遮挡的元素、`pointer-events: none`
 * 的元素在截图里与正常控件一模一样——v0.9.0 的根行 caret 与视图区入口就是靠人工点
 * 才发现的，门禁与全部基线对此完全无感。
 *
 * 现在经 CDP `Input.dispatchMouseEvent` 派发 mouseMoved → mousePressed →
 * mouseReleased，由浏览器自己做命中测试；**遮挡断言 fail-closed**：目标中心点上
 * `elementFromPoint` 命中的是别的元素时直接报错，而不是静默点了个寂寞。
 */
async function dispatchPendingClick(cdp, sessionId, stateName) {
  const info = await evaluate(
    cdp,
    sessionId,
    `(async () => {
      const el = window.__vrPendingClick;
      window.__vrPendingClick = null;
      if (!el) return null;
      if (!el.isConnected) return { error: "点击目标已从 DOM 卸载" };
      el.scrollIntoView({ block: "nearest", inline: "nearest" });
      await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
      const box = el.getBoundingClientRect();
      const x = Math.round(box.left + box.width / 2);
      const y = Math.round(box.top + box.height / 2);
      const describe = (n) =>
        "<" + n.tagName.toLowerCase() + ">" + (n.className?.toString?.() || "");
      const hit = document.elementFromPoint(x, y);
      if (!hit) {
        return { error: "点击坐标 (" + x + "," + y + ") 上没有任何元素（目标在视口外？）", x, y };
      }
      if (hit !== el && !el.contains(hit)) {
        return {
          error: "点击目标被遮挡：(" + x + "," + y + ") 命中 " + describe(hit) +
            "，而不是目标 " + describe(el),
          x,
          y,
        };
      }
      return { x, y };
    })()`,
  );
  if (!info) return;
  if (info.error) throw new Error(`视觉回归 [${stateName}]：${info.error}`);
  const at = { x: info.x, y: info.y };
  await cdp.send("Input.dispatchMouseEvent", { type: "mouseMoved", x: at.x, y: at.y, buttons: 0 }, sessionId);
  await cdp.send(
    "Input.dispatchMouseEvent",
    { type: "mousePressed", x: at.x, y: at.y, button: "left", buttons: 1, clickCount: 1 },
    sessionId,
  );
  await cdp.send(
    "Input.dispatchMouseEvent",
    { type: "mouseReleased", x: at.x, y: at.y, button: "left", buttons: 0, clickCount: 1 },
    sessionId,
  );
}

async function waitFor(cdp, sessionId, selector, timeoutMs = 15000) {
  const expr = `document.querySelector(${JSON.stringify(selector)}) !== null`;
  const deadline = Date.now() + timeoutMs;
  while (Date.now() < deadline) {
    if (await evaluate(cdp, sessionId, expr)) return;
    await delay(100);
  }
  throw new Error(`等待选择器超时（${timeoutMs}ms）：${selector}`);
}

/** 等某个选择器**消失**（v0.9.0 S9）：浮层卸载、命令面板关闭这类「负向就绪」判据。 */
async function waitGone(cdp, sessionId, selector, timeoutMs = 15000) {
  const expr = `document.querySelector(${JSON.stringify(selector)}) === null`;
  const deadline = Date.now() + timeoutMs;
  while (Date.now() < deadline) {
    if (await evaluate(cdp, sessionId, expr)) return;
    await delay(100);
  }
  throw new Error(`等待选择器消失超时（${timeoutMs}ms）：${selector}`);
}

/** 跑一个状态，返回 PNG Buffer。 */
async function captureState(cdp, state, viewport, theme = "light", onShot = null) {
  const { targetId } = await cdp.send("Target.createTarget", { url: "about:blank" });
  let sessionId;
  try {
    ({ sessionId } = await cdp.send("Target.attachToTarget", { targetId, flatten: true }));
  } catch (err) {
    // v0.12.18 B7a：attach 失败（含超时）也要回收 target，否则泄漏的 target 让后续状态越来越慢。
    try {
      await cdp.send("Target.closeTarget", { targetId });
    } catch {
      /* 已关闭 / 连接已断：忽略 */
    }
    throw err;
  }
  const pageErrors = [];
  cdp.on(sessionId, "Runtime.exceptionThrown", (p) => {
    pageErrors.push(p.exceptionDetails?.exception?.description ?? p.exceptionDetails?.text ?? "unknown");
  });
  try {
    await cdp.send("Page.enable", {}, sessionId);
    await cdp.send("Runtime.enable", {}, sessionId);
    await cdp.send(
      "Emulation.setDeviceMetricsOverride",
      {
        width: viewport.width,
        height: viewport.height,
        deviceScaleFactor: viewport.deviceScaleFactor,
        mobile: false,
      },
      sessionId,
    );
    /*
     * v0.6.0 S7：主题维度。**不**用 localStorage 预置，而是直接仿真系统的
     * `prefers-color-scheme`——这样连「system 跟随系统」这条路径本身也被验证
     * （appearance.ts 的 resolveTheme + index.html 的首帧脚本），而不只是「存了深色」。
     * 未预置 localStorage ⇒ loadAppearance 返回默认 theme="system" ⇒ 跟随仿真值。
     */
    await cdp.send(
      "Emulation.setEmulatedMedia",
      { features: [{ name: "prefers-color-scheme", value: theme }] },
      sessionId,
    );
    await cdp.send(
      "Page.addScriptToEvaluateOnNewDocument",
      { source: `${mockIpcSource(MOCK_PLATFORM)}\n${DRIVER_SOURCE}` },
      sessionId,
    );
    /*
     * v0.9.0 S9：**每个状态开拍前清空 localStorage**。
     * `Target.createTarget` 复用同一个 browser context，应用级偏好（主题 / 正文字号 /
     * 栏宽 / 章节编号）跨状态共享。`34-heading-numbering-on` 的 light 跑把开关打开并
     * 写盘后，dark 跑再点一次会把它**关掉**——既有 dark 基线拍的其实是「编号关闭」，
     * 而文件名写着 -on。v0.9.0 把该动作的判据从盲等改成
     * `aria-checked="true"` 后，这条污染第一次以「超时」的形式暴露出来
     * （fail-closed 生效）。基线代表的是「默认偏好下的呈现」，故开拍前清空。
     */
    await cdp.send(
      "Storage.clearDataForOrigin",
      { origin: new URL(DEV_URL).origin, storageTypes: "local_storage" },
      sessionId,
    );
    /*
     * 可选状态种子（v0.16.0）：清空之后、导航之前注入 localStorage。
     * 页面脚本在目标文档创建时执行，此时 origin 已就绪；每个状态独立 target，互不影响。
     * 例：扉页最近打开态需要预置 iris.recentVaults，并关闭自动开库以免跳进工作台。
     */
    if (state.storage) {
      const payload = JSON.stringify(state.storage);
      await cdp.send(
        "Page.addScriptToEvaluateOnNewDocument",
        {
          source: `(() => { try { const entries = ${payload}; for (const [key, value] of Object.entries(entries)) localStorage.setItem(key, value); } catch {} })();`,
        },
        sessionId,
      );
    }
    const url = state.mode ? `${DEV_URL}?vr=${encodeURIComponent(state.mode)}` : DEV_URL;
    await cdp.send("Page.navigate", { url }, sessionId);
    await waitFor(cdp, sessionId, state.ready);

    for (const action of state.actions) {
      // js 可缺省：`{ wait }` / `{ ready }` 形态（否则 evaluate(undefined) 会被
      // CDP 以 Invalid parameters 拒绝）
      if (action.js !== undefined) await evaluate(cdp, sessionId, action.js);
      // `__vr.click()` 只登记目标；真实指针在这里派发（见 dispatchPendingClick）。
      await dispatchPendingClick(cdp, sessionId, state.name);
      // input 走真实输入通道（CDP Input.insertText），比合成事件更贴近 CM6 的
      // beforeinput/input 观察路径；用于触发补全弹窗等依赖真实输入的状态。
      if (action.input) {
        await cdp.send("Input.insertText", { text: action.input }, sessionId);
      }
      // hover 走真实指针（CDP Input.dispatchMouseEvent）：CSS :hover 无法用合成
      // 事件触发，而「选中行悬停反馈」「dbItem 悬停顶掉选中态」这类缺陷只有
      // 真实 hover 才能在截图里复现。
      if (action.hover) {
        const rect = await evaluate(
          cdp,
          sessionId,
          `(() => {
            const el = document.querySelector(${JSON.stringify(action.hover)});
            if (!el) return null;
            const r = el.getBoundingClientRect();
            return { x: Math.round(r.left + r.width / 2), y: Math.round(r.top + r.height / 2) };
          })()`,
        );
        if (!rect) throw new Error(`hover 目标不存在：${action.hover}`);
        await cdp.send(
          "Input.dispatchMouseEvent",
          { type: "mouseMoved", x: rect.x, y: rect.y, buttons: 0 },
          sessionId,
        );
      }
      // 就绪判据：`ready`（出现）/ `gone`（消失）；两者都没有才退化为盲等 `wait`。
      // 显式写了 `wait` 时，它在判据满足**之后**再跑（留出稳定时间）。
      if (action.ready) await waitFor(cdp, sessionId, action.ready);
      if (action.gone) await waitGone(cdp, sessionId, action.gone);
      if (!action.ready && !action.gone) await delay(action.wait ?? 350);
      else if (action.wait !== undefined) await delay(action.wait);
    }
    /*
     * 末态稳定（全局，不靠各状态自己写）：
     * 1. 先等 400ms 让 CM6 把装饰建出来——MathWidget 的 toDOM **不设初始内容**，
     *    pending 态是空元素，装饰未建时「pending 数为 0」是假阴性；
     * 2. 要求 pending 数**连续三次**为 0（间隔 150ms）才算稳定，单次为 0 可能只是
     *    装饰还没建出来；
     * 3. 等字体就绪——KaTeX 字体未到位时公式先用回退字形渲染，字形换入后高度与
     *    字形都变；
     * 4. 再两帧。
     * 缺这一步会让含公式的状态随机失败（实测 07-panel-properties 截到空白公式）。
     */
    await evaluate(
      cdp,
      sessionId,
      `(async () => {
        const raf2 = () => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
        await new Promise((r) => setTimeout(r, 400));
        // 图题注等异步加载的图片必须先落位：否则滚动定位后再布局位移 → 截图错位
        await Promise.all(
          [...document.images].map((img) =>
            img.complete
              ? Promise.resolve()
              : new Promise((r) => {
                  img.addEventListener("load", r, { once: true });
                  img.addEventListener("error", r, { once: true });
                  setTimeout(r, 3000);
                }),
          ),
        );
        let stable = 0;
        const deadline = Date.now() + 10000;
        while (Date.now() < deadline && stable < 3) {
          const pending = document.querySelectorAll('[data-longform-state="pending"]').length;
          stable = pending === 0 ? stable + 1 : 0;
          await new Promise((r) => setTimeout(r, 150));
        }
        if (document.fonts && document.fonts.ready) await document.fonts.ready;
        // 收尾所有 CSS animation / transition：截图若落在动画中间相位，像素必然不可复现。
        // infinite 迭代（如 caret blink）的 finish() 会抛 InvalidStateError，逐个 try/catch。
        for (const a of document.getAnimations()) {
          try { a.finish(); } catch { /* infinite / 未就绪：忽略 */ }
        }
        await raf2();
      })()`,
    );
    /*
     * toast 是瞬态的（2.5s 停留 + 120ms 淡出）：截图落在淡出窗口里会截到半透明
     * toast，落在停留期会截到全不透明——同一状态两种结果。稳态是「无 toast」，
     * 所以默认等它消失；需要 toast 的状态声明 keepToast（见 20-toast）。
     */
    if (!state.keepToast) {
      await evaluate(
        cdp,
        sessionId,
        `(async () => {
          const deadline = Date.now() + 6000;
          while (Date.now() < deadline && document.querySelector("[data-toast]")) {
            await new Promise((r) => setTimeout(r, 100));
          }
        })()`,
      );
    }
    // 浮层进入动画 160ms + 末态落定
    await delay(500);

    /*
     * v0.12.12 B5-G15：截图必须拿到「动作完成后的当前帧」。hover（CDP mouseMoved）之后
     * 若页面已无动画/无新帧调度，headless Chrome 可能仍用上一帧合成结果：实测
     * 19-hover-selected-view 的 large/medium 会截到旧帧里上一处鼠标位置的 row hover
     * （DOM 探测显示 :hover 已在 dbItem 上、像素却是旧帧的 知识图谱 行）。强制两帧
     * rAF 让被丢弃的旧 hover 帧先提交，截图即与当前 DOM/样式一致（3/3 0.000%）。
     */
    await evaluate(
      cdp,
      sessionId,
      `new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)))`,
    );
    const shot = await cdp.send(
      "Page.captureScreenshot",
      { format: "png", captureBeyondViewport: false },
      sessionId,
    );
    const png = Buffer.from(shot.data, "base64");
    // v0.13.1 / M6-4：归因必须在页面关闭前做（explainFrame 要同会话的 DOM / CSS）。
    // onShot 拿到截图字节，返回调用方需要的附加结果（如差异报告）。
    const shotResult = onShot ? await onShot(png, sessionId) : null;
    return { png, pageErrors, sessionId, shotResult };
  } finally {
    // v0.12.18 B7a：关闭失败（超时 / 连接已断）不得掩盖原始错误。
    try {
      await cdp.send("Target.closeTarget", { targetId });
    } catch {
      /* 忽略 */
    }
  }
}

async function main() {
  // 该平台还没有基线：显式 SKIP（exit 77，gates 记 SKIP 不记 FAIL）。放在最前面，
  // 免得为此白起一次 vite + headless Chrome。
  if (!UPDATE && !existsSync(BASELINE_DIR)) {
    console.log(`[vr] 平台 ${PLATFORM} 尚无基线：${BASELINE_DIR}`);
    console.log(
      "[vr] SKIP（exit 77）：在该平台上设 CHROME_PATH 后跑一次 `node scripts/visual-regression.mjs --update` 生成",
    );
    process.exitCode = 77;
    return;
  }

  const states = ONLY ? STATES.filter((s) => s.name === ONLY) : STATES;
  if (states.length === 0) {
    throw new Error(`--only ${ONLY} 未匹配任何状态。可选：${STATES.map((s) => s.name).join(", ")}`);
  }

  mkdirSync(BASELINE_DIR, { recursive: true });
  const stopVite = await startVite();
  const chrome = await startChrome();
  const cdp = new Cdp(chrome.wsUrl, CDP_TIMEOUT_MS);
  const failures = [];
  const summary = [];
  const reports = [];
  let tokens = { light: new Map(), dark: new Map() };
  try {
    tokens = parseTokensCss(readFileSync(TOKENS_CSS_PATH, "utf8"));
  } catch (err) {
    console.log(`[vr] tokens.css 读取失败：${err.message}`);
  }

  try {
    for (const viewport of VIEWPORTS) {
      for (const state of states) {
        // 状态可声明只跑特定视口（例：≤880px 右栏按 spec §3.5 自动收起，面板三 tab
        // 在窄屏不可达，由 15-narrow-panel-blocked 单独覆盖）。
        if (state.viewports && !state.viewports.includes(viewport.name)) continue;
        // v0.6.0 S7：主题维度。缺省只跑 light（保持既有 light 基线文件名不变）；
        // 声明了 themes 的状态额外跑 dark——深色此前从未被视觉验证过。
        for (const theme of state.themes ?? ["light"]) {
          const suffix = theme === "light" ? "" : `.${theme}`;
          const file = `${state.name}.${viewport.name}${suffix}.png`;
          const basePath = join(BASELINE_DIR, file);
          const label = `${state.name} @ ${viewport.name}${theme === "light" ? "" : `/${theme}`}`;
        /*
         * v0.10.2：捕获失败（页面在 15s 内未挂载 / 求值异常）**重试一次**。
         * 发布门里 cargo test / Tauri 构建刚跑完，机器负载高时首屏挂载偶尔超过
         * 15s（实测 02-vault@wide 一次，随后同状态通过）。只对 ERROR 重试——
         * 像素 DIFF 永不重试，否则等于用重试掩盖真实回归。
         */
        let captured;
        let captureError = null;
        // v0.13.1 / M6-4：差异计算与三层归因都在 captureState 的 onShot 里做——页面还活着，
        // 归因要用同一会话的 DOM / CSS。onShot 只返回数据，不写 failures（失败口径仍在外层）。
        const onShot = UPDATE
          ? null
          : async (png, sessionId) => {
              const actual = decodePng(png);
              if (!existsSync(basePath)) return { missing: true };
              const expected = decodePng(readFileSync(basePath));
              const d = diffPng(actual, expected);
              if (!d.comparable) return { size: true, expected, actual };
              let report = null;
              if (d.bbox && (d.ratio > THRESHOLD || EXPLAIN)) {
                report = await explainFrame({
                  cdp,
                  sessionId,
                  bbox: d.bbox,
                  deviceScaleFactor: viewport.deviceScaleFactor,
                  theme,
                  tokens,
                  evaluate,
                }).catch((err) => ({
                  conclusion: "unexplained",
                  reasons: [`归因失败：${err.message}`],
                  candidates: [],
                  tokens: [],
                  stable: null,
                }));
              }
              return { d, report };
            };
        for (let attempt = 0; attempt < 2; attempt += 1) {
          try {
            captured = await captureState(cdp, state, viewport, theme, onShot);
            captureError = null;
            break;
          } catch (err) {
            captureError = err;
            if (attempt === 0) await delay(500);
          }
        }
        if (captureError) {
          failures.push(`${label}：捕获失败 —— ${captureError.message}`);
          summary.push({ label, status: "ERROR", detail: captureError.message });
          console.log(`✗ ${label}：${captureError.message}`);
          continue;
        }
        if (captured.pageErrors.length > 0) {
          console.log(`  [page error] ${label}：${captured.pageErrors.slice(0, 3).join(" | ")}`);
        }

        if (UPDATE) {
          writeFileSync(basePath, captured.png);
          summary.push({ label, status: "UPDATED" });
          console.log(`✓ ${label} → 基线已写`);
          continue;
        }

        const shot = captured.shotResult;
        if (!shot || shot.missing) {
          failures.push(`${label}：基线缺失（先跑 --update）`);
          summary.push({ label, status: "MISSING" });
          console.log(`✗ ${label}：基线缺失`);
          continue;
        }
        if (shot.size) {
          failures.push(
            `${label}：尺寸不可比（基线 ${shot.expected.width}×${shot.expected.height}，实际 ${shot.actual.width}×${shot.actual.height}）`,
          );
          summary.push({ label, status: "SIZE" });
          console.log(`✗ ${label}：尺寸不可比`);
          continue;
        }

        const d = shot.d;
        const pct = (d.ratio * 100).toFixed(3);
        if (d.ratio > THRESHOLD) {
          const diffPath = join(BASELINE_DIR, `${state.name}.${viewport.name}${suffix}.actual.png`);
          writeFileSync(diffPath, captured.png);
          failures.push(`${label}：${pct}% 像素变化（阈值 ${(THRESHOLD * 100).toFixed(3)}%），实际图已落 ${diffPath}`);
          summary.push({ label, status: "DIFF", detail: pct });
          console.log(`✗ ${label}：${pct}% 变化`);
        } else {
          summary.push({ label, status: "OK", detail: pct });
          console.log(`✓ ${label}：${pct}% 变化`);
        }
        // v0.13.1 / M6-4：超阈值帧（或 --explain 全部帧）的三层归因结果写进报告。
        if (shot.report) {
          reports.push({
            state: state.name,
            viewport: viewport.name,
            theme,
            label,
            ratio: pct,
            bbox: d.bbox,
            ...shot.report,
          });
          console.log(`  ↳ ${summarizeFrame(label, shot.report)}`);
        }
        } // for theme
      }
    }
  } finally {
    cdp.close();
    await chrome.stop();
    await stopVite();
  }

  // v0.13.1 / M6-4：报告落盘（不跟踪；--report 可改路径）。
  try {
    mkdirSync(dirname(REPORT_PATH), { recursive: true });
    writeFileSync(
      REPORT_PATH,
      JSON.stringify({ generatedAt: new Date().toISOString(), threshold: THRESHOLD, frames: reports }, null, 2),
    );
    console.log(`\n[vr] 差异报告：${REPORT_PATH}（${reports.length} 帧归因）`);
  } catch (err) {
    console.log(`[vr] 报告写入失败：${err.message}`);
  }

  const counts = summary.reduce((acc, s) => {
    acc[s.status] = (acc[s.status] ?? 0) + 1;
    return acc;
  }, {});
  console.log(`\n[vr] 汇总：${Object.entries(counts).map(([k, v]) => `${k}=${v}`).join(" ")}`);
  if (failures.length > 0) {
    console.error(`\n[vr] ${failures.length} 项失败：`);
    for (const f of failures) console.error(`  - ${f}`);
    process.exitCode = 1;
  }
}

/** 在强制退出前把 stdout/stderr 写回调排空（Windows 管道下防尾部截断；B7a 复核修复）。 */
function flushStreams() {
  return Promise.all([
    new Promise((resolveFlush) => process.stdout.write("", resolveFlush)),
    new Promise((resolveFlush) => process.stderr.write("", resolveFlush)),
  ]);
}

main()
  .then(async () => {
    await flushStreams();
    // v0.12.18 B7a（debt C42）：汇总后强制退出——残留的 ws / 定时器 / vite 句柄不得再挂住进程。
    process.exit(process.exitCode ?? 0);
  })
  .catch(async (err) => {
    console.error(`[vr] ${err.message}`);
    await flushStreams();
    process.exit(1);
  });

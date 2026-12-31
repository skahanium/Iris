// 视觉回归的状态清单：每个状态 = 视口 + 驱动动作 + 就绪判据。
//
// 动作以「在页面里执行的 JS 表达式」描述，由 runner 经 CDP Runtime.evaluate 注入。
// 页面里先注入 window.__vr 驱动助手（见 DRIVER_SOURCE），动作只调用它，
// 这样状态定义保持声明式、可读。
//
// 视口固定两档：1200×800（设计基线评审视口）与 800×560（窄屏降级验收视口）。

/** 注入页面的驱动助手：键盘、点击、等待。 */
export const DRIVER_SOURCE = `(() => {
  const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
  const key = (k, opts = {}) => {
    window.dispatchEvent(new KeyboardEvent("keydown", {
      key: k,
      metaKey: !!opts.meta,
      shiftKey: !!opts.shift,
      bubbles: true,
      cancelable: true,
    }));
  };
  const byLabel = (label) =>
    [...document.querySelectorAll("button")].find(
      (b) => (b.getAttribute("aria-label") || "") === label,
    );
  const byLabelIncludes = (part) =>
    [...document.querySelectorAll("button")].find((b) =>
      (b.getAttribute("aria-label") || "").includes(part),
    );
  const byText = (text) =>
    [...document.querySelectorAll("button,[role=tab]")].find((b) =>
      (b.textContent || "").includes(text),
    );
  /*
   * v0.9.0 S9：只**登记**点击目标，不调 el.click()。
   * 合成 click 事件不走命中测试、也不触发 :hover / :active / :focus-visible，
   * 于是「死控件」（点了没反应）、被遮挡的元素、pointer-events: none 的元素
   * 在截图里与正常控件**完全一样**——v0.9.0 的根行 caret 与视图区就是靠人工
   * 点才发现的。runner 读 window.__vrPendingClick，经 CDP Input.dispatchMouseEvent
   * 派发真实指针（mouseMoved → mousePressed → mouseReleased），由浏览器自己做
   * 命中测试；目标被别的元素盖住时 fail-closed 报错。
   * 22 个调用点零改动。
   */
  const click = (el) => {
    if (!el) throw new Error("视觉回归：目标元素不存在");
    window.__vrPendingClick = el;
  };
  window.__vr = { sleep, key, byLabel, byLabelIncludes, byText, click };
})();`;

/** 打开库（⌘O → 对话框桩 → app.openVault）。 */
const OPEN_VAULT = {
  js: `__vr.key("o", { meta: true })`,
  // 等**一级** treeitem（aria-level=1）而非树容器：容器在 file_list 解析前就出现，
  // 只等它会让后续「打开文件行」找不到 option。
  // v0.9.0：根行已删，一级文件夹从 aria-level=2 上移为 1。
  ready: `[role="treeitem"][aria-level="1"]`,
};

/**
 * v0.9.0：单窗格递归树下一级文件夹**默认展开**，其下文件直接可见——
 * 此前这里是「点选文件夹，让下方窗格换内容」，现在点击会**折叠**该文件夹。
 * 保留这个动作位（各状态仍引用它）但改成等待，避免逐个状态改。
 */
const OPEN_FOLDER = {
  js: `0`,
  wait: 200,
};

/** 打开「文献」下的「S4 渲染」（题注/callout/交叉引用/脚注）。 */
const OPEN_DOC_S4 = {
  js: `__vr.click([...document.querySelectorAll('[role="treeitem"]')].find((n) => (n.textContent || "").includes("S4")))`,
  ready: `.cm-content`,
};

/** 打开「文献」下的「S5 表格」（GFM 表 / 合并 HTML 表 / 坏表）。 */
const OPEN_DOC_S5 = {
  js: `__vr.click([...document.querySelectorAll('[role="treeitem"]')].find((n) => (n.textContent || "").includes("S5")))`,
  ready: `.cm-content`,
};

/** 打开「文献」下的「注意力机制」。 */
const OPEN_DOC = {
  js: `__vr.click([...document.querySelectorAll('[role="treeitem"]')].find((n) => (n.textContent || "").includes("注意力机制")))`,
  ready: `.cm-content`,
};

/**
 * 在统一搜索浮层里输入查询词并等内容结果渲染（v0.11.19）。浮层先由调用方打开。
 * 文档区同步过滤（「注意力机制」命中），内容区 150ms 防抖后出结果——两区同时有料。
 */
const TYPE_SEARCH_QUERY = {
  js: `(() => {
    const input = document.querySelector("[data-modal] input");
    if (!input) throw new Error("视觉回归：搜索输入框不存在");
    const setter = Object.getOwnPropertyDescriptor(window.HTMLInputElement.prototype, "value").set;
    setter.call(input, "注意力");
    input.dispatchEvent(new Event("input", { bubbles: true }));
  })()`,
  ready: `[data-search-result]`,
};

/**
 * 截图前把浮层输入框的原生光标固定为常亮（v0.11.20）。
 *
 * 原生光标按 500ms 周期眨眼，而 runner 固定在最后一个动作后约 500ms 截图——落在眨眼
 * 边界上：同一状态两次截图的相位不同（实测 `09-palette` / `11-unified-search-query` /
 * `11b-unified-search-anchor` 各 80 像素、1×20 CSS 像素的一列，基线是输入框底色、复验是墨色），
 * 零容差复验因此不稳定。`caret-animation: manual` 让光标不眨（Chromium 139+）。
 * 样式只在截图会话内注入，不进产品代码；光标的眨眼相位不属于任何设计断言。
 */
const STABILIZE_CARET = {
  js: `(() => {
    const s = document.createElement("style");
    s.textContent = "input, textarea { caret-animation: manual !important; }";
    document.head.appendChild(s);
  })()`,
};

/**
 * 布局稳定后自校准滚动：先等字体/图片/异步 widget 落位，再滚动并要求目标
 * 落点**连续三次**不变才通过。字体换入、图片解码都会改变行高，滚动落点跟着
 * 漂——实测整页位移 dy≥30px，同一状态两种截图（假阳性 diff）。一次性
 * scrollIntoView 无法保证后续布局不再变，自校准可以。
 */
const settleScroll = (selector, wait = 300) => ({
  js: `(async () => {
    const wait = () => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
    if (document.fonts && document.fonts.ready) await document.fonts.ready;
    await Promise.all([...document.images].map((img) => img.complete ? Promise.resolve() : new Promise((r) => {
      img.addEventListener("load", r, { once: true });
      img.addEventListener("error", r, { once: true });
      setTimeout(r, 3000);
    })));
    let stable = 0;
    const pendingDeadline = Date.now() + 10000;
    while (Date.now() < pendingDeadline && stable < 3) {
      const pending = document.querySelectorAll('[data-longform-state="pending"]').length;
      stable = pending === 0 ? stable + 1 : 0;
      await new Promise((r) => setTimeout(r, 150));
    }
    // pending 超时必须失败：静默放行会把「未落定」的坏状态截进基线
    if (stable < 3) throw new Error("视觉回归：长文组件超时未落定（pending 未清零）");
    const el = document.querySelector(${JSON.stringify(selector)});
    if (!el) throw new Error("视觉回归：滚动目标不存在：" + ${JSON.stringify(selector)});
    let last = -1, stableTop = 0;
    const deadline = Date.now() + 8000;
    while (Date.now() < deadline && stableTop < 3) {
      el.scrollIntoView({ block: "center" });
      await wait();
      const top = Math.round(el.getBoundingClientRect().top);
      stableTop = top === last ? stableTop + 1 : 0;
      last = top;
    }
    if (stableTop < 3) throw new Error("视觉回归：滚动落点未稳定：" + ${JSON.stringify(selector)});
  })()`,
  wait,
});

/**
 * @typedef {{ name: string, mode?: string, themes?: string[], viewports?: string[], keepToast?: boolean, storage?: Record<string, string>, ready: string, actions: Array<{ js: string, input?: string, hover?: string, wait?: number, ready?: string, gone?: string }> }} VrState
 */

// 与 mock-ipc 的冻结时间（2026-01-01 09:30 本地时间）对齐，保证相对时间标签稳定。
const RECENT_TODAY = new Date(2026, 0, 1, 8, 30).getTime();
const RECENT_YESTERDAY = new Date(2025, 11, 31, 18, 0).getTime();
const RECENT_OLDER = new Date(2025, 11, 20, 12, 0).getTime();

/** @type {VrState[]} */
export const STATES = [
  {
    name: "01-empty",
    themes: ["light", "dark"],
    ready: `[data-launcher]`,
    actions: [],
  },
  {
    name: "01b-empty-recent",
    themes: ["light", "dark"],
    storage: {
      "iris.autoOpenLastVault": "false",
      "iris.recentVaults": JSON.stringify([
        { path: "/Users/demo/Documents/研究笔记", name: "研究笔记", openedAt: RECENT_TODAY },
        { path: "/Users/demo/Documents/长文草稿", name: "长文草稿", openedAt: RECENT_YESTERDAY },
        { path: "/Users/demo/Documents/读书摘录", name: "读书摘录", openedAt: RECENT_OLDER },
      ]),
    },
    ready: `[data-launcher]`,
    actions: [],
  },
  {
    name: "02-vault",
    // v0.6.0 S7：深色此前从未被视觉验证；这 10 个状态覆盖 token 面（外壳/编辑器/
    // 长文组件/表格/导出浮层/错误态）。
    themes: ["light", "dark"],
    ready: `#root > div`,
    actions: [OPEN_VAULT],
  },
  {
    name: "03-editor",
    // v0.6.0 S7：深色此前从未被视觉验证；这 10 个状态覆盖 token 面（外壳/编辑器/
    // 长文组件/表格/导出浮层/错误态）。
    themes: ["light", "dark"],
    ready: `#root > div`,
    actions: [
      OPEN_VAULT,
      OPEN_FOLDER,
      OPEN_DOC,
    ],
  },
  {
    name: "04-editor-longform",
    // v0.6.0 S7：深色此前从未被视觉验证；这 10 个状态覆盖 token 面（外壳/编辑器/
    // 长文组件/表格/导出浮层/错误态）。
    themes: ["light", "dark"],
    ready: `#root > div`,
    actions: [
      OPEN_VAULT,
      OPEN_FOLDER,
      OPEN_DOC,
      // 把 mermaid 图滚到视口中部：按元素定位而非固定 scrollTop，
      // 否则外框高度一变（改 padding/圆角）落点就偏，图掉出截图。
      // 第一步：用 runner 的 waitFor（100ms 轮询 / 15s 超时）等渲染真正完成。
      // 不能在页面里用「N 次 rAF」自旋——headless 下 rAF 会被节流，循环提前退出时
      // mermaid 还是 pending 态（占位高度），按占位高度 scrollIntoView 后渲染完成
      // 高度变化，滚动落点就每次不同（假阳性 diff）。
      { js: `0`, ready: `[data-longform="mermaid"][data-longform-state="rendered"]` },
      // 第二步：等 KaTeX 字体就绪（公式先用回退字体渲染，字形换入后高度变化会
      // 挪动 mermaid 的 offsetTop）+ 两帧布局稳定，再定位。
      {
        js: `(async () => {
          const wait = () => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
          if (document.fonts && document.fonts.ready) await document.fonts.ready;
          await wait();
          const el = document.querySelector('[data-longform="mermaid"]');
          if (!el) throw new Error("视觉回归：mermaid widget 不存在");
          el.scrollIntoView({ block: "center" });
          await wait();
        })()`,
        wait: 600,
      },
    ],
  },
  {
    // S4 长文组件：callout 卡片 / 题注编号 / 交叉引用 / 页边脚注（宽屏）
    name: "23-s4-longform-views",
    // v0.6.0 S7：深色此前从未被视觉验证；这 10 个状态覆盖 token 面（外壳/编辑器/
    // 长文组件/表格/导出浮层/错误态）。
    themes: ["light", "dark"],
    viewports: ["wide", "large", "medium"],
    ready: `#root > div`,
    actions: [
      OPEN_VAULT,
      OPEN_FOLDER,
      OPEN_DOC_S4,
      { js: `0`, ready: `[data-longform="callout"][data-longform-state="rendered"]` },
      { js: `0`, ready: `[data-longform="fn-margin"][data-longform-state="rendered"]` },
      // 页边注只显示视口内引用的：把脚注行滚入视口（与 E1 口径一致）
      settleScroll('[data-longform="fn-marker"]'),
    ],
  },
  {
    // S4 窄屏退化：≤880px 页边脚注退化为文末脚注列表
    name: "24-s4-footnotes-narrow",
    viewports: ["narrow"],
    ready: `#root > div`,
    actions: [
      OPEN_VAULT,
      OPEN_FOLDER,
      OPEN_DOC_S4,
      { js: `0`, ready: `[data-longform="fn-end"][data-longform-state="rendered"]` },
      settleScroll(".cm-fn-end"),
    ],
  },
  {
    // S4 脚注悬停预览（自持实现：closest('.cm-fn-marker') + MeasureRequest 定位）
    name: "25-s4-fn-preview",
    // v0.6.0 S7：深色此前从未被视觉验证；这 10 个状态覆盖 token 面（外壳/编辑器/
    // 长文组件/表格/导出浮层/错误态）。
    themes: ["light", "dark"],
    viewports: ["wide", "large", "medium"],
    ready: `#root > div`,
    actions: [
      OPEN_VAULT,
      OPEN_FOLDER,
      OPEN_DOC_S4,
      { js: `0`, ready: `[data-longform="fn-marker"][data-longform-state="rendered"]` },
      // 先把脚注标记滚入视口（悬停目标在视口外时 CDP 鼠标事件落空）
      settleScroll('[data-longform="fn-marker"]'),
      // 预览元素常驻（display:none）：悬停后再等它变为可见（不可见即失败）
      { hover: `.cm-fn-marker`, wait: 600 },
      {
        js: `(async () => {
          const deadline = Date.now() + 5000;
          let visible = false;
          while (Date.now() < deadline) {
            const p = document.querySelector(".cm-fn-preview");
            if (p && getComputedStyle(p).display !== "none") { visible = true; break; }
            await new Promise((r) => setTimeout(r, 50));
          }
          if (!visible) throw new Error("视觉回归：脚注悬停预览未出现");
          const wait = () => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
          await wait();
        })()`,
        wait: 300,
      },
    ],
  },
  {
    // S5 表格组件：GFM 表 widget + 合并 HTML 表 + 坏表标错（fail-closed 显原文）
    name: "26-s5-table-widget",
    // v0.6.0 S7：深色此前从未被视觉验证；这 10 个状态覆盖 token 面（外壳/编辑器/
    // 长文组件/表格/导出浮层/错误态）。
    themes: ["light", "dark"],
    viewports: ["wide", "large", "medium"],
    ready: `#root > div`,
    actions: [
      OPEN_VAULT,
      OPEN_FOLDER,
      OPEN_DOC_S5,
      { js: `0`, ready: `[data-longform="table"][data-longform-state="rendered"]` },
      { js: `0`, ready: `[data-longform="table-broken"]` },
      // 合并表与坏表一起入镜：以坏表徽记为锚（合并表在其上方）
      settleScroll(".cm-table-error"),
    ],
  },
  {
    name: "05-panel-outline",
    viewports: ["wide", "large", "medium"],
    ready: `#root > div`,
    actions: [
      OPEN_VAULT,
      OPEN_FOLDER,
      OPEN_DOC,
      { js: `__vr.key("b", { meta: true, shift: true })`, ready: `#panel-tab-outline` },
      // 真实指针是异步的：等 tab 真的选中（v0.9.0 S9；此前盲等 400ms）
      {
        js: `__vr.click(document.querySelector("#panel-tab-outline"))`,
        ready: `#panel-tab-outline[aria-selected="true"]`,
      },
    ],
  },
  {
    name: "06-panel-backlinks",
    viewports: ["wide", "large", "medium"],
    ready: `#root > div`,
    actions: [
      OPEN_VAULT,
      OPEN_FOLDER,
      OPEN_DOC,
      { js: `__vr.key("b", { meta: true, shift: true })`, ready: `#panel-tab-backlinks` },
      {
        js: `__vr.click(document.querySelector("#panel-tab-backlinks"))`,
        ready: `#panel-tab-backlinks[aria-selected="true"]`,
      },
    ],
  },
  {
    name: "07-panel-properties",
    viewports: ["wide", "large", "medium"],
    ready: `#root > div`,
    actions: [
      OPEN_VAULT,
      OPEN_FOLDER,
      OPEN_DOC,
      { js: `__vr.key("b", { meta: true, shift: true })`, ready: `#panel-tab-properties` },
      { js: `__vr.click(document.querySelector("#panel-tab-properties"))`, ready: `#panel-properties` },
    ],
  },
  {
    name: "08-settings",
    ready: `#root > div`,
    actions: [OPEN_VAULT, { js: `__vr.click(__vr.byLabel("设置"))`, ready: `[data-modal]` }],
  },
  {
    name: "08b-settings-files",
    // v0.16.2：设置「文件与库」页签（布局 / 最近打开 / 启动）。预置最近库并关闭自动
    // 开库，再经 ⌘O 打开库（成功打开会把 vault 记到最近列表首位），保证三组都有内容。
    themes: ["light"],
    viewports: ["wide", "narrow"],
    storage: {
      "iris.autoOpenLastVault": "false",
      "iris.recentVaults": JSON.stringify([
        { path: "/Users/demo/Documents/研究笔记", name: "研究笔记", openedAt: RECENT_TODAY },
        { path: "/Users/demo/Documents/长文草稿", name: "长文草稿", openedAt: RECENT_YESTERDAY },
        { path: "/Users/demo/Documents/读书摘录", name: "读书摘录", openedAt: RECENT_OLDER },
      ]),
    },
    ready: `[data-launcher]`,
    actions: [
      OPEN_VAULT,
      { js: `__vr.click(__vr.byLabel("设置"))`, ready: `[data-settings-control="nav-files"]` },
      {
        js: `__vr.click(document.querySelector('[data-settings-control="nav-files"]'))`,
        ready: `[data-settings-control="layout-reset"]`,
      },
    ],
  },
  {
    name: "08c-settings-index",
    // v0.16.3：设置「索引与维护」页签（索引状态 / 维护 / 解析错误）。
    themes: ["light"],
    viewports: ["wide", "narrow"],
    ready: `#root > div`,
    actions: [
      OPEN_VAULT,
      { js: `__vr.click(__vr.byLabel("设置"))`, ready: `[data-settings-control="nav-index"]` },
      {
        js: `__vr.click(document.querySelector('[data-settings-control="nav-index"]'))`,
        ready: `[data-settings-control="index-rebuild"]`,
      },
    ],
  },
  {
    name: "08d-settings-files-startup",
    // v0.16.4：文件与库页签滚到「启动」组，锁住迁入的自动打开上次的库开关呈现。
    themes: ["light"],
    viewports: ["wide", "narrow"],
    storage: {
      "iris.autoOpenLastVault": "false",
      "iris.recentVaults": JSON.stringify([
        { path: "/Users/demo/Documents/研究笔记", name: "研究笔记", openedAt: RECENT_TODAY },
        { path: "/Users/demo/Documents/长文草稿", name: "长文草稿", openedAt: RECENT_YESTERDAY },
      ]),
    },
    ready: `[data-launcher]`,
    actions: [
      OPEN_VAULT,
      { js: `__vr.click(__vr.byLabel("设置"))`, ready: `[data-settings-control="nav-files"]` },
      {
        js: `__vr.click(document.querySelector('[data-settings-control="nav-files"]'))`,
        ready: `[data-settings-control="layout-reset"]`,
      },
      {
        js: `document.querySelector('[data-settings-control="auto-open-last-vault"]').scrollIntoView({ block: "center" })`,
        wait: 300,
      },
    ],
  },
  {
    name: "08e-settings-parse-errors",
    // v0.16.4：索引与维护页签的解析错误组（计数取清单长度），由 mock 注入两条错误。
    mode: "parse-errors",
    themes: ["light"],
    viewports: ["wide", "narrow"],
    ready: `#root > div`,
    actions: [
      OPEN_VAULT,
      { js: `__vr.click(__vr.byLabel("设置"))`, ready: `[data-settings-control="nav-index"]` },
      {
        js: `__vr.click(document.querySelector('[data-settings-control="nav-index"]'))`,
        ready: `[data-settings-group="parse-errors"]`,
      },
      {
        js: `document.querySelector('[data-settings-group="parse-errors"]').scrollIntoView({ block: "center" })`,
        wait: 300,
      },
    ],
  },
  {
    name: "08f-settings-commands",
    // v0.16.5：设置「命令与快捷键」只读页签（宿主命令按命名空间分组；v0.16.4 已占用 08d / 08e）。
    themes: ["light"],
    viewports: ["wide", "narrow"],
    ready: `#root > div`,
    actions: [
      OPEN_VAULT,
      { js: `__vr.click(__vr.byLabel("设置"))`, ready: `[data-settings-control="nav-commands"]` },
      {
        js: `__vr.click(document.querySelector('[data-settings-control="nav-commands"]'))`,
        ready: `[data-settings-command-id]`,
      },
    ],
  },
  {
    name: "08g-settings-about",
    // v0.16.6：设置「关于与诊断」页签（应用信息 / 诊断四类 / 清除界面偏好）。
    // 08e 已被解析错误状态占用，故顺延为 08g；等待插件摘要与安全模式读取稳定。
    themes: ["light"],
    viewports: ["wide", "narrow"],
    ready: `#root > div`,
    actions: [
      OPEN_VAULT,
      { js: `__vr.click(__vr.byLabel("设置"))`, ready: `[data-settings-control="nav-about"]` },
      {
        js: `__vr.click(document.querySelector('[data-settings-control="nav-about"]'))`,
        ready: `[data-testid="about-vault"]`,
        wait: 500,
      },
    ],
  },
  {
    name: "08h-settings-types",
    // v0.16.7：文件与库页签的类型注册表只读分组（08f 已被命令页签占用，故顺延 08h）。
    themes: ["light"],
    viewports: ["wide", "narrow"],
    ready: `#root > div`,
    actions: [
      OPEN_VAULT,
      { js: `__vr.click(__vr.byLabel("设置"))`, ready: `[data-settings-control="nav-files"]` },
      {
        js: `__vr.click(document.querySelector('[data-settings-control="nav-files"]'))`,
        ready: `[data-settings-group="type-registry"] [data-testid="types-dialect"]`,
      },
      {
        js: `document.querySelector('[data-settings-group="type-registry"]').scrollIntoView({ block: "start" })`,
        wait: 300,
      },
    ],
  },
  {
    name: "08i-settings-search",
    // v0.16.8：设置内搜索（查询「恢复」）——搜索框在 nav 底部，查询非空时
    // 结果列表替代当前页签内容；08f–08h 已被占用，故顺延为 08i。
    themes: ["light"],
    viewports: ["wide", "narrow"],
    ready: `#root > div`,
    actions: [
      OPEN_VAULT,
      { js: `__vr.click(__vr.byLabel("设置"))`, ready: `[data-settings-control="nav-appearance"]` },
      {
        js: `__vr.click(document.querySelector('[data-settings-control="settings-search"]'))`,
        input: "恢复",
        ready: `[data-settings-search-result="layout-reset"]`,
      },
    ],
  },
  {
    name: "09-palette",
    ready: `#root > div`,
    actions: [STABILIZE_CARET, OPEN_VAULT, { js: `__vr.key("k", { meta: true })`, ready: `[data-modal]` }],
  },
  /*
   * 统一搜索浮层（v0.11.19，ADR-0038）：⌘P / ⌘⇧F / 侧栏搜索入口共用同一个浮层——
   * 此前这里是 10-quickopen（⌘P 快速打开）与 11-search（⌘⇧F 全文检索）两个互不相干的面。
   * 三个状态分别锁：空查询（文档区最近打开 + 内容区提示）、⌘P 输入后游标在文档区、
   * ⌘⇧F 锚定内容区（首批结果到达后游标落进内容结果）。
   */
  {
    name: "10-unified-search",
    ready: `#root > div`,
    actions: [STABILIZE_CARET, OPEN_VAULT, { js: `__vr.key("p", { meta: true })`, ready: `[data-modal]` }],
  },
  {
    name: "11-unified-search-query",
    ready: `#root > div`,
    // 内容结果异步到达不抢游标：选中项仍在文档区
    actions: [
      STABILIZE_CARET,
      OPEN_VAULT,
      { js: `__vr.key("p", { meta: true })`, ready: `[data-modal]` },
      TYPE_SEARCH_QUERY,
    ],
  },
  {
    name: "11b-unified-search-anchor",
    ready: `#root > div`,
    actions: [
      STABILIZE_CARET,
      OPEN_VAULT,
      { js: `__vr.key("f", { meta: true, shift: true })`, ready: `[data-modal]` },
      TYPE_SEARCH_QUERY,
    ],
  },
  {
    name: "12-view-table",
    ready: `#root > div`,
    actions: [
      OPEN_VAULT,
      // 视图项按钮当前没有 aria-label（可访问名被 ▦ 字形污染，A2-13 修），按 data-db-view 定位
      { js: `__vr.click(document.querySelector('[data-db-view="文献库.md"]'))`, ready: `table` },
    ],
  },
  {
    name: "13-view-board",
    mode: "board",
    ready: `#root > div`,
    actions: [
      OPEN_VAULT,
      { js: `__vr.click(document.querySelector('[data-db-view="文献库.md"]'))`, ready: `[data-view-board]` },
    ],
  },
  {
    name: "14-panel-error",
    // v0.6.0 S7：深色此前从未被视觉验证；这 10 个状态覆盖 token 面（外壳/编辑器/
    // 长文组件/表格/导出浮层/错误态）。
    themes: ["light", "dark"],
    viewports: ["wide", "large", "medium"],
    mode: "error",
    ready: `#root > div`,
    actions: [
      OPEN_VAULT,
      OPEN_FOLDER,
      OPEN_DOC,
      { js: `__vr.key("b", { meta: true, shift: true })`, ready: `#panel-tab-properties` },
      { js: `__vr.click(document.querySelector("#panel-tab-properties"))`, wait: 900 },
    ],
  },
  {
    // 链接补全弹窗：P0 修复（CSS 特异度击穿）的回归覆盖。
    name: "16-link-completion",
    viewports: ["wide", "large", "medium"],
    ready: `#root > div`,
    actions: [
      OPEN_VAULT,
      OPEN_FOLDER,
      OPEN_DOC,
      {
        js: `(() => {
          const el = document.querySelector(".cm-content");
          if (!el) throw new Error("视觉回归：编辑器内容区不存在");
          el.focus();
          // 光标放在**首个正文段落行尾**（避开 frontmatter，且弹窗在视口中部可见）。
          // 放文末会让补全弹窗掉到视口外，截图里看不到。
          const line = [...el.querySelectorAll(".cm-line")].find((n) =>
            (n.textContent || "").includes("都引用了它"),
          );
          if (!line) throw new Error("视觉回归：找不到目标行");
          const sel = window.getSelection();
          const range = document.createRange();
          range.selectNodeContents(line);
          range.collapse(false);
          sel.removeAllRanges();
          sel.addRange(range);
          // CM6 靠 selectionchange 把 DOM 选区同步回 EditorState；不派发它，
          // 后续 Input.insertText 会落在旧位置（文档开头）。
          document.dispatchEvent(new Event("selectionchange"));
        })()`,
        wait: 500,
      },
      { js: `0`, input: "[[", ready: `.cm-tooltip-autocomplete` },
    ],
  },
  {
    // 选中文件行悬停：此前 FileTree.tsx 三元只挂 .selectedDoc，DOM 上没有 .doc，
    // 而 hover 规则只写在基础类上——选中行悬停零反馈（A2-2）。
    name: "17-hover-selected-doc",
    viewports: ["wide", "large", "medium"],
    ready: `#root > div`,
    actions: [
      OPEN_VAULT,
      OPEN_FOLDER,
      OPEN_DOC,
      { js: `0`, hover: `[role="treeitem"][aria-selected="true"]`, wait: 500 },
    ],
  },
  {
    // 选中文件夹行悬停：同上（.selectedFolder）。
    name: "18-hover-selected-folder",
    viewports: ["wide", "large", "medium"],
    ready: `#root > div`,
    actions: [
      OPEN_VAULT,
      OPEN_FOLDER,
      // v0.9.0：根行已删且库打开时不预选文件夹，`aria-selected="true"` 的行不再天然存在。
      // 先真实点一个一级文件夹标签（选中 + 展开/折叠），再 hover 它。
      {
        js: `__vr.click([...document.querySelectorAll('[role="treeitem"]')].find((n) => (n.textContent || "").includes("我的笔记")))`,
        ready: `[role="treeitem"][aria-selected="true"]`,
      },
      { js: `0`, hover: `[role="treeitem"][aria-selected="true"]`, wait: 500 },
    ],
  },
  {
    // 选中视图项悬停：此前 .dbItem:hover（0,2,0）压过 .dbItemSelected（0,1,0），
    // 悬停时选中态「消失」（A2-1）。
    name: "19-hover-selected-view",
    viewports: ["wide", "large", "medium"],
    ready: `#root > div`,
    actions: [
      OPEN_VAULT,
      { js: `__vr.click(document.querySelector('[data-db-view="文献库.md"]'))`, ready: `table` },
      { js: `0`, hover: `[data-db-view="文献库.md"]`, wait: 500 },
    ],
  },
  {
    // 面板**渲染期**抛错：验证 ScopedErrorBoundary 把异常限制在右栏内，
    // 编辑器 / 文件栏 / 顶栏 / 状态栏全部保持可用（此前会整页替换）。
    name: "21-panel-render-error",
    // v0.6.0 S7：深色此前从未被视觉验证；这 10 个状态覆盖 token 面（外壳/编辑器/
    // 长文组件/表格/导出浮层/错误态）。
    themes: ["light", "dark"],
    mode: "render-error",
    viewports: ["wide", "large", "medium"],
    ready: `#root > div`,
    actions: [
      OPEN_VAULT,
      OPEN_FOLDER,
      OPEN_DOC,
      { js: `__vr.key("b", { meta: true, shift: true })`, ready: `#panel-tab-properties` },
      { js: `__vr.click(document.querySelector("#panel-tab-properties"))`, wait: 900 },
    ],
  },
  {
    // 单元格编辑态：此前 CellEditor 全靠 inline style——input / select 无边框无圆角
    // 无底色无 focus 样式，chip 是无样式原生 button，是全应用最丑的元素（A2-18）。
    name: "22-cell-editing",
    viewports: ["wide", "large", "medium"],
    ready: `#root > div`,
    actions: [
      OPEN_VAULT,
      { js: `__vr.click(document.querySelector('[data-db-view="文献库.md"]'))`, ready: `table` },
      {
        js: `(() => {
          const cells = [...document.querySelectorAll('td[data-editable="true"]')];
          const target = cells.find((c) => (c.textContent || "").includes("已读")) ?? cells[0];
          if (!target) throw new Error("视觉回归：找不到可编辑单元格");
          // 真实指针：这个状态的意义就是 CellEditor 的 :focus-visible，合成点击拍不到
          __vr.click(target);
        })()`,
        ready: `[data-view-pane] input, [data-view-pane] select`,
      },
    ],
  },
  {
    // toast：瞬态（2.5s 停留 + 120ms 淡出），默认状态都等它消失；这里显式保留。
    name: "20-toast",
    viewports: ["wide", "large", "medium"],
    keepToast: true,
    ready: `#root > div`,
    actions: [OPEN_VAULT],
  },
  {
    // 导出浮层三态（屏 10）。此前 26 个状态无 export——浮层改动无回归保护。
    name: "27-export-form",
    // v0.6.0 S7：深色此前从未被视觉验证；这 10 个状态覆盖 token 面（外壳/编辑器/
    // 长文组件/表格/导出浮层/错误态）。
    themes: ["light", "dark"],
    ready: `#root > div`,
    viewports: ["wide", "large", "medium"],
    actions: [
      OPEN_VAULT,
      OPEN_FOLDER,
      OPEN_DOC,
      // v0.11.19（ADR-0038）：导出不再经命令面板——入口是编辑区右缘悬浮按钮列。
      // __vr.click 走 CDP 真实指针：按钮被遮挡或是死控件，这一步 fail-closed。
      { js: `__vr.click(document.querySelector("[data-chrome-export]"))`, ready: `#export-dialog-title` },
      { js: `(() => {
          const input = document.getElementById("export-dest");
          if (!input) throw new Error("视觉回归：导出目标输入框不存在");
          const setter = Object.getOwnPropertyDescriptor(window.HTMLInputElement.prototype, "value").set;
          setter.call(input, "/tmp/out/综述.docx");
          input.dispatchEvent(new Event("input", { bubbles: true }));
        })()`, wait: 250 },
    ],
  },
  {
    name: "28-export-progress",
    mode: "export-progress",
    ready: `#root > div`,
    viewports: ["wide", "large", "medium"],
    actions: [
      OPEN_VAULT,
      OPEN_FOLDER,
      OPEN_DOC,
      { js: `__vr.click(document.querySelector("[data-chrome-export]"))`, ready: `#export-dialog-title` },
      { js: `(() => {
          const input = document.getElementById("export-dest");
          const setter = Object.getOwnPropertyDescriptor(window.HTMLInputElement.prototype, "value").set;
          setter.call(input, "/tmp/out/综述.docx");
          input.dispatchEvent(new Event("input", { bubbles: true }));
        })()`, wait: 250 },
      { js: `__vr.click(__vr.byText("导出"))`, ready: `[role="progressbar"]` },
    ],
  },
  {
    name: "29-export-error",
    // v0.6.0 S7：深色此前从未被视觉验证；这 10 个状态覆盖 token 面（外壳/编辑器/
    // 长文组件/表格/导出浮层/错误态）。
    themes: ["light", "dark"],
    mode: "export-error",
    ready: `#root > div`,
    viewports: ["wide", "large", "medium"],
    keepToast: true,
    actions: [
      OPEN_VAULT,
      OPEN_FOLDER,
      OPEN_DOC,
      { js: `__vr.click(document.querySelector("[data-chrome-export]"))`, ready: `#export-dialog-title` },
      { js: `(() => {
          const input = document.getElementById("export-dest");
          const setter = Object.getOwnPropertyDescriptor(window.HTMLInputElement.prototype, "value").set;
          setter.call(input, "/tmp/out/综述.docx");
          input.dispatchEvent(new Event("input", { bubbles: true }));
        })()`, wait: 250 },
      { js: `__vr.click(__vr.byText("导出"))`, ready: `[role="alert"]` },
    ],
  },
  {
    // v0.7.1 S10：源码模式基线。锁两件事——① 标记与注释的染色**可区分**
    // （spec §3.5 的数值判据由设计门禁规则 13 机械校验，这里给视觉证据）；
    // ② 源码模式下 frontmatter 徽记 / 标记 / 任务复选框 / 注释徽记一律原文（§3.1）。
    name: "33-source-mode",
    themes: ["light", "dark"],
    viewports: ["wide", "large", "medium"],
    ready: `#root > div`,
    actions: [
      OPEN_VAULT,
      OPEN_FOLDER,
      OPEN_DOC,
      { js: `__vr.key("k", { meta: true })`, ready: `[data-modal]` },
      {
        js: `__vr.click(document.querySelector('[data-command-id="editor.toggleSource"]'))`,
        // 真实指针 + 命令面板关闭 + CM6 重配都是异步的：等面板卸载，再留 600ms 稳定
        gone: `[data-modal]`,
        wait: 600,
      },
    ],
  },
  {
    // v0.8.0：章节编号「开启」对照态。偏好默认关（其余状态拍到的都是无编号正文），
    // 这里经设置面板真实点击开关把它打开，锁住开启路径的呈现（编号 widget + 「N 节」）。
    name: "34-heading-numbering-on",
    themes: ["light", "dark"],
    viewports: ["wide", "large", "medium"],
    ready: `#root > div`,
    actions: [
      OPEN_VAULT,
      OPEN_FOLDER,
      OPEN_DOC,
      { js: `__vr.click(__vr.byLabel("设置"))`, ready: `[data-modal]` },
      {
        // 幂等：只有开关还不在「开」时才点（同一 context 内偏好会跨主题档残留，
        // 见 runner 里「每个状态开拍前清空 localStorage」的说明）
        js: `(() => {
          const sw = document.querySelector('[data-settings-control="heading-numbering"]');
          if (!sw) throw new Error("视觉回归：找不到章节编号开关");
          if (sw.getAttribute("aria-checked") !== "true") __vr.click(sw);
        })()`,
        ready: `[data-settings-control="heading-numbering"][aria-checked="true"]`,
      },
      // Esc 关闭设置浮层：Modal 在 **document** 上监听 keydown（capture），
      // 而 __vr.key 派发在 window 上、事件路径不含 document——必须直接对 document 派发。
      {
        js: `document.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }))`,
        wait: 500,
      },
    ],
  },
  {
    name: "15-narrow-panel-blocked",
    viewports: ["narrow"],
    ready: `#root > div`,
    actions: [
      OPEN_VAULT,
      OPEN_FOLDER,
      OPEN_DOC,
      // ≤880px：spec §3.5 规定右栏自动收起且开关禁用，⌘⇧B 只给 toast
      { js: `__vr.key("b", { meta: true, shift: true })`, wait: 700 },
    ],
  },
  // ── v0.5.2 S6/S7：主按钮统一后的像素覆盖 ────────────────────────────────
  //
  // v0.5.1 把 3 个浮层的主按钮统一为实墨底反白，v0.5.2 S6 收编了剩余 3 套
  // （PropertiesPanel .primary / AppErrorBoundary .primary /
  //  FileTree .dialogActions button:last-child）并给 PathDialog 补了 cursor 与过渡。
  // 但**这四个表面此前不在任何视觉状态里**——S6 改完像素后跑「视觉回归 39/39 全绿」
  // 对 S6 是零证据，与本分支修的「门禁存在但打不中」同类。故补三个可达状态：
  {
    // PropertiesPanel .primary（「设置」）：只在 snapshot.type === null 的类型引导里出现，
    // 故用 type-null 模式；再把 <select> 选上值让按钮脱离 disabled，否则拍到的是禁用态。
    name: "30-property-type-confirm",
    viewports: ["wide", "large", "medium"],
    mode: "type-null",
    ready: `#root > div`,
    actions: [
      OPEN_VAULT,
      OPEN_FOLDER,
      OPEN_DOC,
      { js: `__vr.key("b", { meta: true, shift: true })`, ready: `#panel-tab-properties` },
      { js: `__vr.click(document.querySelector("#panel-tab-properties"))`, ready: `#property-type-pick` },
      {
        js: `(() => {
          const s = document.querySelector("#property-type-pick");
          const setter = Object.getOwnPropertyDescriptor(window.HTMLSelectElement.prototype, "value").set;
          setter.call(s, "source");
          s.dispatchEvent(new Event("change", { bubbles: true }));
        })()`,
        // 就绪判据必须是「按钮已可用」：否则拍到的是 disabled 态，覆盖不到主按钮本体。
        ready: `[data-marker="property_type_confirm"]:not([disabled])`,
      },
    ],
  },
  {
    // FileTree .dialogActions button:last-child（「创建」）：新建文件夹对话框。
    name: "31-new-folder-dialog",
    viewports: ["wide", "large", "medium"],
    ready: `#root > div`,
    actions: [
      OPEN_VAULT,
      // 真实指针是异步的：菜单必须先出现，第二步 byText 才拿得到元素（v0.9.0 S9）
      { js: `__vr.click(__vr.byLabel("排序与更多"))`, ready: `[role="menu"]` },
      { js: `__vr.click(__vr.byText("新建文件夹…"))`, ready: `[data-modal]` },
    ],
  },
  {
    // PathDialog .actions button:last-child（「重命名」）：经 FileTree 的**键盘**文件操作
    // 菜单（ContextMenu 键）进入——这是 v0.5.0 补的键盘可达路径，不依赖右键。
    name: "32-relocate-dialog",
    viewports: ["wide", "large", "medium"],
    ready: `#root > div`,
    actions: [
      OPEN_VAULT,
      OPEN_FOLDER,
      // v0.9.0：单窗格后只有一个 tree；End 到最后一行（文件行）再开操作菜单。
      {
        js: `(() => {
          const lb = document.querySelector('[role="tree"]');
          lb.focus();
          lb.dispatchEvent(new KeyboardEvent("keydown", { key: "End", bubbles: true, cancelable: true }));
        })()`,
        wait: 250,
      },
      {
        js: `(() => {
          const lb = document.querySelector('[role="tree"]');
          lb.dispatchEvent(new KeyboardEvent("keydown", { key: "ContextMenu", bubbles: true, cancelable: true }));
        })()`,
        ready: `[role="menu"]`,
      },
      { js: `__vr.click(__vr.byText("重命名…"))`, ready: `[data-modal]` },
    ],
  },
  {
    // v0.9.0：0 个视图时侧栏「视图」分区**整段隐藏**（此前空态占三行：视图 0 /
    // 暂无视图 / + 新建视图，而第三行是个必然失败的入口）。mock-ipc 此前恒返回
    // 1 个视图，这条新行为从不被视觉回归覆盖——加 `no-views` 模式专门拍它。
    name: "35-sidebar-no-views",
    mode: "no-views",
    viewports: ["wide", "large", "medium"],
    ready: `#root > div`,
    // v0.9.1：补 OPEN_FOLDER。本状态是全部状态里唯一 actions 中没有它的（其余 16 处
    // OPEN_DOC 之前都垫了 OPEN_FOLDER）：一级文件夹的默认展开写在 FileTree 的 useEffect
    // 里，而 OPEN_VAULT 的就绪判据 `[role="treeitem"][aria-level="1"]` 会被**折叠首帧**
    // 满足；缺 OPEN_FOLDER 时 OPEN_DOC 立刻求值，树里还找不到「注意力机制」→
    // __vr.click(null) 抛「目标元素不存在」（CI 上 <1s 必挂，本地靠时序侥幸通过）。
    // 补 200ms 等待不改像素：OPEN_DOC 自带 `ready: .cm-content` 仍 gate 住终态。
    actions: [OPEN_VAULT, OPEN_FOLDER, OPEN_DOC],
  },
  {
    // M6-8H：设置页「插件」页签——宿主管理面（启停 / 逐项授权 / 未准入原因 + 安全模式
    // 两个入口）。列表来自 mock 的 `app.pluginList`；准入快照保持空，贡献面不进基线。
    name: "36-settings-plugins",
    viewports: ["wide", "narrow"],
    ready: `#root > div`,
    actions: [
      OPEN_VAULT,
      { js: `__vr.click(__vr.byLabel("设置"))`, ready: `[data-modal]` },
      {
        js: `__vr.click(document.querySelector('[data-settings-control="nav-plugins"]'))`,
        // 列表是异步拉的：等第一行插件出现再拍（否则拍到「正在读取插件列表…」）
        ready: `[data-plugin-id]`,
      },
    ],
  },
  {
    // v0.16.6：插件页空态指引（插件位置 / 启用状态 / 零插件可用）+ 重新读取按钮。
    name: "36b-settings-plugins-empty",
    mode: "no-plugins",
    viewports: ["wide", "narrow"],
    ready: `#root > div`,
    actions: [
      OPEN_VAULT,
      { js: `__vr.click(__vr.byLabel("设置"))`, ready: `[data-settings-control="nav-plugins"]` },
      {
        js: `__vr.click(document.querySelector('[data-settings-control="nav-plugins"]'))`,
        ready: `[data-testid="plugins-empty"]`,
        wait: 300,
      },
    ],
  },
];

/** 视口档位：设计基线评审视口 + 窄屏降级验收视口。 */
export const VIEWPORTS = [
  { name: "wide", width: 1200, height: 800, deviceScaleFactor: 2 },
  { name: "narrow", width: 800, height: 560, deviceScaleFactor: 2 },
  // M4 补拍：1440/1024 长期基线缺口（此前从未拍过）
  { name: "large", width: 1440, height: 900, deviceScaleFactor: 2 },
  { name: "medium", width: 1024, height: 768, deviceScaleFactor: 2 },
];

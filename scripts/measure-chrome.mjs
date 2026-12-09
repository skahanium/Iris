#!/usr/bin/env node
// 真实应用窗口的系统 chrome 几何测量：顶栏高度 + macOS 红绿灯中心（自动识别浅/深主题）。
//
// 为什么需要它：红绿灯由 **macOS AppKit 绘制**，位置由 `tauri.conf.json` 的
// `trafficLightPosition` 在**窗口创建时**决定，运行时无 API 可改；headless 视觉回归
// 与 jsdom 都看不见它。v0.9.0 把顶栏从 38px 放宽到 44px 时 `y` 忘了跟，实测灯偏上
// 3.50 CSS px——门禁 28 步、59 张基线、655 个测试对此**完全无感**，只有人眼能看出来。
// 这是「系统 chrome 错位」唯一的机械发现手段，故固化为脚本。
//
// 用法：
//   node scripts/measure-chrome.mjs <窗口截图.png> [--assert] [--json]
//     --assert  |灯中心 − 栏中心| ≤ 1 CSS px，不满足则 exit 1（验收用）
//     --json    只输出 JSON（供其他脚本消费）
//
// 截图由 scripts/accept-chrome-geometry.sh 采集（真实应用 + screencapture）。
// 零新增依赖：PNG 解码复用 scripts/visual-regression/png.mjs。
//
// 判据（沿用 v0.2.4）：|灯中心 − 栏中心| ≤ 1 CSS px。
// 换算：scale = 顶栏图像像素高 / `--topbar-h`（从 tokens.css 读，不写死）。

import { readFileSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";

import { decodePng } from "./visual-regression/png.mjs";

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const TOLERANCE_CSS_PX = 1;

const argv = process.argv.slice(2);
const pngPath = argv.find((a) => !a.startsWith("--"));
const ASSERT = argv.includes("--assert");
const JSON_ONLY = argv.includes("--json");

if (!pngPath) {
  console.error("用法：node scripts/measure-chrome.mjs <窗口截图.png> [--assert] [--json]");
  process.exit(2);
}

/** 从 tokens.css 读 `--topbar-h`（px），不写死——顶栏改了这里自动跟。 */
function readTopbarHeight() {
  const css = readFileSync(resolve(ROOT, "src/design/tokens.css"), "utf8");
  const m = css.match(/--topbar-h\s*:\s*([0-9.]+)px/);
  if (!m) throw new Error("tokens.css 里找不到 --topbar-h");
  return Number(m[1]);
}

/** 从 tauri.conf.json 读 trafficLightPosition.y（只用于报告建议值，不参与判定）。 */
function readConfiguredY() {
  try {
    const conf = JSON.parse(readFileSync(resolve(ROOT, "src-tauri/tauri.conf.json"), "utf8"));
    return conf?.app?.windows?.[0]?.trafficLightPosition?.y ?? null;
  } catch {
    return null;
  }
}

const TOPBAR_CSS_PX = readTopbarHeight();
const png = decodePng(readFileSync(pngPath));
const { width, height, channels, data } = png;
const px = (x, y) => {
  const i = (y * width + x) * channels;
  return [data[i], data[i + 1], data[i + 2]];
};
const near = (a, b, tol) =>
  Math.abs(a[0] - b[0]) <= tol && Math.abs(a[1] - b[1]) <= tol && Math.abs(a[2] - b[2]) <= tol;

const THEMES = {
  light: { shell: [230, 226, 218], paper: [254, 253, 251] },
  dark: { shell: [23, 24, 26], paper: [42, 43, 48] },
};

// 探测列取窗口中部偏右：避开左侧红绿灯与右侧标签/按钮
const probeX = Math.round(width * 0.55);
const isOpaque = (y) => data[(y * width + probeX) * channels + 3] === 255;

// 窗口内容顶边：第一行不透明（窗口阴影与圆角之外）
let topY = -1;
for (let y = 0; y < Math.min(height, 400); y += 1) {
  if (isOpaque(y)) {
    topY = y;
    break;
  }
}
if (topY < 0) fail("找不到不透明内容行——截图里没有应用窗口？");

// 主题：顶栏那一段的底色
const mid = px(probeX, topY + 20);
const theme = near(mid, THEMES.dark.shell, 8)
  ? "dark"
  : near(mid, THEMES.light.shell, 8)
    ? "light"
    : null;
if (!theme) fail(`顶栏颜色 ${mid} 不匹配任何主题的 --shell（浅 #e6e2da / 深 #17181a）`);
const { shell, paper } = THEMES[theme];

// 顶栏本体顶边：同一列上第一次出现 --shell 底色。
// **不能**直接从窗口顶边开始找 paper——macOS 深色窗口顶部有一条 1px 高光线
// （实测 [46,47,49]，比 --shell 与 --paper 都亮），它的 RGB 与 --paper 的差恰好落在
// 容差内（4/4/1），从顶边扫会把它误判成「顶栏底边」，算出顶栏高度 0。
let barTopY = -1;
for (let y = topY; y < Math.min(height, topY + 400); y += 1) {
  if (near(px(probeX, y), shell, 8)) {
    barTopY = y;
    break;
  }
}
if (barTopY < 0) fail("找不到顶栏（--shell 底色）");
// 截图区域必须对齐窗口左上角：窗口顶边与顶栏本体顶边只差那条高光线。
// 阈值给 16 图像像素（2x 下 8 CSS px）——scale 此时还没算出来，用绝对像素更稳。
if (barTopY - topY > 16) {
  fail(
    `截图区域没有对齐窗口左上角：窗口顶边 y=${topY}，顶栏本体 y=${barTopY}` +
      "（请确认 screencapture -R 的区域等于窗口几何）",
  );
}

// 顶栏底边：顶栏本体之后第一次出现 --paper
let barBottomY = -1;
for (let y = barTopY + 1; y < Math.min(height, barTopY + 400); y += 1) {
  if (near(px(probeX, y), paper, 4)) {
    barBottomY = y;
    break;
  }
}
if (barBottomY < 0) fail("找不到顶栏底边（--shell → --paper 的边界）");

// 顶栏**带**= 窗口顶边 → 顶栏底边（那条高光线在视觉上属于顶栏带）
const barH = barBottomY - topY;
const barCenter = topY + barH / 2;
const scale = barH / TOPBAR_CSS_PX;


/*
 * 红绿灯：顶栏带内左上角按色相分三簇。
 *
 * 判据必须**容忍亮度渐变**——macOS 的灯是一个带上下渐变的圆盘（下半更暗）：
 * 关闭灯实测从 `[222,106,94]`（上）渐变到 `[185,95,86]`（下）。早先的判据
 * `r > 200 && g < 150 && b < 150` 只认上半，下半整片被丢，包围盒下沿少 12 个
 * 图像像素、中心被拉高 3 CSS px——**测出来的「偏上 1.5px」是判据的错，不是灯的错**
 * （同一张截图换判据后是 +0.25 CSS px）。
 * 另一处脆弱：黄色灯的抗锯齿边 `[203,149,57]` 会被红色判据误收（r>200 / g<150 / b<150
 * 全中），把关闭灯的包围盒横向撑到 72px。
 * 故改用**色相差**判据，并只在顶栏带内扫描（排除正文里的朱砂左槽线等）。
 */
// 关闭灯是**带蓝的**朱红（实测 b ≈ 86–104）；黄色灯的暗边 `[167,93,0]` 蓝通道接近 0，
// 只靠 r−g / r−b 会混进来把包围盒横向撑到 73px，故加 b >= 50 把它们挡掉。
const isRed = (r, g, b) => r >= 150 && r - g >= 70 && b >= 50 && r - b >= 40;
const isYellow = (r, g, b) => r >= 150 && g >= 120 && b <= 140 && g - b >= 60 && r - g < 70;
const isGreen = (r, g, b) => g >= 120 && g - r >= 40 && g - b >= 40;

const clusters = { close: [], minimize: [], zoom: [] };
for (let y = topY; y < barBottomY; y += 1) {
  for (let x = 0; x < Math.min(width, 300); x += 1) {
    const [r, g, b] = px(x, y);
    if (isRed(r, g, b)) clusters.close.push([x, y]);
    else if (isYellow(r, g, b)) clusters.minimize.push([x, y]);
    else if (isGreen(r, g, b)) clusters.zoom.push([x, y]);
  }
}
const box = (pts) => {
  if (!pts.length) return null;
  const xs = pts.map((p) => p[0]);
  const ys = pts.map((p) => p[1]);
  const x0 = Math.min(...xs);
  const x1 = Math.max(...xs);
  const y0 = Math.min(...ys);
  const y1 = Math.max(...ys);
  return { x0, x1, y0, y1, cx: (x0 + x1) / 2, cy: (y0 + y1) / 2, w: x1 - x0 + 1, h: y1 - y0 + 1 };
};

const close = box(clusters.close);
if (!close) fail("左上角检不出红色关闭灯——截图是 macOS 应用窗口吗？");

/*
 * 自检：三个灯是同一排、同一尺寸的圆盘，y 范围必须一致。
 * 这条断言就是为上面那次判据事故加的——早先的判据只认出灯的上半（r > 200），
 * 关闭灯的包围盒下沿少 12 个图像像素、中心被拉高 3 CSS px，**测出「偏上 1.5px」
 * 这个并不存在的错位**；三个灯的 y 范围不一致正是它的指纹。
 */
const boxes = [close, box(clusters.minimize), box(clusters.zoom)].filter(Boolean);
if (boxes.length === 3) {
  const ys = boxes.map((b) => b.cy);
  if (Math.max(...ys) - Math.min(...ys) > 2) {
    fail(
      `三个灯的 y 中心不一致（${ys.map((v) => v.toFixed(1)).join(" / ")}）——` +
        "分簇判据很可能漏掉了灯的暗部，测量结果不可信",
    );
  }
}

const deltaImage = close.cy - barCenter;
const deltaCss = deltaImage / scale;
const configuredY = readConfiguredY();
// tao `inset_traffic_lights`：灯中心距窗口顶 = trafficLightPosition.y − 2.5
const predictedCenterFromTop = configuredY === null ? null : (configuredY - 2.5) * scale;
const measuredCenterFromTop = close.cy - topY;

const result = {
  png: pngPath,
  size: `${width}x${height}`,
  theme,
  topbar: {
    cssPx: TOPBAR_CSS_PX,
    imagePx: barH,
    scale: Number(scale.toFixed(3)),
    topY,
    bodyTopY: barTopY,
    bottomY: barBottomY,
    centerY: Number(barCenter.toFixed(2)),
  },
  lights: {
    close: close && {
      w: close.w,
      h: close.h,
      cx: Number(close.cx.toFixed(2)),
      cy: Number(close.cy.toFixed(2)),
    },
    minimize: box(clusters.minimize),
    zoom: box(clusters.zoom),
  },
  deltaCssPx: Number(deltaCss.toFixed(2)),
  direction: deltaCss < 0 ? "偏上" : deltaCss > 0 ? "偏下" : "居中",
  configuredY,
  // 实测「灯中心距窗口顶」与 tao 常量预测值之差——用来验证常量本身是否还成立
  centerFromTop: {
    measuredCssPx: Number((measuredCenterFromTop / scale).toFixed(2)),
    predictedCssPx: predictedCenterFromTop === null ? null : Number((predictedCenterFromTop / scale).toFixed(2)),
  },
  toleranceCssPx: TOLERANCE_CSS_PX,
  ok: Math.abs(deltaCss) <= TOLERANCE_CSS_PX,
};

function fail(msg) {
  console.error(`!! ${msg}`);
  process.exit(2);
}

if (JSON_ONLY) {
  console.log(JSON.stringify(result, null, 2));
  process.exit(result.ok ? 0 : 1);
}

console.log(`截图 ${width}×${height} · 主题 ${theme}`);
console.log(`顶栏：${barH} 图像像素 / ${TOPBAR_CSS_PX} CSS px → scale ${scale.toFixed(3)}`);
console.log(
  `  窗口顶边 y=${topY} · 顶栏本体 y=${barTopY}` +
    (barTopY > topY ? `（前 ${barTopY - topY} 行是 macOS 深色窗口的顶部高光线）` : "") +
    ` · 底边 y=${barBottomY} · 栏中心 y=${barCenter.toFixed(1)}`,
);
for (const [name, pts] of Object.entries(clusters)) {
  const b = box(pts);
  console.log(
    b
      ? `  ${name.padEnd(9)} ${b.w}×${b.h}px  中心 (${b.cx.toFixed(1)}, ${b.cy.toFixed(1)})  y[${b.y0},${b.y1}]`
      : `  ${name.padEnd(9)} 未检出`,
  );
}
console.log("");
console.log(
  `灯中心 y=${close.cy.toFixed(1)} vs 栏中心 y=${barCenter.toFixed(1)} → 偏差 ${deltaCss.toFixed(2)} CSS px（${result.direction}）`,
);
console.log(
  `trafficLightPosition.y = ${configuredY ?? "?"}；灯中心距窗口顶实测 ${result.centerFromTop.measuredCssPx} CSS px，` +
    `tao 常量预测 ${result.centerFromTop.predictedCssPx ?? "?"}（= y − 2.5）`,
);
if (configuredY !== null && !result.ok) {
  console.log(`→ 要让灯居中需 y = ${(configuredY + deltaCss).toFixed(1)}`);
}
console.log(
  `判据：|偏差| ≤ ${TOLERANCE_CSS_PX} CSS px → ${result.ok ? "通过" : "不通过"}`,
);

process.exit(ASSERT && !result.ok ? 1 : 0);

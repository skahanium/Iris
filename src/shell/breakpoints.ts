// 响应式断点的单一来源（值被 check-design-consistency.sh 规则 2 逐文件对拍）。
//
// 断点值必须同时出现在 JS（useMediaQuery）与 CSS（@media）里，而 CSS 无法读取
// JS 常量、也无法在 @media 里用自定义属性。这里给出 JS 侧常量；对拍由
// `check-design-consistency.sh` 的规则 2 承担（v0.10.2 订正：原注释指向一个
// 从未存在的 `breakpoints.test.ts`，属注释失真，debt C20）。
//
// **设置面板专享断点 720px** 不在本文件：它是设置浮层的内部布局分档（两栏 → 单栏），
// 不影响三栏主壳，故由 `SettingsPanel.module.css` 的 @media 与规则 2 的白名单
// （`allowed = {narrow, compact, 720}`）共同登记，不提升为应用级断点。

/** ≤880px：右侧面板自动收起且开关禁用（spec §3.5 窄屏契约）。 */
export const NARROW_MAX = 880;

/**
 * ≤520px：侧栏自动收起。
 *
 * 此前无此断点：侧栏最小 160 + 正文最小 360 = 520px，窗口再窄必然横向溢出。
 * 窄屏下左栏从不自动收起（只有右栏会），用户必须手动收。
 */
export const COMPACT_MAX = 520;

/** 侧栏最小 / 最大宽度（spec §3.5：160–480px）。 */
export const SIDEBAR_MIN = 160;
export const SIDEBAR_MAX = 480;

/** 右栏最小 / 最大宽度（spec §3.5：200–420px）。 */
export const PANEL_MIN = 200;
export const PANEL_MAX = 420;

/** 三栏争宽时正文至少保留的宽度。 */
export const CONTENT_MIN = 360;

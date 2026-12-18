// v0.12.20：IME 组合态是模块级 wall-clock 状态（src/shared/ime.ts）——跨用例残留会让
// 后续用例的 Esc / 快捷键被宽限窗口吞掉（实测全量跑偶发红、单跑绿）。每个用例前归零。
import { beforeEach } from "vitest";
import { resetImeStateForTests } from "./shared/ime";

beforeEach(() => {
  resetImeStateForTests();
});

// Vitest 全局设置：补齐 jsdom 未实现的文本度量 API。
// CM6 的 widget 测量会调用 Range.getClientRects；jsdom 缺省实现会抛错，
// 污染无关测试。这里返回空矩形集合，只影响纯 DOM 测试，不影响真实应用。
//
// mermaid 渲染需要 SVG 文本度量（getBBox / getComputedTextLength 等），
// jsdom 同样未实现：补确定性桩值，使真实渲染路径可在测试中跑通。
//
// matchMedia：当前 jsdom 环境**完全没有** window.matchMedia（实测 typeof 为
// "undefined"）。useMediaQuery 有 typeof 守卫所以既有测试通过，但任何直接读
// matchMedia 的代码（含 prefers-reduced-motion 判断）都会拿到 undefined 或抛错。
// 这里补一个恒不匹配的桩：结果与既有守卫路径一致（narrow 恒为 false），不改变
// 任何现有断言，只是把「缺失」换成「确定的 false」。
//
// 刻意**不**补 ResizeObserver：FileTree.tsx:143 依赖 `typeof ResizeObserver ===
// "undefined"` 走 600px 回退；加桩会让 wrapHeight 变成 jsdom 的 clientHeight=0，
// 反而改变既有行为。

if (typeof Range !== "undefined" && !Range.prototype.getClientRects) {
  Range.prototype.getClientRects = function getClientRects() {
    return Object.assign([], { item: () => null }) as unknown as DOMRectList;
  };
}

if (typeof Range !== "undefined" && !Range.prototype.getBoundingClientRect) {
  Range.prototype.getBoundingClientRect = function getBoundingClientRect() {
    return {
      x: 0,
      y: 0,
      width: 0,
      height: 0,
      top: 0,
      right: 0,
      bottom: 0,
      left: 0,
      toJSON: () => ({}),
    } as DOMRect;
  };
}

type SvgProto = Record<string, unknown>;

const svgProto: SvgProto | undefined =
  typeof SVGElement === "undefined"
    ? undefined
    : (SVGElement.prototype as unknown as SvgProto);

function stubRect(width: number, height: number): DOMRect {
  return {
    x: 0,
    y: 0,
    width,
    height,
    top: 0,
    right: width,
    bottom: height,
    left: 0,
    toJSON: () => ({}),
  } as DOMRect;
}

if (svgProto) {
  if (typeof svgProto.getBBox !== "function") {
    svgProto.getBBox = function getBBox(): DOMRect {
      return stubRect(120, 24);
    };
  }
  if (typeof svgProto.getComputedTextLength !== "function") {
    svgProto.getComputedTextLength = function getComputedTextLength(): number {
      return 120;
    };
  }
  if (typeof svgProto.getScreenCTM !== "function") {
    svgProto.getScreenCTM = function getScreenCTM() {
      return { a: 1, b: 0, c: 0, d: 1, e: 0, f: 0 };
    };
  }
  if (typeof svgProto.getCTM !== "function") {
    svgProto.getCTM = function getCTM() {
      return { a: 1, b: 0, c: 0, d: 1, e: 0, f: 0 };
    };
  }
}

if (typeof window !== "undefined" && typeof window.matchMedia !== "function") {
  type LegacyMql = {
    matches: boolean;
    media: string;
    onchange: null;
    addEventListener: () => void;
    removeEventListener: () => void;
    addListener: () => void;
    removeListener: () => void;
    dispatchEvent: () => boolean;
  };
  window.matchMedia = function matchMedia(query: string): MediaQueryList {
    const mql: LegacyMql = {
      // v0.6.0 S7：prefers-color-scheme 由测试通过 window.__irisPrefersDark 控制
      // （缺省 false = 浅色，与既有守卫路径一致）；其余查询恒不匹配。
      matches: query.includes("prefers-color-scheme: dark")
        ? (window as unknown as { __irisPrefersDark?: boolean }).__irisPrefersDark === true
        : false,
      media: query,
      onchange: null,
      addEventListener: () => undefined,
      removeEventListener: () => undefined,
      addListener: () => undefined,
      removeListener: () => undefined,
      dispatchEvent: () => false,
    };
    return mql as unknown as MediaQueryList;
  };
}

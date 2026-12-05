// Vitest 全局设置：补齐 jsdom 未实现的文本度量 API。
// CM6 的 widget 测量会调用 Range.getClientRects；jsdom 缺省实现会抛错，
// 污染无关测试。这里返回空矩形集合，只影响纯 DOM 测试，不影响真实应用。
//
// mermaid 渲染需要 SVG 文本度量（getBBox / getComputedTextLength 等），
// jsdom 同样未实现：补确定性桩值，使真实渲染路径可在测试中跑通。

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

// Vitest 全局设置：补齐 jsdom 未实现的文本度量 API。
// CM6 的 widget 测量会调用 Range.getClientRects；jsdom 缺省实现会抛错，
// 污染无关测试。这里返回空矩形集合，只影响纯 DOM 测试，不影响真实应用。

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

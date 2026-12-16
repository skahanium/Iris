// v0.12.12 / B5-C：内容相等时复用旧引用，避免 DocEditor facet 每次刷新都重建装饰。
import { describe, expect, it } from "vitest";
import { sameLinkViewMap, sameStringMap, sameStringSet } from "../linkRefs";
import type { LinkView } from "../../editor/linkViews";

function view(over: Partial<LinkView> = {}): LinkView {
  return {
    raw: "[x](b.md)",
    kind: "doc",
    status: "ok",
    snapshot: "x",
    sourceDoc: "a.md",
    sourceBlock: "#1/¶1",
    sourceTitle: "a",
    targetDoc: "b.md",
    targetBlock: null,
    title: "b",
    ...over,
  };
}

describe("linkRefs", () => {
  it("sameStringSet：相等（含空集与不同插入序）为真，差一项为假", () => {
    expect(sameStringSet(new Set(), new Set())).toBe(true);
    expect(sameStringSet(new Set(["a", "b"]), new Set(["b", "a"]))).toBe(true);
    expect(sameStringSet(new Set(["a"]), new Set(["b"]))).toBe(false);
    expect(sameStringSet(new Set(["a"]), new Set(["a", "b"]))).toBe(false);
  });

  it("sameStringMap：值不同/少键为假", () => {
    expect(sameStringMap(new Map([["a", "1"]]), new Map([["a", "1"]]))).toBe(true);
    expect(sameStringMap(new Map([["a", "1"]]), new Map([["a", "2"]]))).toBe(false);
    expect(sameStringMap(new Map(), new Map([["a", "1"]]))).toBe(false);
  });

  it("sameLinkViewMap：字段含 content 全部比对", () => {
    const a = new Map([["[x](b.md)", view()]]);
    expect(sameLinkViewMap(a, new Map([["[x](b.md)", view()]]))).toBe(true);
    expect(sameLinkViewMap(a, new Map([["[x](b.md)", view({ title: "c" })]]))).toBe(false);
    expect(sameLinkViewMap(a, new Map([["[x](b.md)", view({ content: "new" })]]))).toBe(false);
    expect(sameLinkViewMap(a, new Map([["[x](b.md)", view({ content: "new" })], ["k", view({ raw: "k" })]]))).toBe(false);
  });
});

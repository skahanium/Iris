// v0.15.1：外壳滚动锁的契约守卫。
//
// 触控板双指滑到内层滚动容器边界后，滚动链曾一路传到根视口并触发弹性过滚——整页连同
// 顶栏 / 状态栏被拖出视口。jsdom 没有布局与滚动，行为本身无法在单测里复现（真机触控板
// 手势是唯一触发路径，鼠标滚轮与 CDP 合成事件都不触发），所以这里守卫的是**让它不可能
// 发生的 CSS 结构**：
//   1. 根视口不可滚（html / body `overflow: hidden`）且不做弹性过滚；
//   2. 通配规则让任何元素的滚动链终止、不弹性过滚——新增滚动容器自动被覆盖；
//   3. 没有任何规则把滚动链或弹性过滚重新打开。
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { describe, expect, it } from "vitest";

const css = readFileSync(resolve(process.cwd(), "src/design/tokens.css"), "utf8");

interface Block {
  selector: string;
  body: string;
}

/** 极简 CSS 块解析：去掉注释后按 `选择器 { 声明 }` 切块（本文件只需处理平铺规则）。 */
function blocks(source: string): Block[] {
  const stripped = source.replace(/\/\*[\s\S]*?\*\//g, "");
  return [...stripped.matchAll(/([^{}]+)\{([^{}]*)\}/g)].map((m) => ({
    selector: m[1].trim().replace(/\s+/g, " "),
    body: m[2],
  }));
}

function declarationsOf(selector: string): Map<string, string> {
  const block = blocks(css).find((b) => b.selector === selector);
  return new Map(
    (block?.body ?? "")
      .split(";")
      .map((d) => d.trim())
      .filter(Boolean)
      .map((d) => {
        const [prop, ...rest] = d.split(":");
        return [prop.trim(), rest.join(":").trim()] as const;
      }),
  );
}

describe("外壳滚动锁（v0.15.1）", () => {
  it("根视口对用户不可滚：html / body overflow hidden", () => {
    expect(declarationsOf("html, body").get("overflow")).toBe("hidden");
  });

  it("根视口不做弹性过滚：html / body overscroll-behavior none", () => {
    expect(declarationsOf("html, body").get("overscroll-behavior")).toBe("none");
  });

  it("通配规则终止一切滚动链（新增滚动容器自动覆盖）", () => {
    const universal = blocks(css).find((b) => b.selector === "*, *::before, *::after");
    expect(universal?.body).toMatch(/overscroll-behavior:\s*none/);
  });

  it("没有任何规则把滚动链或弹性过滚重新打开", () => {
    const offenders = blocks(css).filter((b) =>
      /overscroll-behavior[^;]*:\s*(auto|contain)/.test(b.body),
    );
    expect(offenders.map((b) => b.selector)).toEqual([]);
  });
});

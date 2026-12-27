import { describe, expect, it } from "vitest";

// 语料 schema 版本门禁（v0.12.0 S4）：tests/corpus 下所有 JSON 必须声明
// `syntax_version: 3`（块模型 + 语法 IR），否则说明语料未随 spec v0.49 重生成。
//
// 用 `import.meta.glob` 而非 node:fs：与仓库既有 `?raw` 静态导入同一条 Vite 链路，
// 且不触发 check-boundaries R2 对 `node:*` 的限制。

const rawFiles = import.meta.glob("../../../tests/corpus/*.json", {
  eager: true,
  query: "?raw",
  import: "default",
}) as Record<string, string>;

describe("语料 schema v3", () => {
  const entries = Object.entries(rawFiles);

  it("扫描到全部语料文件", () => {
    expect(entries.length).toBeGreaterThanOrEqual(20);
  });

  it("每个语料文件都声明 syntax_version: 3", () => {
    for (const [path, raw] of entries) {
      const parsed = JSON.parse(raw) as { syntax_version?: number };
      expect(parsed.syntax_version, path).toBe(3);
    }
  });

  it("md 族 expected 同时含 blocks / constructs / masks", () => {
    for (const [path, raw] of entries) {
      if (!path.endsWith(".expected.json")) continue;
      const parsed = JSON.parse(raw) as Record<string, unknown>;
      expect(Array.isArray(parsed.blocks), path).toBe(true);
      expect(Array.isArray(parsed.constructs), path).toBe(true);
      expect(Array.isArray(parsed.masks), path).toBe(true);
      expect(Array.isArray(parsed.diagnostics), path).toBe(true);
    }
  });

  it("case 族保留各自的 version 字段", () => {
    for (const [path, raw] of entries) {
      if (path.endsWith(".expected.json")) continue;
      const parsed = JSON.parse(raw) as { version?: number };
      expect(typeof parsed.version, path).toBe("number");
    }
  });
});

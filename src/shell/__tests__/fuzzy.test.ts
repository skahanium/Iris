import { describe, expect, it } from "vitest";
import { readdirSync } from "node:fs";
import { join } from "node:path";
import { env } from "node:process";
import { fuzzyFilter, fuzzyScore, isSubsequence } from "../fuzzy";

describe("fuzzyScore", () => {
  it("前缀命中有基础分，无匹配返回 null", () => {
    const hit = fuzzyScore("abc", "abc.md".replace(/\.md$/, ""));
    expect(hit).not.toBeNull();
    expect(hit!.indices).toEqual([0, 1, 2]);
    expect(fuzzyScore("xyz", "abc")).toBeNull();
    expect(fuzzyScore("cba", "abc")).toBeNull(); // 顺序敏感
  });

  it("子序列匹配（跳字符）但受跨度惩罚", () => {
    const spread = fuzzyScore("abc", "a_b_c");
    const tight = fuzzyScore("abc", "abc");
    expect(spread).not.toBeNull();
    expect(tight!.score).toBeGreaterThan(spread!.score);
  });

  it("基名命中加权：同命中数下基名匹配得分更高", () => {
    const inBase = fuzzyScore("note", "dir/note");
    const inDir = fuzzyScore("note", "note/file");
    expect(inBase!.score).toBeGreaterThan(inDir!.score);
  });

  it("连续命中加权", () => {
    const consecutive = fuzzyScore("ab", "ab-cd");
    const scattered = fuzzyScore("ab", "a-b-c");
    expect(consecutive!.score).toBeGreaterThan(scattered!.score);
  });

  it("词边界命中加权（/ - _ 空格 驼峰）", () => {
    // 单字符对照，剔除跨度惩罚干扰：边界命中（beta）> 词中命中（cab）
    const boundary = fuzzyScore("b", "beta");
    const mid = fuzzyScore("b", "cab");
    expect(boundary!.score).toBeGreaterThan(mid!.score);
  });

  it("NFD 候选（macOS 文件名）高亮映射回原串下标", () => {
    // "x́abc" 原串 5 码元；NFC 后 4 字符——命中 bc 必须映射回原串 3,4（非 2,3）
    const nfd = "x\u{0301}abc";
    const hit = fuzzyScore("bc", nfd);
    expect(hit).not.toBeNull();
    expect(hit!.indices).toEqual([3, 4]);
    // 组合簇命中映射到簇首
    const hit2 = fuzzyScore("x", nfd);
    expect(hit2!.indices).toEqual([0]);
  });
});

describe("fuzzyFilter", () => {
  it("排序：分数降序、同分短者优先、截断前 50", () => {
    const docs = ["alpha.md", "alp.md", "a-l-p-h-a.md", "zzz.md"].map((rel_path) => ({
      rel_path,
    }));
    const r = fuzzyFilter("alp", docs, (d) => d.rel_path.replace(/\.md$/, ""));
    expect(r.length).toBe(3);
    expect(r[0].item.rel_path).toBe("alp.md"); // 精确前缀 + 短
    expect(r.map((x) => x.item.rel_path)).not.toContain("zzz.md");

    const many = Array.from({ length: 120 }, (_, i) => ({ rel_path: `x${i}y.md` }));
    const capped = fuzzyFilter("xy", many, (d) => d.rel_path.replace(/\.md$/, ""));
    expect(capped.length).toBe(50);
  });

  it("2k 路径全量评分 < 50ms", () => {
    const docs = Array.from({ length: 2000 }, (_, i) => ({
      rel_path: `分类${i % 20}/文献-${i}-标题.md`,
    }));
    const t0 = performance.now();
    const r = fuzzyFilter("文献12", docs, (d) => d.rel_path.replace(/\.md$/, ""));
    const elapsed = performance.now() - t0;
    console.log(`2k 路径 ⌘P 全量评分耗时：${elapsed.toFixed(2)}ms`);
    expect(r.length).toBeGreaterThan(0);
    expect(elapsed).toBeLessThan(50);
  });
});

describe("真实 vault 路径（IRIS_PERF_VAULT 门控）", () => {
  it("2000 真实路径 ⌘P 评分 < 50ms", () => {
    const vault = env.IRIS_PERF_VAULT;
    if (!vault) {
      console.log("跳过：未设置 IRIS_PERF_VAULT");
      return;
    }
    // 读取真实生成的路径
    const docs: Array<{ rel_path: string }> = [];
    const walk = (dir: string, prefix: string) => {
      for (const e of readdirSync(dir, { withFileTypes: true })) {
        if (e.name.startsWith(".")) continue;
        const rel = prefix ? `${prefix}/${e.name}` : e.name;
        if (e.isDirectory()) walk(join(dir, e.name), rel);
        else if (e.name.endsWith(".md")) docs.push({ rel_path: rel });
      }
    };
    walk(vault, "");
    expect(docs.length).toBeGreaterThanOrEqual(2000);
    const t0 = performance.now();
    const r = fuzzyFilter("note-0012", docs, (d) => d.rel_path.replace(/\.md$/, ""));
    const elapsed = performance.now() - t0;
    console.log(`真实 ${docs.length} 路径 ⌘P 评分耗时：${elapsed.toFixed(2)}ms`);
    expect(r.length).toBeGreaterThan(0);
    expect(elapsed).toBeLessThan(50);
  });
});

describe("isSubsequence", () => {
  it("小写 NFC 子序列判定", () => {
    expect(isSubsequence("ok", "OpenKeep")).toBe(true);
    expect(isSubsequence("ko", "OpenKeep")).toBe(false);
    expect(isSubsequence("", "任意")).toBe(true);
    expect(isSubsequence("关于", "关于 Iris")).toBe(true);
  });
});

import { describe, expect, it } from "vitest";
import {
  fuzzyFilter,
  fuzzyFilterTerms,
  fuzzyScore,
  fuzzyScoreTerms,
  isSubsequence,
} from "../fuzzy";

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

  it("韩文 NFD、希腊 final sigma、astral 查询与高亮", () => {
    const koreanNfd = "\u1100\u1161";
    expect(fuzzyScore("가", koreanNfd)).not.toBeNull();
    expect(isSubsequence("가", koreanNfd)).toBe(true);

    expect(fuzzyScore("ος", "ΟΣ")).not.toBeNull();

    const astral = "😀abc";
    const hit = fuzzyScore("bc", astral);
    expect(hit).not.toBeNull();
    expect(hit!.indices).toEqual([3, 4]);
    expect(isSubsequence("😀", astral)).toBe(true);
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

  it("2k 路径全量评分 < 50ms（取 5 次最小值，压掉测试机噪声）", () => {
    const docs = Array.from({ length: 2000 }, (_, i) => ({
      rel_path: `分类${i % 20}/文献-${i}-标题.md`,
    }));
    // 预热一次（JIT/缓存），再取 5 次最小值：微基准在并行负载下波动大，
    // 单次采样会偶发超时（v0.29 自检：门禁 flaky）。
    fuzzyFilter("文献12", docs, (d) => d.rel_path.replace(/\.md$/, ""));
    let best = Infinity;
    for (let i = 0; i < 5; i += 1) {
      const t0 = performance.now();
      fuzzyFilter("文献12", docs, (d) => d.rel_path.replace(/\.md$/, ""));
      best = Math.min(best, performance.now() - t0);
    }
    console.log(`2k 路径 ⌘P 全量评分 5 次最小耗时：${best.toFixed(2)}ms`);
    const r = fuzzyFilter("文献12", docs, (d) => d.rel_path.replace(/\.md$/, ""));
    expect(r.length).toBeGreaterThan(0);
    expect(best).toBeLessThan(50);
  });
});

describe("fuzzyScoreTerms / fuzzyFilterTerms（v0.11.19 统一搜索文档区的按词匹配）", () => {
  it("按空白拆词、各词 AND：`知识 图谱` 命中「知识图谱」，整串匹配则做不到", () => {
    // 整串匹配把空格当成要逐字命中的字符——原筛选框「各词 AND」的语义在整串匹配下丢失
    expect(fuzzyScore("知识 图谱", "知识图谱")).toBeNull();
    const hit = fuzzyScoreTerms(["知识", "图谱"], [], "知识图谱");
    expect(hit).not.toBeNull();
    expect(hit!.indices).toEqual([0, 1, 2, 3]); // 各词命中下标取并集、升序
    // 任一词不命中即落选
    expect(fuzzyScoreTerms(["知识", "管理"], [], "知识图谱")).toBeNull();
  });

  it("排除词沿用文件树筛选语法的判据：子串命中即落选，`~` 前缀为子序列", () => {
    expect(fuzzyScoreTerms(["a"], ["lph"], "dir/alpha")).toBeNull();
    expect(fuzzyScoreTerms(["a"], ["zzz"], "dir/alpha")).not.toBeNull();
    expect(fuzzyScoreTerms(["a"], ["~dha"], "dir/alpha")).toBeNull(); // d…h…a 是子序列
    expect(fuzzyScoreTerms(["a"], ["~ahd"], "dir/alpha")).not.toBeNull(); // a…h…d 不是
  });

  it("正向词的 `~` 前缀冗余（子序列本就是匹配方式），照常匹配且不进高亮", () => {
    const hit = fuzzyScoreTerms(["~gma"], [], "gamma");
    expect(hit).not.toBeNull();
    expect(hit!.indices).toEqual([0, 2, 4]); // g…m…a（gamma 的 m 在下标 2）
  });

  it("纯排除查询（无正向词）：未被排除的候选以 0 分命中", () => {
    expect(fuzzyScoreTerms([], ["beta"], "gamma")).toEqual({ score: 0, indices: [] });
    expect(fuzzyScoreTerms([], ["beta"], "beta")).toBeNull();
  });

  it("fuzzyFilterTerms：排序同 fuzzyFilter（分数降序、同分短者优先）", () => {
    const docs = ["知识管理/图谱.md", "知识/图谱.md", "知识.md", "图谱-知识.md", "知识图谱.md"].map(
      (rel_path) => ({ rel_path }),
    );
    const r = fuzzyFilterTerms(["知识", "图谱"], [], docs, (d) => d.rel_path.replace(/\.md$/, ""));
    const paths = r.map((x) => x.item.rel_path);
    // 「知识」不含「图谱」，AND 落选
    expect(paths).toHaveLength(4);
    expect(paths).not.toContain("知识.md");
    // 同分（24）：「知识/图谱」比「知识管理/图谱」短，排前
    expect(paths.indexOf("知识/图谱.md")).toBeLessThan(paths.indexOf("知识管理/图谱.md"));
  });

  it("2k 路径双词评分 < 50ms（候选只归一化一次；取 5 次最小值压掉测试机噪声）", () => {
    const docs = Array.from({ length: 2000 }, (_, i) => ({
      rel_path: `分类${i % 20}/文献-${i}-标题.md`,
    }));
    const textOf = (d: { rel_path: string }) => d.rel_path.replace(/\.md$/, "");
    fuzzyFilterTerms(["文献", "标题"], [], docs, textOf); // 预热一次
    let best = Infinity;
    for (let i = 0; i < 5; i += 1) {
      const t0 = performance.now();
      fuzzyFilterTerms(["文献", "标题"], [], docs, textOf);
      best = Math.min(best, performance.now() - t0);
    }
    expect(best).toBeLessThan(50);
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

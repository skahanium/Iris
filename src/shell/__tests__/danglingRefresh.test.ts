// v0.12.12 / B5-C/D：刷新调度器的单飞/合并、并行与代际丢弃。
import { describe, expect, it, vi } from "vitest";
import { buildLinkViews, createDanglingScheduler, type DanglingDeps } from "../danglingRefresh";
import type { LinkRecord } from "../../ipc/bindings/LinkRecord";

const flush = () => new Promise<void>((resolve) => setTimeout(resolve, 0));

function link(over: Partial<LinkRecord> = {}): LinkRecord {
  return {
    source_doc: "a.md",
    source_block: "#1/¶1",
    source_text: "x",
    target_doc: "b.md",
    target_block: null,
    kind: "doc",
    raw: "[x](b.md)",
    snapshot: "x",
    status: "ok",
    ...over,
  };
}

function makeDeps(over: Partial<DanglingDeps> = {}): DanglingDeps {
  return {
    linksForSource: vi.fn(async () => []),
    missingAssets: vi.fn(async () => []),
    invalidLinks: vi.fn(async () => []),
    readDoc: vi.fn(async () => ({ text: "content" })),
    blockGetById: vi.fn(async () => ({ text: "block" })),
    titleFor: (p) => p.replace(/\.md$/, ""),
    truncate: (t) => t.slice(0, 20),
    ...over,
  };
}

function deferred<T>() {
  let resolve!: (value: T) => void;
  let reject!: (error: unknown) => void;
  const promise = new Promise<T>((res, rej) => {
    resolve = res;
    reject = rej;
  });
  return { promise, resolve, reject };
}

describe("buildLinkViews", () => {
  it("同 raw 以嵌入为准，标题回退与目标空值", () => {
    const views = buildLinkViews(
      [
        link(),
        link({ kind: "embed", raw: "[x](b.md)" }),
        link({ raw: "[y](missing.md)", target_doc: null, target_block: "zz", status: "dangling" }),
      ],
      (p) => p.replace(/\.md$/, ""),
    );
    expect(views.get("[x](b.md)")?.kind).toBe("embed");
    expect(views.get("[x](b.md)")?.title).toBe("b");
    expect(views.get("[y](missing.md)")?.title).toBe("");
    expect(views.get("[y](missing.md)")?.status).toBe("dangling");
  });
});

describe("createDanglingScheduler", () => {
  it("同文档 10 次突发：首轮 + 一次尾随，同文档同时在飞 ≤1", async () => {
    const gates: Array<() => void> = [];
    const linksCalls: string[] = [];
    const deps = makeDeps({
      linksForSource: async (doc) => {
        linksCalls.push(doc);
        await new Promise<void>((resolve) => gates.push(resolve));
        return [link()];
      },
    });
    const applied: string[] = [];
    const scheduler = createDanglingScheduler({
      deps,
      onApply: (snap) => applied.push(snap.doc),
      onError: vi.fn(),
    });
    scheduler.request("a.md");
    await flush();
    expect(linksCalls).toEqual(["a.md"]);

    for (let i = 0; i < 9; i += 1) scheduler.request("a.md");
    await flush();
    expect(linksCalls).toEqual(["a.md"]); // 合并：只置 pending

    gates.shift()!();
    await flush();
    expect(linksCalls).toEqual(["a.md", "a.md"]);
    expect(applied).toEqual(["a.md"]);

    gates.shift()!();
    await flush();
    expect(applied).toEqual(["a.md", "a.md"]);
    expect(linksCalls).toEqual(["a.md", "a.md"]);
  });

  it("missingAssets 与 invalidLinks 并行（allSettled）；失败按空 Map", async () => {
    const missing = deferred<Array<{ raw: string; path: string }>>();
    const invalid = deferred<Array<{ raw: string; path: string }>>();
    const deps = makeDeps({
      missingAssets: vi.fn(() => missing.promise),
      invalidLinks: vi.fn(() => invalid.promise),
    });
    let snapshot: { missing: ReadonlyMap<string, string>; invalid: ReadonlyMap<string, string> } | null =
      null;
    const scheduler = createDanglingScheduler({
      deps,
      onApply: (s) => {
        snapshot = s;
      },
      onError: vi.fn(),
    });
    scheduler.request("a.md");
    await flush();
    expect(deps.missingAssets).toHaveBeenCalled();
    expect(deps.invalidLinks).toHaveBeenCalled(); // 若串行，invalid 此时还没开始
    missing.resolve([{ raw: "[m]", path: "img.png" }]);
    invalid.reject(new Error("boom"));
    await flush();
    expect(snapshot!.missing.get("[m]")).toBe("img.png");
    expect(snapshot!.invalid.size).toBe(0);
  });

  it("嵌入内容读取固定并发 ≤4，全部读取后一次性 apply", async () => {
    const gates: Array<() => void> = [];
    let active = 0;
    let max = 0;
    const links = Array.from({ length: 10 }, (_, i) =>
      link({ raw: `![[e${i}]]`, kind: "embed", target_doc: `e${i}.md`, target_block: null }),
    );
    const deps = makeDeps({
      linksForSource: async () => links,
      readDoc: async (doc) => {
        active += 1;
        max = Math.max(max, active);
        await new Promise<void>((resolve) =>
          gates.push(() => {
            active -= 1;
            resolve();
          }),
        );
        return { text: `content-${doc}` };
      },
    });
    const applied: string[] = [];
    const scheduler = createDanglingScheduler({
      deps,
      onApply: (snap) => applied.push(snap.doc),
      onError: vi.fn(),
    });
    scheduler.request("a.md");
    await flush();
    expect(active).toBe(4);
    expect(applied).toEqual([]);
    for (let i = 0; i < 10; i += 1) {
      expect(gates.length).toBeGreaterThan(0);
      gates.shift()!();
      await flush();
    }
    expect(max).toBe(4);
    expect(applied).toEqual(["a.md"]);
  });

  it("切文档：旧轮迟到结果/错误都不落地，新轮结果应用", async () => {
    const a = deferred<LinkRecord[]>();
    const b = deferred<LinkRecord[]>();
    const deps = makeDeps({
      linksForSource: vi.fn((doc: string) => (doc === "a.md" ? a.promise : b.promise)),
    });
    const applied: string[] = [];
    const onError = vi.fn();
    const scheduler = createDanglingScheduler({
      deps,
      onApply: (snap) => applied.push(snap.doc),
      onError,
    });
    scheduler.request("a.md");
    await flush();
    scheduler.request("b.md");
    await flush();
    b.resolve([link()]);
    await flush();
    expect(applied).toEqual(["b.md"]);

    a.reject(new Error("late failure from a"));
    await flush();
    expect(applied).toEqual(["b.md"]);
    expect(onError).not.toHaveBeenCalled();
  });

  it("当前轮失败走 onError；嵌入读取失败降级为悬空", async () => {
    const onError = vi.fn();
    const failing = createDanglingScheduler({
      deps: makeDeps({
        linksForSource: async () => {
          throw new Error("index down");
        },
      }),
      onApply: vi.fn(),
      onError,
    });
    failing.request("a.md");
    await flush();
    expect(onError).toHaveBeenCalledWith("a.md");

    let snapshot: { dangling: ReadonlySet<string>; views: ReadonlyMap<string, { status: string }> } | null =
      null;
    const degraded = createDanglingScheduler({
      deps: makeDeps({
        linksForSource: async () => [
          link({ raw: "![[e]]", kind: "embed", target_doc: "e.md" }),
        ],
        readDoc: async () => {
          throw new Error("gone");
        },
      }),
      onApply: (s) => {
        snapshot = s;
      },
      onError: vi.fn(),
    });
    degraded.request("a.md");
    await flush();
    expect(snapshot!.views.get("![[e]]")!.status).toBe("dangling");
    expect(snapshot!.dangling.has("![[e]]")).toBe(true);
  });
});

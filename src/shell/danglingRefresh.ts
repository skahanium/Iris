// v0.12.12 / B5-C/D：悬空链接/链接视图刷新的单飞 + 尾随合并调度器。
//
// 旧实现每次调用都起一条 4 段顺序 await 的管线（links → missing → invalid → 每个嵌入
// 的内容读取），同文档突发触发会重叠多次（IPC 翻倍），切档后旧轮只能靠 seq 丢弃；
// `danglingSeqRef` 的手写检查散在 6 处。这里把一轮管线与代际令牌收进一个可测模块：
//   - 同一文档在飞时只置 pending（同一文档 ≤1 在飞 + ≤1 尾随）；
//   - 切文档立即开新轮（旧轮成孤儿，结果按 generation 丢弃）；
//   - missingAssets 与 invalidLinks 并行（allSettled，失败按空集）；
//   - 嵌入内容读取固定并发 ≤4；
//   - 只有当前轮能 apply / onError。
import type { LinkRecord } from "../ipc/bindings/LinkRecord";
import type { LinkView } from "../editor/linkViews";

export interface DanglingDeps {
  linksForSource: (doc: string) => Promise<LinkRecord[]>;
  missingAssets: (doc: string) => Promise<Array<{ raw: string; path: string }>>;
  invalidLinks: (doc: string) => Promise<Array<{ raw: string; path: string }>>;
  readDoc: (doc: string) => Promise<{ text: string }>;
  blockGetById: (id: string) => Promise<{ text: string }>;
  titleFor: (doc: string) => string;
  truncate: (text: string) => string;
}

export interface DanglingSnapshot {
  doc: string;
  dangling: ReadonlySet<string>;
  views: ReadonlyMap<string, LinkView>;
  missing: ReadonlyMap<string, string>;
  invalid: ReadonlyMap<string, string>;
}

export interface DanglingSchedulerOptions {
  deps: DanglingDeps;
  onApply: (snapshot: DanglingSnapshot) => void;
  onError: (doc: string) => void;
  embedConcurrency?: number;
}

export interface DanglingScheduler {
  request: (doc: string) => void;
  reset: () => void;
}

export function buildLinkViews(
  links: readonly LinkRecord[],
  titleFor: (doc: string) => string,
): Map<string, LinkView> {
  const views = new Map<string, LinkView>();
  for (const link of links) {
    const prev = views.get(link.raw);
    if (prev) {
      if (prev.kind !== "embed" && link.kind === "embed") prev.kind = "embed";
      continue;
    }
    views.set(link.raw, {
      raw: link.raw,
      kind: link.kind,
      status: link.status,
      snapshot: link.snapshot,
      sourceDoc: link.source_doc,
      sourceBlock: link.source_block,
      sourceTitle: titleFor(link.source_doc),
      targetDoc: link.target_doc,
      targetBlock: link.target_block,
      title: link.target_doc ? titleFor(link.target_doc) : "",
    });
  }
  return views;
}

async function mapLimit<T>(
  items: readonly T[],
  limit: number,
  fn: (item: T) => Promise<void>,
): Promise<void> {
  let next = 0;
  const width = Math.min(Math.max(1, limit), items.length);
  const worker = async (): Promise<void> => {
    for (;;) {
      const index = next++;
      if (index >= items.length) return;
      await fn(items[index]);
    }
  };
  await Promise.all(Array.from({ length: width }, worker));
}

async function fetchSnapshot(
  deps: DanglingDeps,
  doc: string,
  isAlive: () => boolean,
  concurrency: number,
): Promise<DanglingSnapshot | null> {
  const links = await deps.linksForSource(doc);
  if (!isAlive()) return null;
  const [missingRes, invalidRes] = await Promise.allSettled([
    deps.missingAssets(doc),
    deps.invalidLinks(doc),
  ]);
  if (!isAlive()) return null;
  const missing =
    missingRes.status === "fulfilled"
      ? new Map(missingRes.value.map((a) => [a.raw, a.path]))
      : new Map<string, string>();
  const invalid =
    invalidRes.status === "fulfilled"
      ? new Map(invalidRes.value.map((a) => [a.raw, a.path]))
      : new Map<string, string>();
  const raws = new Set(
    links.filter((link) => link.status === "dangling").map((link) => link.raw),
  );
  const views = buildLinkViews(links, deps.titleFor);
  const embeds = [...views.values()].filter(
    (view) => view.kind === "embed" && view.status === "ok" && view.targetDoc,
  );
  await mapLimit(embeds, concurrency, async (view) => {
    if (!isAlive()) return;
    try {
      const content = view.targetBlock
        ? (await deps.blockGetById(view.targetBlock)).text
        : (await deps.readDoc(view.targetDoc!)).text;
      if (!isAlive()) return;
      view.content = deps.truncate(content);
    } catch {
      if (!isAlive()) return;
      view.status = "dangling";
      raws.add(view.raw);
    }
  });
  if (!isAlive()) return null;
  return { doc, dangling: raws, views, missing, invalid };
}

export function createDanglingScheduler(options: DanglingSchedulerOptions): DanglingScheduler {
  const { deps, onApply, onError } = options;
  const concurrency = options.embedConcurrency ?? 4;
  let generation = 0;
  let currentDoc: string | null = null;
  let inFlight: { doc: string; gen: number } | null = null;
  let pending = false;

  const isAlive = (doc: string, gen: number): boolean =>
    gen === generation && currentDoc === doc;

  const run = (doc: string, gen: number): void => {
    inFlight = { doc, gen };
    void (async () => {
      try {
        const snapshot = await fetchSnapshot(deps, doc, () => isAlive(doc, gen), concurrency);
        if (isAlive(doc, gen) && snapshot !== null) onApply(snapshot);
      } catch {
        if (isAlive(doc, gen)) onError(doc);
      } finally {
        if (inFlight && inFlight.gen === gen) inFlight = null;
        if (isAlive(doc, gen) && pending) {
          pending = false;
          generation += 1;
          run(doc, generation);
        }
      }
    })();
  };

  return {
    request(doc: string): void {
      if (inFlight && inFlight.doc === doc && inFlight.gen === generation) {
        pending = true;
        return;
      }
      generation += 1;
      currentDoc = doc;
      pending = false;
      run(doc, generation);
    },
    reset(): void {
      generation += 1;
      currentDoc = null;
      pending = false;
      inFlight = null;
    },
  };
}

// v0.12.12 / B5-B：G15「FileTree 身份稳定化」的 React Profiler A/B 装置。
// 仅在 IRIS_B5_PROFILE=1 时运行（20k 树在 jsdom 下较慢，不拖累常规 pnpm test）。
// 同一进程、同一夹具、同一次运行里对比两个臂：
//   fresh  —— 现状：每次父级重渲染传新的 entries 数组（FileTree 未 memo）；
//   stable —— 拟议：entries 引用稳定 + memo(FileTree)，其余 props 也稳定。
// 度量的只是 React 提交（jsdom 无布局）；G15 的问题就是 React 树重建，口径一致。
import { Profiler, memo, useState } from "react";
import { act, cleanup, render } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import { FileTree } from "../FileTree";
import type { FileEntry } from "../../ipc/bindings/FileEntry";

const enabled = process.env.IRIS_B5_PROFILE === "1";
const N = 20000;
const REPEAT = 20;
const ENTRIES: FileEntry[] = Array.from({ length: N }, (_, i) => ({
  rel_path: `folder-${String(i % 40).padStart(2, "0")}/note-${String(i).padStart(5, "0")}.md`,
  kind: "md",
  size: 100,
  mtime_ms: 0,
  tags: [],
}));
const WARNINGS: never[] = [];
const FOLDERS: string[] = [];
const noop = () => {};
const MemoFileTree = memo(FileTree);

type Arm = "fresh" | "stable" | "entries";
function runArm(arm: Arm): number[] {
  const durations: number[] = [];
  let bump: (() => void) | null = null;
  function Host() {
    const [, setTick] = useState(0);
    bump = () => setTick((v) => v + 1);
    // fresh：每次父级渲染都新建 entries（现状）；entries：只稳定 entries，不 memo 组件；
    // stable：稳定 entries + memo(FileTree) 且所有回调稳定。
    const entries = arm === "fresh" ? ENTRIES.slice() : ENTRIES;
    return (
      <Profiler
        id={arm}
        onRender={(_id, phase, actualDuration) => {
          if (phase === "update") durations.push(actualDuration);
        }}
      >
        {arm === "stable" ? (
          <MemoFileTree
            entries={entries}
            folders={FOLDERS}
            warnings={WARNINGS}
            rootName="vault"
            selected={null}
            onOpen={noop}
          />
        ) : (
          <FileTree
            entries={entries}
            folders={FOLDERS}
            warnings={WARNINGS}
            rootName="vault"
            selected={null}
            onOpen={noop}
          />
        )}
      </Profiler>
    );
  }
  const view = render(<Host />);
  durations.length = 0; // 不计 mount
  for (let i = 0; i < REPEAT; i += 1) {
    act(() => bump?.());
  }
  view.unmount();
  return durations;
}

function stats(values: number[]) {
  const sorted = [...values].sort((a, b) => a - b);
  const sum = values.reduce((a, b) => a + b, 0);
  const at = (q: number) => sorted[Math.min(sorted.length - 1, Math.floor(q * sorted.length))];
  return {
    commits: values.length,
    total_ms: Number(sum.toFixed(2)),
    mean_ms: Number((sum / Math.max(1, values.length)).toFixed(3)),
    median_ms: Number((at(0.5) ?? 0).toFixed(3)),
    p95_ms: Number((at(0.95) ?? 0).toFixed(3)),
    min_ms: Number((sorted[0] ?? 0).toFixed(3)),
    max_ms: Number((sorted[sorted.length - 1] ?? 0).toFixed(3)),
  };
}

afterEach(cleanup);

describe.skipIf(!enabled)("B5-B G15 FileTree Profiler A/B（20k）", () => {
  it("同一次运行对比 fresh vs stable 两臂", () => {
    const fresh = stats(runArm("fresh"));
    const entries = stats(runArm("entries"));
    const stable = stats(runArm("stable"));
    const lines = [
      `B5_FILETREE_PROFILE entries=${N} repeat=${REPEAT} env=jsdom`,
      `B5_FILETREE_PROFILE arm=fresh ${JSON.stringify(fresh)}`,
      `B5_FILETREE_PROFILE arm=entries ${JSON.stringify(entries)}`,
      `B5_FILETREE_PROFILE arm=stable ${JSON.stringify(stable)}`,
      `B5_FILETREE_PROFILE saved_entries_only_ms=${(fresh.mean_ms - entries.mean_ms).toFixed(3)}`,
      `B5_FILETREE_PROFILE saved_memo_ms=${(fresh.mean_ms - stable.mean_ms).toFixed(3)}`,
      `B5_FILETREE_PROFILE saved_entries_only_pct=${(((fresh.mean_ms - entries.mean_ms) / fresh.mean_ms) * 100).toFixed(1)}`,
      `B5_FILETREE_PROFILE saved_memo_pct=${(((fresh.mean_ms - stable.mean_ms) / fresh.mean_ms) * 100).toFixed(1)}`,
    ];
    for (const line of lines) console.log(line);
    expect(fresh.commits).toBe(REPEAT);
    expect(entries.commits).toBe(REPEAT);
    expect(stable.commits).toBe(REPEAT);
    expect(entries.mean_ms).toBeLessThan(fresh.mean_ms);
    expect(stable.mean_ms).toBeLessThan(fresh.mean_ms);
  }, 120_000);
});

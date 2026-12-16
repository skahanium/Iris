// v0.12.12 / B5-D：突发触发下的管线计数（环境变量门控，仅作证据）。
// before 臂 = **等价模型**（不是把旧实现回放一遍）：每次触发各自起一条完整管线，
// 对应旧实现「每次调用都真的发 linksForSource、seq 守卫只丢结果」的行为；
// after 臂 = createDanglingScheduler 的 10 连触发。
import { describe, expect, it } from "vitest";
import { createDanglingScheduler } from "../danglingRefresh";

const enabled = process.env.IRIS_B5_PROFILE === "1";
const flush = () => new Promise<void>((resolve) => setTimeout(resolve, 0));

describe.skipIf(!enabled)("B5-D IPC burst counts", () => {
  it("10 触发：legacy 10 条管线 vs scheduler 2 条", async () => {
    let calls = 0;
    const gates: Array<() => void> = [];
    const after = createDanglingScheduler({
      deps: {
        linksForSource: async () => {
          calls += 1;
          await new Promise<void>((resolve) => gates.push(resolve));
          return [];
        },
        missingAssets: async () => [],
        invalidLinks: async () => [],
        readDoc: async () => ({ text: "" }),
        blockGetById: async () => ({ text: "" }),
        titleFor: (p) => p,
        truncate: (t) => t,
      },
      onApply: () => {},
      onError: () => {},
    });
    after.request("a.md");
    await flush();
    for (let i = 0; i < 9; i += 1) after.request("a.md");
    gates.shift()!();
    await flush();
    gates.shift()!();
    await flush();
    console.log(`B5_IPC_COUNTS after_scheduler linksForSource=${calls} triggers=10 pipelines=${calls}`);

    let legacyCalls = 0;
    for (let i = 0; i < 10; i += 1) {
      const one = createDanglingScheduler({
        deps: {
          linksForSource: async () => {
            legacyCalls += 1;
            return [];
          },
          missingAssets: async () => [],
          invalidLinks: async () => [],
          readDoc: async () => ({ text: "" }),
          blockGetById: async () => ({ text: "" }),
          titleFor: (p) => p,
          truncate: (t) => t,
        },
        onApply: () => {},
        onError: () => {},
      });
      one.request("a.md");
      await flush();
    }
    console.log(`B5_IPC_COUNTS before_model linksForSource=${legacyCalls} triggers=10 pipelines=${legacyCalls}`);
    expect(calls).toBe(2);
    expect(legacyCalls).toBe(10);
  });
});

// v0.12.12 / B5-H：页边注堆叠纯函数——read 测高、write 只消费。
import { describe, expect, it } from "vitest";
import { stackMarginNotes } from "../longformViews";

describe("stackMarginNotes", () => {
  it("不重叠时保持各自 top；重叠时下移 gap", () => {
    expect(
      stackMarginNotes([
        { show: true, top: 10, height: 20 },
        { show: true, top: 25, height: 10 },
      ]),
    ).toEqual([10, 38]); // 10+20+8
  });

  it("隐藏条目不占位、不推进 lastBottom，但索引对齐", () => {
    expect(
      stackMarginNotes([
        { show: true, top: 0, height: 30 },
        { show: false, top: 999, height: 50 },
        { show: true, top: 5, height: 10 },
      ]),
    ).toEqual([0, 0, 38]);
  });

  it("gap 可调；首条不被抢占", () => {
    expect(
      stackMarginNotes(
        [
          { show: true, top: 100, height: 5 },
          { show: true, top: 101, height: 5 },
          { show: true, top: 102, height: 5 },
        ],
        2,
      ),
    ).toEqual([100, 107, 114]);
  });
});

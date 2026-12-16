import { describe, expect, it } from "vitest";
import { paintDurationOfEvent } from "../perfPaint";

describe("B40 · keydown→paint Event Timing 解析", () => {
  it("只接受 keydown 的 event entry 且 duration > 0", () => {
    expect(
      paintDurationOfEvent({ entryType: "event", name: "keydown", duration: 24 }),
    ).toBe(24);
    expect(paintDurationOfEvent({ entryType: "event", name: "keyup", duration: 24 })).toBeNull();
    expect(
      paintDurationOfEvent({ entryType: "event", name: "keydown", duration: 0 }),
    ).toBeNull();
    expect(paintDurationOfEvent({ entryType: "mark", name: "keydown", duration: 24 })).toBeNull();
    expect(paintDurationOfEvent({ name: "keydown" })).toBeNull();
  });
});

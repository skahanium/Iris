import { describe, expect, it } from "vitest";
import { buildCommandContext } from "../commandContext";

describe("buildCommandContext", () => {
  it("由选择与脏标记推导 when 谓词上下文", () => {
    expect(buildCommandContext(null, false)).toEqual({ hasDoc: false, isDirty: false });
    expect(buildCommandContext("a.md", true)).toEqual({ hasDoc: true, isDirty: true });
    expect(buildCommandContext("a.md", false)).toEqual({ hasDoc: true, isDirty: false });
  });
});

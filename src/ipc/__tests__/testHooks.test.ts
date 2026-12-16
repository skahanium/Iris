// v0.12.12 / B5-G：test_marker 的模块级门——未启用前连 invoke 都不发。
import { beforeEach, describe, expect, it, vi } from "vitest";

const core = vi.hoisted(() => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/core", () => core);

import { testConfig, testMarker } from "../testHooks";

beforeEach(() => {
  core.invoke.mockReset();
});

describe("testHooks 门控", () => {
  it("testConfig 失败：保持关闭，testMarker 不发 invoke", async () => {
    core.invoke.mockRejectedValueOnce(new Error("no hook"));
    await expect(testConfig()).resolves.toBeNull();
    core.invoke.mockClear();
    await testMarker("should_not_send", { a: 1 });
    expect(core.invoke).not.toHaveBeenCalled();
  });

  it("hook=false：同样不发送 test_marker", async () => {
    core.invoke.mockResolvedValueOnce({ hook: false });
    await testConfig();
    core.invoke.mockClear();
    await testMarker("off");
    expect(core.invoke).not.toHaveBeenCalled();
  });

  it("hook=true：放行 test_marker 且 data 缺省为 null；再次 hook=false 后关闭", async () => {
    core.invoke.mockResolvedValueOnce({ hook: true });
    await testConfig();
    core.invoke.mockClear();
    await testMarker("on", { n: 1 });
    expect(core.invoke).toHaveBeenCalledWith("test_marker", { step: "on", data: { n: 1 } });
    await testMarker("on2");
    expect(core.invoke).toHaveBeenLastCalledWith("test_marker", { step: "on2", data: null });

    core.invoke.mockResolvedValueOnce({ hook: false });
    await testConfig();
    core.invoke.mockClear();
    await testMarker("closed");
    expect(core.invoke).not.toHaveBeenCalled();
  });

  it("invoke 抛错不冒泡", async () => {
    core.invoke.mockResolvedValueOnce({ hook: true });
    await testConfig();
    core.invoke.mockRejectedValueOnce(new Error("disk full"));
    await expect(testMarker("x")).resolves.toBeUndefined();
  });
});

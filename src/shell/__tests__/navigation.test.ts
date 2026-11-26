import { describe, expect, it, vi } from "vitest";
import { SaveCoordinator } from "../../editor/autosave";
import { flushBeforeNavigate } from "../navigation";

function makeCoordinator(save: () => Promise<{ hash: string }>) {
  return new SaveCoordinator("", "h0", { save });
}

describe("flushBeforeNavigate", () => {
  it("没有协调器时直接放行", async () => {
    const confirm = vi.fn(async () => false);
    await expect(flushBeforeNavigate(null, "never", confirm)).resolves.toBe(true);
    expect(confirm).not.toHaveBeenCalled();
  });

  it("干净文档不触发保存，直接放行", async () => {
    const save = vi.fn(async () => ({ hash: "h1" }));
    const c = makeCoordinator(save);
    await expect(flushBeforeNavigate(c, "never", vi.fn())).resolves.toBe(true);
    expect(save).not.toHaveBeenCalled();
    c.dispose();
  });

  it("脏文档保存成功后放行", async () => {
    const save = vi.fn(async () => ({ hash: "h1" }));
    const c = makeCoordinator(save);
    c.noteChange("x");
    await expect(flushBeforeNavigate(c, "never", vi.fn())).resolves.toBe(true);
    expect(save).toHaveBeenCalledTimes(1);
    expect(c.isDirty()).toBe(false);
    c.dispose();
  });

  it("保存失败且 policy=never 时中止，不弹确认", async () => {
    const save = vi.fn(async () => {
      throw { code: "IO", message: "磁盘已满" };
    });
    const confirm = vi.fn(async () => true);
    const c = makeCoordinator(save);
    c.noteChange("x");
    await expect(flushBeforeNavigate(c, "never", confirm)).resolves.toBe(false);
    expect(confirm).not.toHaveBeenCalled();
    c.dispose();
  });

  it("保存失败且 policy=confirm 时由用户决定", async () => {
    const save = vi.fn(async () => {
      throw { code: "IO", message: "磁盘已满" };
    });
    const c = makeCoordinator(save);
    c.noteChange("x");

    const allow = vi.fn(async () => true);
    await expect(flushBeforeNavigate(c, "confirm", allow)).resolves.toBe(true);
    expect(allow).toHaveBeenCalledTimes(1);

    const deny = vi.fn(async () => false);
    await expect(flushBeforeNavigate(c, "confirm", deny)).resolves.toBe(false);
    c.dispose();
  });

  it("确认框本身失败时按取消处理", async () => {
    const save = vi.fn(async () => {
      throw { code: "IO", message: "磁盘已满" };
    });
    const c = makeCoordinator(save);
    c.noteChange("x");
    const confirm = vi.fn(async () => {
      throw new Error("dialog failed");
    });
    await expect(flushBeforeNavigate(c, "confirm", confirm)).resolves.toBe(false);
    c.dispose();
  });
});

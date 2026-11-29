import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { SaveCoordinator, saveBeforeClose } from "../autosave";

function makeApi() {
  const save = vi.fn(async (text: string, expectedHash: string) => {
    void text;
    void expectedHash;
    return { hash: `h-${text.length}` };
  });
  return { save };
}

describe("SaveCoordinator", () => {
  beforeEach(() => {
    vi.useFakeTimers();
  });
  afterEach(() => {
    vi.useRealTimers();
  });

  it("防抖：500ms 内多次变化只保存一次", async () => {
    const { save } = makeApi();
    const c = new SaveCoordinator("", "h0", { save });
    c.noteChange("a");
    c.noteChange("ab");
    c.noteChange("abc");
    expect(save).not.toHaveBeenCalled();
    await vi.advanceTimersByTimeAsync(500);
    expect(save).toHaveBeenCalledTimes(1);
    expect(save).toHaveBeenCalledWith("abc", "h0");
    expect(c.getStatus().kind).toBe("saved");
    expect(c.isDirty()).toBe(false);
    c.dispose();
  });

  it("串行化：保存在途的新变化合并为「再存一次」", async () => {
    let release!: () => void;
    const gate = new Promise<void>((r) => {
      release = r;
    });
    const save = vi
      .fn<(t: string, h: string) => Promise<{ hash: string }>>()
      .mockImplementationOnce(async () => {
        await gate;
        return { hash: "h1" };
      })
      .mockImplementation(async (t: string) => ({ hash: `h-${t.length}` }));

    const c = new SaveCoordinator("", "h0", { save });
    c.noteChange("start");
    void c.requestSave(); // 第一次在途（阻塞在 gate）
    c.noteChange("x"); // 在途期间变化
    c.noteChange("xy");
    release();
    await vi.advanceTimersByTimeAsync(500); // 触发防抖的再存一次
    await vi.runAllTimersAsync();
    expect(save).toHaveBeenCalledTimes(2);
    expect(save).toHaveBeenLastCalledWith("xy", "h1");
    c.dispose();
  });

  it("组合输入中不排程保存", async () => {
    const { save } = makeApi();
    const c = new SaveCoordinator("", "h0", { save });
    c.noteChange("拼", true); // composing
    await vi.advanceTimersByTimeAsync(1000);
    expect(save).not.toHaveBeenCalled();
    expect(c.isDirty()).toBe(true);
    c.noteChange("拼音", false); // 组合结束
    await vi.advanceTimersByTimeAsync(500);
    expect(save).toHaveBeenCalledTimes(1);
    c.dispose();
  });

  it("组合开始会取消已排程的保存，组合结束后再保存完整内容", async () => {
    const { save } = makeApi();
    const c = new SaveCoordinator("", "h0", { save });
    c.noteChange("a"); // 已排程
    c.noteChange("a拼", true); // 组合开始：必须取消旧定时器
    await vi.advanceTimersByTimeAsync(1000);
    expect(save).not.toHaveBeenCalled();
    expect(c.isDirty()).toBe(true);

    c.noteChange("a拼音", false); // 组合结束
    await vi.advanceTimersByTimeAsync(500);
    expect(save).toHaveBeenCalledWith("a拼音", "h0");
    c.dispose();
  });

  it("冲突：WRITE_CONFLICT 停止自动保存并进入 conflict 态", async () => {
    const save = vi.fn(async () => {
      throw { code: "WRITE_CONFLICT", message: "冲突", details: { currentHash: "hx" } };
    });
    const c = new SaveCoordinator("", "h0", { save, debounceMs: 100 });
    c.noteChange("abc");
    await vi.advanceTimersByTimeAsync(100);
    await vi.runAllTimersAsync();
    expect(c.getStatus().kind).toBe("conflict");
    c.noteChange("abcd");
    await vi.advanceTimersByTimeAsync(1000);
    expect(save).toHaveBeenCalledTimes(1); // 冲突后不再自动保存
    c.dispose();
  });

  it("保存失败保留 dirty 并报错", async () => {
    const save = vi.fn(async () => {
      throw { code: "IO", message: "磁盘已满" };
    });
    const c = new SaveCoordinator("", "h0", { save });
    c.noteChange("x");
    await c.requestSave();
    expect(c.getStatus().kind).toBe("error");
    expect(c.getStatus().message).toContain("磁盘已满");
    expect(c.isDirty()).toBe(true);
    c.dispose();
  });

  it("resolveConflict 复位基线", async () => {
    const { save } = makeApi();
    const c = new SaveCoordinator("a", "h0", { save });
    c.noteChange("b");
    c.resolveConflict("磁盘内容", "h-disk");
    expect(c.isDirty()).toBe(false);
    expect(c.getStatus().kind).toBe("saved");
    expect(c.getLatestText()).toBe("磁盘内容");
    c.dispose();
  });

  it("回到已保存文本清除 dirty，不再空写", async () => {
    const { save } = makeApi();
    const c = new SaveCoordinator("a", "h0", { save });
    c.noteChange("b");
    expect(c.isDirty()).toBe(true);
    c.noteChange("a");
    expect(c.isDirty()).toBe(false);
    await c.requestSave();
    expect(save).not.toHaveBeenCalled();
    c.dispose();
  });

  it("干净文档 requestSave 不产生空写", async () => {
    const { save } = makeApi();
    const c = new SaveCoordinator("", "h0", { save });
    await c.requestSave();
    expect(save).not.toHaveBeenCalled();
    c.dispose();
  });

  it("失焦/⌘S 走 requestSave 立即保存", async () => {
    const { save } = makeApi();
    const c = new SaveCoordinator("", "h0", { save });
    c.noteChange("早");
    await c.requestSave();
    expect(save).toHaveBeenCalledWith("早", "h0");
    expect(save).toHaveBeenCalledTimes(1);
    c.dispose();
  });
});

describe("saveBeforeClose", () => {
  it("干净时直接关闭", async () => {
    const { save } = makeApi();
    const c = new SaveCoordinator("", "h0", { save });
    const close = vi.fn();
    await saveBeforeClose(c, async () => true, close);
    expect(close).toHaveBeenCalled();
    c.dispose();
  });

  it("dirty 先保存后关闭", async () => {
    const { save } = makeApi();
    const c = new SaveCoordinator("", "h0", { save });
    c.noteChange("未保存");
    const close = vi.fn();
    await saveBeforeClose(c, async () => true, close);
    expect(save).toHaveBeenCalledTimes(1);
    expect(close).toHaveBeenCalled();
    c.dispose();
  });

  it("保存失败弹确认，确认则关闭", async () => {
    const save = vi.fn(async () => {
      throw { code: "IO", message: "x" };
    });
    const c = new SaveCoordinator("", "h0", { save });
    c.noteChange("未保存");
    const confirm = vi.fn(async () => true);
    const close = vi.fn();
    await saveBeforeClose(c, confirm, close);
    expect(confirm).toHaveBeenCalled();
    expect(close).toHaveBeenCalled();
    c.dispose();
  });

  it("保存失败且取消则不关闭", async () => {
    const save = vi.fn(async () => {
      throw { code: "IO", message: "x" };
    });
    const c = new SaveCoordinator("", "h0", { save });
    c.noteChange("未保存");
    const confirm = vi.fn(async () => false);
    const close = vi.fn();
    await saveBeforeClose(c, confirm, close);
    expect(close).not.toHaveBeenCalled();
    c.dispose();
  });
});

// 自动保存协调器（S2 §4.3/4.4）：防抖 500ms、串行化、冲突显式停机。
// 纯逻辑、无框架依赖，便于 Vitest 模拟时钟测试。

export interface SaveOk {
  hash: string;
}

export type DocStatusKind = "saved" | "dirty" | "saving" | "conflict" | "error";

export interface DocStatus {
  kind: DocStatusKind;
  baselineHash: string;
  /** 已保存 HH:mm:ss */
  savedAt?: string;
  message?: string;
}

export interface SaveCoordinatorOptions {
  debounceMs?: number;
  save: (text: string, expectedHash: string) => Promise<SaveOk>;
  onStatus?: (status: DocStatus) => void;
}

/**
 * 状态等价判据（v0.11.12）。
 *
 * `noteChange` 在**每次编辑**时都会 `setStatus({ kind: "dirty" })`，而 `setStatus` 此前
 * 无条件新建对象并回调 `onStatus`——`App.tsx` 的 `setDocStatus` 拿到新引用必然重渲染，
 * 也就是说每个击键触发一次全量重渲染。等价时不分配、不回调。
 */
function sameStatus(a: DocStatus, b: DocStatus): boolean {
  return (
    a.kind === b.kind &&
    a.baselineHash === b.baselineHash &&
    a.savedAt === b.savedAt &&
    a.message === b.message
  );
}

function formatTime(d = new Date()): string {
  const p = (n: number) => String(n).padStart(2, "0");
  return `${p(d.getHours())}:${p(d.getMinutes())}:${p(d.getSeconds())}`;
}

export class SaveCoordinator {
  private baselineHash: string;
  private savedText: string;
  private latest: string;
  private dirty = false;
  private wantSave = false;
  private inFlight: Promise<void> | null = null;
  private timer: ReturnType<typeof setTimeout> | null = null;
  private status: DocStatus;
  private disposed = false;
  private readonly opts: SaveCoordinatorOptions;

  constructor(initialText: string, baselineHash: string, opts: SaveCoordinatorOptions) {
    this.latest = initialText;
    this.savedText = initialText;
    this.baselineHash = baselineHash;
    this.opts = opts;
    this.status = { kind: "saved", baselineHash };
  }

  getStatus(): DocStatus {
    return this.status;
  }

  isDirty(): boolean {
    return this.dirty;
  }

  /** 内容变化。组合输入（isComposing）时只标脏，不排程保存。 */
  noteChange(text: string, composing = false): void {
    if (this.disposed) return;
    this.latest = text;
    // 瞬态剥离后可能回到磁盘基线（如只输入了 `[[`）：此时不应把文档标脏。
    this.dirty = text !== this.savedText;
    if (this.status.kind !== "conflict") {
      if (!this.dirty) {
        this.clearTimer();
        this.wantSave = false;
        this.setStatus({ kind: "saved", baselineHash: this.baselineHash });
        return;
      }
      this.setStatus({ kind: "dirty" });
    }
    if (composing) {
      // 组合开始前可能已有 500ms 定时器；必须取消，避免组合中途落盘半成品。
      this.clearTimer();
      return;
    }
    if (this.status.kind === "conflict") return; // 冲突期间不自动保存
    this.clearTimer();
    this.timer = setTimeout(() => {
      this.timer = null;
      void this.requestSave();
    }, this.opts.debounceMs ?? 500);
  }

  /** 立即保存（⌘S / 失焦 / 关闭冲刷）。干净文档直接返回，不产生空写。 */
  async requestSave(): Promise<void> {
    if (this.disposed) return;
    if (!this.dirty) return;
    this.clearTimer();
    if (this.status.kind === "conflict") return;
    this.wantSave = true;
    while (this.wantSave) {
      if (this.inFlight) {
        await this.inFlight;
        continue;
      }
      this.wantSave = false;
      this.inFlight = this.doSave();
      try {
        await this.inFlight;
      } finally {
        this.inFlight = null;
      }
    }
  }

  /** 外部修改且缓冲不干净：停止自动保存，等待用户选择冲突分支。 */
  markExternalConflict(): void {
    this.clearTimer();
    this.wantSave = false;
    this.setStatus({ kind: "conflict" });
  }

  /** 冲突解决（重新载入/覆盖）后：以新基线复位。 */
  resolveConflict(newText: string, newBaselineHash: string): void {
    this.latest = newText;
    this.savedText = newText;
    this.baselineHash = newBaselineHash;
    this.dirty = false;
    this.wantSave = false;
    this.setStatus({ kind: "saved", baselineHash: newBaselineHash });
  }

  /** 覆盖分支：以指定 hash 为基线强制保存当前缓冲。 */
  setBaseline(hash: string): void {
    this.baselineHash = hash;
    this.setStatus({ kind: "dirty", baselineHash: hash });
  }

  getLatestText(): string {
    return this.latest;
  }

  dispose(): void {
    this.disposed = true;
    this.clearTimer();
  }

  private async doSave(): Promise<void> {
    const text = this.latest;
    this.setStatus({ kind: "saving" });
    try {
      const result = await this.opts.save(text, this.baselineHash);
      this.baselineHash = result.hash;
      this.savedText = text;
      if (text === this.latest) {
        this.dirty = false;
        this.setStatus({ kind: "saved", baselineHash: result.hash, savedAt: formatTime() });
      } else {
        // 保存期间又有输入：磁盘落后于缓冲，状态必须保持 dirty。
        this.dirty = true;
        this.setStatus({ kind: "dirty", baselineHash: result.hash });
      }
    } catch (e: unknown) {
      this.dirty = true;
      if (isConflict(e)) {
        this.wantSave = false;
        this.setStatus({ kind: "conflict" });
      } else {
        this.wantSave = false;
        this.setStatus({ kind: "error", message: errorText(e) });
      }
    }
  }

  private setStatus(patch: Partial<DocStatus> & { kind: DocStatusKind }): void {
    if (this.disposed) return;
    const next: DocStatus = { ...this.status, ...patch, baselineHash: this.baselineHash };
    if (sameStatus(this.status, next)) return;
    this.status = next;
    this.opts.onStatus?.(this.status);
  }

  private clearTimer(): void {
    if (this.timer !== null) {
      clearTimeout(this.timer);
      this.timer = null;
    }
  }
}

export function isConflict(e: unknown): boolean {
  return (
    !!e &&
    typeof e === "object" &&
    "code" in e &&
    (e as { code: unknown }).code === "WRITE_CONFLICT"
  );
}

export function errorText(e: unknown): string {
  if (e && typeof e === "object" && "message" in e) {
    return String((e as { message: unknown }).message);
  }
  return String(e);
}

/** 关闭前冲刷（S2 §4.5）：先保存；失败/冲突则确认。 */
export async function saveBeforeClose(
  coordinator: SaveCoordinator,
  confirm: (message: string) => Promise<boolean>,
  close: () => void,
): Promise<void> {
  if (!coordinator.isDirty()) {
    close();
    return;
  }
  await coordinator.requestSave();
  if (!coordinator.isDirty()) {
    close();
    return;
  }
  const ok = await confirm("有未保存的更改，仍要关闭？");
  if (ok) close();
}

// M3 S6 导出浮层（屏 10）：格式/目标 → 进度 → 完成/失败。
//
// 取消语义（M6-7 起）：「取消」真的终止 Pandoc / Typst——内核 kill 子进程、清临时文件，
// 原调用以 CANCELLED 返回；超时以 TIMED_OUT 返回。进度事件按 runId 过滤，并发导出互不串线。
// 失败态必须给可执行修复指引（spec §2.8，不静默降级）；mermaid 渲染失败同样显式报错，不落空图。
// 视觉语言按屏 10 评审结论：--overlay 遮罩（无模糊）+ 纸白浮层（发丝描边、
// 无阴影）；格式选中 = 朱砂侧线 + 淡朱砂底；焦点环 --focus-outline。
//
// v0.5.1 收口修的契约缺口（逐条对应 S4–S7 审视）：
//  1. 失败态此前把内核原始 stderr / GHC backtrace 当「可执行修复指引」整段铺满浮层
//     （实测 guidance 长 905 字符、含 HasCallStack 与 libraries/ghc-internal）——改为
//     「标题 + 一句可执行下一步 + <details> 折叠的原始明细」。
//  2. 进度 marker 此前只上报**首个**事件（progressMarkedRef 一次性门闩），4 次运行
//     只留下 3 条 {pct:10, phase:"prepare"}——改为按 phase 去重上报全部阶段。
//  3. 关闭浮层后若导出失败，用户侧此前**完全静默**（组件已卸载、setFail 无效，成功
//     路径靠闭包里的 onDone 仍能弹 toast）——新增 onFail 让宿主弹 error toast。
//  4. 保存失败此前抛 code:"IO"，被归到「无法写入目标」（指引指向改路径/磁盘，与
//     真实修复动作无关）且被单测锁死——改用独立 code SAVE_FAILED。
//  5. 真实入口（v0.11.19 起：编辑区右缘导出按钮 / 文件树 ⋯ 菜单）不传 dest → 「导出」disabled → Modal 的 initialFocusRef
//     指向 disabled 按钮、focus() 是 no-op → 焦点不落入对话框（背景已 inert）。
//  6. a11y：radiogroup / label / progressbar / alert / describedBy / phase 切换焦点迁移。

import { useEffect, useRef, useState } from "react";
import { save } from "@tauri-apps/plugin-dialog";

import { Modal } from "./Modal";
import { Button } from "./components/Button";
import { listenKernel } from "../ipc/events";
import {
  collectExportAssets,
  type MermaidRenderer,
} from "../ipc/exportAssets";
import { cancelCommand, exportDoc, newRunId } from "../ipc/commands";
import { loadAppearance } from "./appearance";
import styles from "./ExportDialog.module.css";

export type ExportFormat = "docx" | "pdf";

export interface ExportDialogProps {
  open: boolean;
  /** 目标文档（vault 相对路径） */
  docPath: string | null;
  /** 命令入口预置的格式（命令面板「导出 docx / PDF」） */
  initialFormat?: ExportFormat;
  /** 测试构建专用：预置目标路径（E1 键盘驱动只需按「导出」） */
  initialDest?: string;
  /** 导出前保存（活动文档按 spec §3.1）；false = 保存失败，中止导出 */
  ensureSaved: () => Promise<boolean>;
  /** mermaid 渲染器，由 App 注入（ipc 不 import editor 的值）。 */
  renderMermaid: MermaidRenderer;
  onClose: () => void;
  /** 导出成功（用于宿主 toast） */
  onDone?: (path: string) => void;
  /**
   * 导出失败（用于宿主 error toast）。**必须在关闭浮层后仍能被调用**——「取消」=
   * 关闭浮层、任务继续，此时组件已卸载，失败若只走 setFail 会完全静默。
   */
  onFail?: (title: string, guidance: string) => void;
  /** 测试构建专用：状态/结果上报（E1 marker） */
  onMarker?: (step: string, data: Record<string, unknown>) => void;
}

type Phase = "form" | "progress" | "error";

interface FailInfo {
  title: string;
  /** 一句可执行的下一步（不含内核原始输出） */
  guidance: string;
  /** 内核原始明细，折叠展示 */
  detail: string;
}

const PHASE_LABELS: Record<string, string> = {
  prepare: "准备",
  filter: "转换 · 过滤",
  pandoc: "转换 · Pandoc",
  typst: "编译 PDF · Typst",
  write: "写入",
};

function messageOf(e: unknown): string {
  return e && typeof e === "object" && "message" in e
    ? String((e as { message: unknown }).message)
    : String(e);
}

/**
 * 错误码 → 「标题 + 可执行下一步 + 折叠明细」。
 *
 * `guidance` 只放**用户下一步该做什么**，绝不透传内核原始 stderr / backtrace；
 * 原始输出进 `detail`，由 <details> 折叠（默认收起）。
 */
function failInfoOf(e: unknown): FailInfo {
  const code = (e as { code?: string } | null)?.code ?? "";
  const detail = messageOf(e);
  switch (code) {
    case "EXPORT_DEPENDENCY":
      return {
        title: "导出依赖不可用",
        guidance:
          "随包的 Pandoc 或字体缺失。开发环境可运行 cargo run -p xtask -- export-deps 补齐后重试；" +
          "若仍失败，重新安装 Iris 以恢复随包组件。",
        detail,
      };
    case "TIMED_OUT":
      return {
        title: "导出超时",
        guidance:
          "导出超过 300 秒预算，已中止且未写入目标文件。" +
          "可减少插图 / 缩小文档后重试，或改用 docx 格式。",
        detail,
      };
    case "SAVE_FAILED":
      return {
        title: "保存未完成",
        guidance:
          "文档尚未保存，导出已中止。请先解决保存失败（状态栏的保存错误），" +
          "确认文档已保存后再重试导出。",
        detail,
      };
    case "IO":
    case "PERMISSION_DENIED":
      return {
        title: "无法写入目标",
        guidance:
          "请检查目标路径是否可写、所在磁盘是否已满，以及路径是否在库外；" +
          "换一个位置后重试。",
        detail,
      };
    case "INVALID_PARAMS":
      return {
        title: "目标路径无效",
        guidance:
          "导出目标必须在库外，且扩展名要与格式一致（docx → .docx，PDF → .pdf）。" +
          "请用「选取…」重新选择。",
        detail,
      };
    case "DOC_NOT_FOUND":
      return {
        title: "文档不存在",
        guidance: "文档可能已被移动或删除。请在文件树里重新打开该文档后再导出。",
        detail,
      };
    case "EXPORT_FAILED":
    default:
      return {
        title: "导出失败",
        guidance:
          "导出管线中断，产物未生成。请展开下方明细查看具体原因；" +
          "若含 mermaid 渲染失败，修正图源码后重试。",
        detail,
      };
  }
}

function defaultName(docPath: string | null, format: ExportFormat): string {
  const base = (docPath ?? "未命名").split("/").pop() ?? "未命名";
  return base.replace(/\.md$/i, "") + "." + format;
}

/** 切换格式时同步目标扩展名（否则先选 .docx 再切 PDF 必然 INVALID_PARAMS）。 */
function retargetExt(dest: string, format: ExportFormat): string {
  if (dest === "") return dest;
  const other = format === "docx" ? "pdf" : "docx";
  const re = new RegExp(`\\.${other}$`, "i");
  return re.test(dest) ? dest.replace(re, `.${format}`) : dest;
}

export function ExportDialog({
  open,
  docPath,
  initialFormat,
  initialDest,
  ensureSaved,
  renderMermaid,
  onClose,
  onDone,
  onFail,
  onMarker,
}: ExportDialogProps) {
  const [format, setFormat] = useState<ExportFormat>(initialFormat ?? "docx");
  const [dest, setDest] = useState(initialDest ?? "");
  const [phase, setPhase] = useState<Phase>("form");
  const [phaseText, setPhaseText] = useState("准备");
  const [pct, setPct] = useState(0);
  const [fail, setFail] = useState<FailInfo | null>(null);
  const [cancelling, setCancelling] = useState(false);
  const [runId, setRunId] = useState<string | null>(null);
  const exportButtonRef = useRef<HTMLButtonElement>(null);
  const pickButtonRef = useRef<HTMLButtonElement>(null);
  const retryButtonRef = useRef<HTMLButtonElement>(null);
  const runSeqRef = useRef(0);
  /** 已上报的进度阶段（按 phase 去重，不是「只报首个」）。 */
  const markedPhasesRef = useRef<Set<string>>(new Set());

  // 进度事件：只在本次运行期间订阅，并按 runId 过滤（M6-7D）——并发导出互不串线；
  // 关浮层即退订，任务继续但不再驱动界面。
  useEffect(() => {
    if (!open || !runId) return;
    const un = listenKernel<{ phase: string; pct: number }>(
      "export.progress",
      (payload) => {
        // 按 phase 去重上报：此前是一次性门闩，4 次运行只留下 3 条 prepare/10
        if (!markedPhasesRef.current.has(payload.phase)) {
          markedPhasesRef.current.add(payload.phase);
          onMarker?.("export_ui_progress", { phase: payload.phase, pct: payload.pct });
        }
        setPhaseText(PHASE_LABELS[payload.phase] ?? payload.phase);
        setPct(payload.pct);
      },
      { runId },
    );
    let cancelled = false;
    void un.then((dispose) => {
      if (cancelled) dispose();
    });
    return () => {
      cancelled = true;
      void un.then((dispose) => dispose());
    };
    // onMarker 稳定引用（App 侧每次渲染重建会重订阅；忽略以保持订阅稳定）
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [open, runId]);

  useEffect(() => {
    if (open) {
      setFormat(initialFormat ?? "docx");
      setDest(initialDest ?? "");
      setPhase("form");
      setPct(0);
      setPhaseText("准备");
      setFail(null);
      markedPhasesRef.current = new Set();
    }
  }, [open, docPath, initialFormat, initialDest]);

  // phase 切换时把焦点移到新阶段的主按钮（三段互斥渲染，焦点此前掉到 body）
  useEffect(() => {
    if (!open) return;
    const target =
      phase === "form"
        ? dest === ""
          ? pickButtonRef.current
          : exportButtonRef.current
        : phase === "error"
          ? retryButtonRef.current
          : null;
    target?.focus();
    // dest 变化不需要重新抢焦点；只在 phase 切换时做
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [phase, open]);

  const pickDest = async () => {
    const chosen = await save({
      defaultPath: defaultName(docPath, format),
      filters: [
        format === "docx"
          ? { name: "Word 文档", extensions: ["docx"] }
          : { name: "PDF", extensions: ["pdf"] },
      ],
    });
    if (typeof chosen === "string" && chosen !== "") setDest(chosen);
  };

  const runExport = async () => {
    if (!docPath || dest === "") return;
    const seq = ++runSeqRef.current;
    markedPhasesRef.current = new Set();
    setFail(null);
    setCancelling(false);
    setRunId(null);
    setPhase("progress");
    setPct(0);
    setPhaseText("准备");
    onMarker?.("export_ui_start", { doc: docPath, dest, format });
    try {
      const saved = await ensureSaved();
      if (!saved) {
        // 独立 code：保存失败与「无法写入目标」是两种完全不同的修复动作
        throw { code: "SAVE_FAILED", message: "保存未完成，导出已中止。" };
      }
      setPhaseText("渲染插图");
      const collected = await collectExportAssets(docPath, renderMermaid);
      if (!collected.ok) {
        // mermaid 渲染失败显式中断（不落空图，spec §2.8）
        throw { code: "EXPORT_FAILED", message: collected.message };
      }
      const activeRunId = newRunId();
      setRunId(activeRunId);
      const result = await exportDoc(
        format === "docx" ? "export.docx" : "export.pdf",
        docPath,
        dest,
        collected.assets,
        // v0.8.0：导出与编辑器同源——章节编号开关的当前偏好值（默认关）。
        loadAppearance().prefs.headingNumbering,
        activeRunId,
      );
      setRunId(null);
      if (seq !== runSeqRef.current) return;
      onMarker?.("export_ui_done", { path: result.path, format: result.format });
      onDone?.(result.path);
      onClose();
    } catch (e) {
      if (seq !== runSeqRef.current) return;
      setRunId(null);
      setCancelling(false);
      if (typeof e === "object" && e !== null && "code" in e && e.code === "CANCELLED") {
        onMarker?.("export_ui_cancelled", { doc: docPath, dest, format });
        onClose();
        return;
      }
      const info = failInfoOf(e);
      setFail(info);
      setPhase("error");
      onMarker?.("export_ui_failed", { title: info.title, guidance: info.guidance });
      // 关闭浮层后组件已卸载：setFail 无效，必须经 onFail 让宿主弹 error toast
      onFail?.(info.title, info.guidance);
    }
  };

  const requestCancel = async () => {
    if (!runId || cancelling) return;
    setCancelling(true);
    setPhaseText("正在取消…");
    try {
      const result = await cancelCommand(runId);
      if (!result.accepted) setPhaseText("无法取消：任务已进入提交或已完成");
    } catch {
      setCancelling(false);
    }
  };

  const failDescId = "export-dialog-fail";

  return (
    <Modal
      open={open}
      onClose={onClose}
      labelledBy="export-dialog-title"
      describedBy={phase === "error" ? failDescId : undefined}
      // dest 为空时「导出」是 disabled，Modal 的 focus() 对 disabled 无效且不会回退
      // 到 focusables()[0]——真实入口（⌘K / 文件树）不传 dest，焦点因此不落入对话框
      initialFocusRef={dest === "" ? pickButtonRef : exportButtonRef}
      role={phase === "error" ? "alertdialog" : "dialog"}
    >
      <h2 id="export-dialog-title" className={styles.title}>
        导出
      </h2>
      {phase === "form" && (
        <div className={styles.body}>
          <div className={styles.row} role="radiogroup" aria-labelledby="export-format-label">
            <span className={styles.rowLabel} id="export-format-label">
              格式
            </span>
            <button
              type="button"
              role="radio"
              aria-checked={format === "docx"}
              tabIndex={format === "docx" ? 0 : -1}
              className={`${styles.formatChip} ${format === "docx" ? styles.formatChipOn : ""}`}
              onClick={() => {
                setFormat("docx");
                setDest((d) => retargetExt(d, "docx"));
              }}
            >
              docx
            </button>
            <button
              type="button"
              role="radio"
              aria-checked={format === "pdf"}
              tabIndex={format === "pdf" ? 0 : -1}
              className={`${styles.formatChip} ${format === "pdf" ? styles.formatChipOn : ""}`}
              onClick={() => {
                setFormat("pdf");
                setDest((d) => retargetExt(d, "pdf"));
              }}
            >
              PDF
            </button>
          </div>
          <div className={styles.row}>
            <label className={styles.rowLabel} htmlFor="export-dest">
              目标
            </label>
            <input
              id="export-dest"
              className={styles.dest}
              value={dest}
              placeholder="选择导出目标（须在库外）"
              aria-describedby="export-dest-hint"
              aria-invalid={dest !== "" && !/\.(docx|pdf)$/i.test(dest)}
              onChange={(e) => setDest(e.target.value)}
            />
            <Button ref={pickButtonRef} variant="ghost" onClick={pickDest}>
              选取…
            </Button>
          </div>
          <p id="export-dest-hint" className={styles.hint}>
            目标须在库外，扩展名与格式一致。
          </p>
          <div className={styles.actions}>
            <Button
              ref={exportButtonRef}
              variant="primary"
              disabled={dest === ""}
              onClick={() => void runExport()}
            >
              导出
            </Button>
            <Button variant="ghost" onClick={onClose}>
              取消
            </Button>
          </div>
        </div>
      )}
      {phase === "progress" && (
        <div className={styles.body}>
          <div className={styles.progressHead}>
            <span className={styles.progressPhase} role="status" aria-live="polite">
              {phaseText}
            </span>
            <span className={styles.progressPct}>{pct}%</span>
          </div>
          <div
            className={styles.progressTrack}
            role="progressbar"
            aria-label="导出进度"
            aria-valuemin={0}
            aria-valuemax={100}
            aria-valuenow={pct}
            aria-valuetext={`${phaseText} ${pct}%`}
          >
            <div className={styles.progressFill} style={{ transform: `scaleX(${pct / 100})` }} />
          </div>
          <div className={styles.actions}>
            <Button
              variant="ghost"
              disabled={cancelling || runId === null}
              onClick={() => void requestCancel()}
            >
              {cancelling ? "正在取消…" : "取消导出"}
            </Button>
            <Button variant="ghost" onClick={onClose}>
              后台继续
            </Button>
          </div>
        </div>
      )}
      {phase === "error" && fail && (
        <div className={styles.body}>
          <div className={styles.failTitle} role="alert">
            {fail.title}
          </div>
          <p className={styles.failGuidance} id={failDescId}>
            {fail.guidance}
          </p>
          {fail.detail !== "" && (
            <details className={styles.failDetail}>
              <summary>查看原始明细</summary>
              <pre>{fail.detail}</pre>
            </details>
          )}
          <div className={styles.actions}>
            <Button
              ref={retryButtonRef}
              variant="primary"
              onClick={() => void runExport()}
            >
              重试
            </Button>
            <Button variant="ghost" onClick={onClose}>
              关闭
            </Button>
          </div>
        </div>
      )}
    </Modal>
  );
}

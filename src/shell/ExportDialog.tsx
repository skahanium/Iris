// M3 S6 导出浮层（屏 10）：格式/目标 → 进度 → 完成/失败。
//
// 取消语义（commands.md M3 冻结）：v0.5.0 不承诺中途取消——「取消」= 关闭浮层、
// 任务继续，结果以 export.done 为准。失败态必须给可执行修复指引（spec §2.8，
// 不静默降级）；mermaid 渲染失败同样显式报错，不落空图。
// 视觉语言按屏 10 评审结论：--overlay 遮罩（无模糊）+ 纸白浮层（发丝描边、
// 无阴影）；格式选中 = 朱砂侧线 + 淡朱砂底；焦点环 --focus-outline。

import { useEffect, useRef, useState } from "react";
import { save } from "@tauri-apps/plugin-dialog";

import { Modal } from "./Modal";
import { listenKernel } from "../ipc/events";
import { collectExportAssets } from "../ipc/exportAssets";
import { exportDoc } from "../ipc/commands";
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
  onClose: () => void;
  /** 导出成功（用于宿主 toast） */
  onDone?: (path: string) => void;
  /** 测试构建专用：状态/结果上报（E1 marker） */
  onMarker?: (step: string, data: Record<string, unknown>) => void;
}

type Phase = "form" | "progress" | "error";

interface FailInfo {
  title: string;
  guidance: string;
}

const PHASE_LABELS: Record<string, string> = {
  prepare: "准备",
  filter: "转换 · 过滤",
  render: "渲染",
  pandoc: "转换 · Pandoc",
  typst: "编译 PDF · Typst",
  write: "写入",
};

function failInfoOf(e: unknown): FailInfo {
  const code = (e as { code?: string } | null)?.code ?? "";
  const message =
    e && typeof e === "object" && "message" in e
      ? String((e as { message: unknown }).message)
      : String(e);
  switch (code) {
    case "EXPORT_DEPENDENCY":
      return { title: "导出依赖不可用", guidance: message };
    case "EXPORT_FAILED":
      return { title: "导出失败", guidance: message };
    case "IO":
    case "PERMISSION_DENIED":
      return {
        title: "无法写入目标",
        guidance: `请检查目标路径是否可写、所在磁盘是否已满、路径是否在库外。${message}`,
      };
    case "INVALID_PARAMS":
      return { title: "目标路径无效", guidance: message };
    case "DOC_NOT_FOUND":
      return { title: "文档不存在", guidance: message };
    default:
      return { title: "导出失败", guidance: message };
  }
}

function defaultName(docPath: string | null, format: ExportFormat): string {
  const base = (docPath ?? "未命名").split("/").pop() ?? "未命名";
  return base.replace(/\.md$/i, "") + "." + format;
}

export function ExportDialog({
  open,
  docPath,
  initialFormat,
  initialDest,
  ensureSaved,
  onClose,
  onDone,
  onMarker,
}: ExportDialogProps) {
  // 初值取 props：首帧「导出」就必须可用——disabled 按钮吃不下 Modal 的
  // 初始焦点，E1 的 Return 驱动会落空
  const [format, setFormat] = useState<ExportFormat>(initialFormat ?? "docx");
  const [dest, setDest] = useState(initialDest ?? "");
  const [phase, setPhase] = useState<Phase>("form");
  const [phaseText, setPhaseText] = useState("准备");
  const [pct, setPct] = useState(0);
  const [fail, setFail] = useState<FailInfo | null>(null);
  const exportButtonRef = useRef<HTMLButtonElement>(null);
  const runSeqRef = useRef(0);
  const progressMarkedRef = useRef(false);

  // 进度事件：只在打开期间订阅（取消=关浮层后不再更新界面，任务继续）
  useEffect(() => {
    if (!open) return;
    const un = listenKernel<{ phase: string; pct: number }>(
      "export.progress",
      (payload) => {
        if (!progressMarkedRef.current) {
          progressMarkedRef.current = true;
          onMarker?.("export_ui_progress", {
            phase: payload.phase,
            pct: payload.pct,
          });
        }
        setPhaseText(PHASE_LABELS[payload.phase] ?? payload.phase);
        setPct(payload.pct);
      },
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
  }, [open]);

  useEffect(() => {
    if (open) {
      setFormat(initialFormat ?? "docx");
      setDest(initialDest ?? "");
      setPhase("form");
      setPct(0);
      setPhaseText("准备");
      setFail(null);
      progressMarkedRef.current = false;
    }
  }, [open, docPath, initialFormat, initialDest]);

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
    setFail(null);
    setPhase("progress");
    setPct(0);
    setPhaseText("准备");
    onMarker?.("export_ui_start", { doc: docPath, dest, format });
    try {
      const saved = await ensureSaved();
      if (!saved) {
        throw { code: "IO", message: "保存未完成，导出已中止；请先解决保存失败再重试。" };
      }
      const collected = await collectExportAssets(docPath);
      if (!collected.ok) {
        // mermaid 渲染失败显式中断（不落空图，spec §2.8）
        throw { code: "EXPORT_FAILED", message: collected.message };
      }
      const result = await exportDoc(
        format === "docx" ? "export.docx" : "export.pdf",
        docPath,
        dest,
        collected.assets,
      );
      if (seq !== runSeqRef.current) return;
      onMarker?.("export_ui_done", { path: result.path, format: result.format });
      onDone?.(result.path);
      onClose();
    } catch (e) {
      if (seq !== runSeqRef.current) return;
      const info = failInfoOf(e);
      setFail(info);
      setPhase("error");
      onMarker?.("export_ui_failed", {
        title: info.title,
        guidance: info.guidance,
      });
    }
  };

  return (
    <Modal
      open={open}
      onClose={phase === "progress" ? onClose : onClose}
      labelledBy="export-dialog-title"
      initialFocusRef={exportButtonRef}
    >
      <h2 id="export-dialog-title" className={styles.title}>
        导出
      </h2>
      {phase === "form" && (
        <div className={styles.body}>
          <div className={styles.row}>
            <span className={styles.rowLabel}>格式</span>
            <button
              type="button"
              role="radio"
              aria-checked={format === "docx"}
              className={`${styles.formatChip} ${format === "docx" ? styles.formatChipOn : ""}`}
              onClick={() => setFormat("docx")}
            >
              docx
            </button>
            <button
              type="button"
              role="radio"
              aria-checked={format === "pdf"}
              className={`${styles.formatChip} ${format === "pdf" ? styles.formatChipOn : ""}`}
              onClick={() => setFormat("pdf")}
            >
              PDF
            </button>
          </div>
          <div className={styles.row}>
            <span className={styles.rowLabel}>目标</span>
            <input
              className={styles.dest}
              value={dest}
              placeholder="选择导出目标（须在库外）"
              onChange={(e) => setDest(e.target.value)}
            />
            <button type="button" className={styles.ghostBtn} onClick={pickDest}>
              选取…
            </button>
          </div>
          <div className={styles.actions}>
            <button
              type="button"
              ref={exportButtonRef}
              className={styles.primaryBtn}
              disabled={dest === ""}
              onClick={() => void runExport()}
            >
              导出
            </button>
            <button type="button" className={styles.ghostBtn} onClick={onClose}>
              取消
            </button>
          </div>
        </div>
      )}
      {phase === "progress" && (
        <div className={styles.body}>
          <div className={styles.progressHead}>
            <span className={styles.progressPhase}>{phaseText}</span>
            <span className={styles.progressPct}>{pct}%</span>
          </div>
          <div className={styles.progressTrack}>
            <div className={styles.progressFill} style={{ width: `${pct}%` }} />
          </div>
          <div className={styles.actions}>
            {/* v0.5.0：取消 = 关闭浮层、任务继续（commands.md M3 冻结） */}
            <button type="button" className={styles.ghostBtn} onClick={onClose}>
              取消
            </button>
          </div>
        </div>
      )}
      {phase === "error" && fail && (
        <div className={styles.body}>
          <div className={styles.failTitle}>{fail.title}</div>
          <p className={styles.failGuidance}>{fail.guidance}</p>
          <div className={styles.actions}>
            <button
              type="button"
              className={styles.primaryBtn}
              onClick={() => void runExport()}
            >
              重试
            </button>
            <button type="button" className={styles.ghostBtn} onClick={onClose}>
              关闭
            </button>
          </div>
        </div>
      )}
    </Modal>
  );
}

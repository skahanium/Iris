#!/usr/bin/env bash
# M3 S6 导出 UI 验收（macOS，E1）：真实应用 + 窗口级截图 + 机器断言。
#
# 覆盖（docs/m3/s6-export-ui.md §5 验收表）：
#   - UI：导出浮层三态（常规/进度/失败）截图 + 磁盘对账（docx/PDF 产物）
#   - 契约：失败注入显式（目标只读=IO；mermaid 渲染失败=EXPORT_FAILED）
#   - 黄金样例：accept-m3-export.sh 全量回归输出落证据
#   - 彩排：真实报告半成稿（dogfood/m3/report-draft.md）导出 docx + 投稿版 PDF
#
# marker 契约（ExportDialog 经 App testMarker 上报）：
#   export_ui_open {format,dest} / export_ui_progress {phase,pct}
#   export_ui_done {path,format} / export_ui_failed {title,guidance}
#
# 证据：m3-s6-{markers.jsonl,summary.txt,vault-{before,after}.sha256,
#            form,progress,fail}.png + m3-s6-report-draft.{docx,pdf} + m3-s6-golden.txt
# 前置：pnpm tauri build --debug --no-bundle；辅助功能权限；屏幕录制权限。
# 用法：bash scripts/accept-m3-s6.sh [--force] [--out <目录>] [--skip-build] [--help]
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
PY="${MIMO_PYTHON:-python3}"
APP="$ROOT/target/debug/iris-app"
WORK="$(mktemp -d)"
VAULT="$ROOT/dogfood/m3"
EV="$WORK/evidence"
# v0.6.0 S12 修：lib 必须在首次使用 evidence_version_dir 之前 source
# （v0.5.3 的 S1 把 OUT 改成 evidence_version_dir，但 source 在其后——
#  函数还不存在，`command not found` 后 set -e 退出；脚本此前未实跑故未暴露）。
# v0.12.20：参数解析与脏树守卫必须早于 evidence_version_dir——否则
#   CURRENT_MILESTONE_DIR 为空时连 --help / 显式 --out 都先 exit 2（CI 的
#   --out "$RUNNER_TEMP/…" 步骤因此必然失败）。仅未给 --out 时才推导里程碑目录。
# shellcheck source=lib/evidence-out.sh
. "$ROOT/scripts/lib/evidence-out.sh"
OUT=""
# 进度截图口径：skipped = 导出过快未截到进度态（显式 SKIP，不复制 form 图冒充）。
# 必须初始化：set -u 下若 A1 段未执行，summary 引用它会崩。
PROGRESS_CAPTURE="not-run"
FORCE=0
SKIP_BUILD=0

usage() {
  cat <<'EOF'
用法：bash scripts/accept-m3-s6.sh [--force] [--out <目录>] [--skip-build] [--help]
  --force       覆盖已存在的证据文件（缺省拒绝覆盖）
  --out <目录>  证据目录（缺省 docs/<当前里程碑>/evidence/v<版本>，evidence_version_dir 推导）
  --skip-build  跳过 pnpm tauri build（调试用；正式证据请勿加）
  --help        显示本帮助
EOF
}

while [ $# -gt 0 ]; do
  case "$1" in
    --force) FORCE=1 ;;
    --out)
      OUT="${2:-}"
      shift
      ;;
    --skip-build) SKIP_BUILD=1 ;;
    -h | --help)
      usage
      exit 0
      ;;
    *)
      echo "未知参数：$1" >&2
      usage >&2
      exit 2
      ;;
  esac
  shift
done

# 先解析参数（--help 在任何守卫/里程碑推导前生效），再跑脏树守卫；
# 仅未显式给出 --out 时才推导当前里程碑证据目录（fail-closed 语义与错误文案不变）。
evidence_guard_clean_tree || exit 2
if [ -z "$OUT" ]; then
  OUT="$(evidence_version_dir)"
fi

# v0.5.3 自查 D5：改走 lib/evidence-out.sh 的守卫。原内联 case 只拒
# docs/(m1a|m1b|m2)/evidence，**不拒「目录内已有 git 已跟踪文件」**——v0.5.2 的 S4
# 把 v0.5.1/gates.txt 入库后，写死 v0.5.1 的缺省路径就成了「指向已入库历史证据」。
OUT="$(IRIS_EVIDENCE_FORCE="$FORCE" evidence_guard_dir "$OUT")" || {
  echo "  可执行做法：不指定 --out（写临时目录）/ --out <新目录> / 确需覆盖时追加 --force" >&2
  exit 2
}

EVIDENCE_FILES=(
  m3-s6-form.png
  m3-s6-progress.png
  m3-s6-fail.png
  m3-s6-markers.jsonl
  m3-s6-summary.txt
  m3-s6-vault-before.sha256
  m3-s6-vault-after.sha256
  m3-s6-report-draft.docx
  m3-s6-report-draft.pdf
  m3-s6-golden.txt
)
if [ "$FORCE" -eq 0 ]; then
  existing=()
  for f in "${EVIDENCE_FILES[@]}"; do
    [ -e "$OUT/$f" ] && existing+=("$f")
  done
  if [ "${#existing[@]}" -gt 0 ]; then
    echo "已存在证据：${OUT}/{${existing[*]}}（docs/README 维护规则 8）" >&2
    echo "确认要覆盖请加 --force，或用 --out 写到别处" >&2
    exit 2
  fi
fi
mkdir -p "$EV" "$WORK/out" "$WORK/ro"
chmod 555 "$WORK/ro"

# 失败注入用：含非法 mermaid 的文档（collectExportAssets 显式中断）
cat >"$VAULT/broken-mmd.md" <<'MD'
# 坏图注入

```mermaid
flowchart LR
  A[ --> ]]][ 不合法
```

正文。
MD

hash_vault() {
  # broken-mmd.md 是失败注入临时件（B2 后即删），不参与零写入对账
  find "$VAULT" -type f \( -name '*.md' -o -name 'iris.yaml' -o -name '*.png' \) \
    ! -name 'broken-mmd.md' -print0 |
    sort -z | xargs -0 shasum -a 256
}

wait_marker() { # 固定串，重试次数（0.1s）——只看当前段的 markers.jsonl
  local pattern=$1 tries=${2:-100}
  local i=0
  while [ "$i" -lt "$tries" ]; do
    if [ -f "$EV/markers.jsonl" ] && grep -Fq "$pattern" "$EV/markers.jsonl"; then
      return 0
    fi
    sleep 0.1
    i=$((i + 1))
  done
  return 1
}

finish_segment() {
  # 段间清场：marker 归档到全量日志，避免跨段 wait_marker 误命中旧条目
  [ -f "$EV/markers.jsonl" ] && cat "$EV/markers.jsonl" >>"$EV/markers-all.jsonl"
  rm -f "$EV/markers.jsonl"
}

die() {
  echo "失败：$1" >&2
  [ -f "$EV/markers.jsonl" ] && tail -20 "$EV/markers.jsonl" >&2
  exit 1
}

shot_window() { # 输出文件（窗口级截图，同 S4/S5 口径）
  local shot="$1"
  local winid_src="$WORK/winid.swift"
  cat >"$winid_src" <<'SWIFT'
import CoreGraphics
import Foundation

let list = CGWindowListCopyWindowInfo([.optionOnScreenOnly, .excludeDesktopElements], kCGNullWindowID) as? [[String: Any]] ?? []
var best: (Int, Double) = (0, 0)
for w in list {
    let owner = (w[kCGWindowOwnerName as String] as? String ?? "").lowercased()
    let layer = w[kCGWindowLayer as String] as? Int ?? -1
    guard owner.contains("iris"), layer == 0 else { continue }
    let num = w[kCGWindowNumber as String] as? Int ?? 0
    let bounds = w[kCGWindowBounds as String] as? [String: Any] ?? [:]
    let area = (bounds["Width"] as? Double ?? 0) * (bounds["Height"] as? Double ?? 0)
    if area > best.1 { best = (num, area) }
}
print(best.0)
SWIFT
  local winid
  if ! winid="$(swift "$winid_src" 2>"$WORK/winid.err")" || [ -z "$winid" ]; then
    cat "$WORK/winid.err" >&2
    die "无法取得 iris 窗口 ID（辅助功能/屏幕录制权限？）"
  fi
  if screencapture -x -l"$winid" "$shot" 2>"$WORK/shot.err"; then
    echo "截图方式：screencapture -l ${winid}"
  else
    cat "$WORK/shot.err" >&2
    die "窗口截图失败"
  fi
  [ -s "$shot" ] || die "截图为空"
  SHOT_GZ="$(gzip -c "$shot" | wc -c | tr -d ' ')"
  [ "${SHOT_GZ:-0}" -gt 12000 ] || die "截图疑似被屏幕录制权限拦截（gzip=${SHOT_GZ}）"
}

press_export() {
  # 浮层初始焦点在「导出」；Return = 真实键盘路径触发
  osascript -e 'tell application "System Events" to key code 36' \
    2>"$WORK/key.err" || {
    cat "$WORK/key.err" >&2
    die "无法发送键盘事件（辅助功能权限？）"
  }
}

launch_app() { # $1 = IRIS_TEST_DOC
  IRIS_TEST_HOOK=1 IRIS_TEST_VAULT="$VAULT" IRIS_TEST_DOC="$1" \
    IRIS_TEST_EXPORT_DRIVE="$2" \
    IRIS_EVIDENCE_DIR="$EV" IRIS_AUDIT_DIR="$WORK/audit" \
    "$APP" >"$WORK/render-$3.log" 2>&1 &
  PID=$!
  trap 'kill -9 "$PID" 2>/dev/null || true' EXIT
  wait_marker "editor_ready" 150 || die "editor_ready 超时（$3）"
  osascript -e 'tell application "System Events" to tell process "iris-app" to set frontmost to true' \
    2>/dev/null || die "无法把 iris-app 置前"
  wait_marker "export_ui_open" 150 || die "export_ui_open 超时（$3）"
}

HASH_BEFORE="$(hash_vault)"
echo "$HASH_BEFORE" >"$EV/vault-before.sha256"

if [ "$SKIP_BUILD" -eq 0 ]; then
  echo "构建应用（debug）…"
  (cd "$ROOT" && pnpm tauri build --debug --no-bundle >"$WORK/build.log" 2>&1) || {
    echo "构建失败" >&2
    tail -30 "$WORK/build.log" >&2
    exit 1
  }
fi
[ -x "$APP" ] || die "缺少应用二进制：$APP"

echo "== 段 A1：docx 导出（彩排主体 report-draft.md，含 mermaid 通道）"
launch_app "report-draft.md" "docx:$WORK/out/report-draft.docx" a1
sleep 0.3
shot_window "$EV/m3-s6-form.png"
press_export
# 进度态截图：截不到就显式记 SKIP，**不复制 form 图冒充**（此前 cp form.png
# progress.png 是伪造证据）。docx 导出全程约 360ms，窗口内常截不到——PDF 段有
# typst 阶段更慢，是更可靠的取证点。
if wait_marker "export_ui_progress" 60; then
  shot_window "$EV/m3-s6-progress.png"
  PROGRESS_CAPTURE="captured"
else
  echo "（导出过快未截到进度态；记为 SKIP，不冒充）"
  PROGRESS_CAPTURE="skipped"
fi
wait_marker "export_ui_done" 900 || die "export_ui_done 超时（docx）"
kill -9 "$PID" 2>/dev/null || true
trap - EXIT
[ -s "$WORK/out/report-draft.docx" ] || die "docx 产物缺失"

"$PY" - "$WORK/out/report-draft.docx" <<'PY' || die "docx 文本层对账未通过"
import sys, zipfile, re
with zipfile.ZipFile(sys.argv[1]) as z:
    xml = z.read("word/document.xml").decode("utf-8")
text = re.sub(r"<[^>]+>", "", xml)
need = ["摘要", "注意力变体", "图 1", "表 1", "实验设置", "结论与下一步"]
missing = [s for s in need if s not in text]
if missing:
    print("docx 缺关键内容：", missing, file=sys.stderr)
    raise SystemExit(1)
print("docx 文本层对账通过：", "、".join(need))
PY
finish_segment

echo "== 段 A2：PDF 导出（投稿版演示）"
launch_app "report-draft.md" "pdf:$WORK/out/report-draft.pdf" a2
sleep 0.3
press_export
wait_marker "export_ui_done" 900 || die "export_ui_done 超时（pdf）"
kill -9 "$PID" 2>/dev/null || true
trap - EXIT
[ -s "$WORK/out/report-draft.pdf" ] || die "pdf 产物缺失"
"$PY" - "$WORK/out/report-draft.pdf" <<'PY' || die "pdf 文本层对账未通过"
import sys
from pypdf import PdfReader
text = "".join((p.extract_text() or "") for p in PdfReader(sys.argv[1]).pages)
# pypdf 抽 CJK 带字间空格（字体定位），比对前归一空白
flat = "".join(text.split())
need = ["摘要", "注意力变体", "结论与下一步"]
missing = [s for s in need if s not in flat]
if missing:
    print("pdf 缺关键内容：", missing, file=sys.stderr)
    raise SystemExit(1)
print(f"pdf 文本层对账通过：{len(flat)} chars，含 {'、'.join(need)}")
PY
finish_segment

echo "== 段 B1：失败注入——目标只读（IO，须给可执行修复指引）"
launch_app "report-draft.md" "docx:$WORK/ro/report-draft.docx" b1
sleep 0.3
press_export
wait_marker "export_ui_failed" 300 || die "export_ui_failed 超时（只读目标）"
shot_window "$EV/m3-s6-fail.png"
kill -9 "$PID" 2>/dev/null || true
trap - EXIT
"$PY" - "$EV/markers.jsonl" <<'PY' || die "失败态指引断言未通过"
import json, sys
for line in open(sys.argv[1], encoding="utf-8"):
    try:
        v = json.loads(line)
    except Exception:
        continue
    if v.get("step") == "export_ui_failed":
        data = v.get("data") or {}
        title = data.get("title") or ""
        guide = data.get("guidance") or ""
        if not title or len(guide) < 8:
            print("失败态缺可执行指引：", data, file=sys.stderr)
            raise SystemExit(1)
        # 负向断言：指引必须是「下一步做什么」，不得是内核原始 stderr / GHC backtrace。
        # 此前只查 len(guide) >= 8，一段 905 字符的 backtrace（含 HasCallStack 与
        # libraries/ghc-internal）轻松通过，而用户看到的是 Haskell 调用栈。
        for bad in ("HasCallStack", "ghc-internal", "libraries/ghc", "rsvg-convert"):
            if bad in guide:
                print(f"失败态指引含内核原始输出（{bad}）：", guide[:200], file=sys.stderr)
                raise SystemExit(1)
        print("失败态指引：", title, "→", guide[:80])
        break
else:
    raise SystemExit(1)
PY
finish_segment

echo "== 段 B2：失败注入——mermaid 渲染失败（显式中断，不落空图）"
launch_app "broken-mmd.md" "pdf:$WORK/out/broken.pdf" b2
sleep 0.3
press_export
wait_marker "export_ui_failed" 300 || die "export_ui_failed 超时（mermaid）"
kill -9 "$PID" 2>/dev/null || true
trap - EXIT
[ ! -e "$WORK/out/broken.pdf" ] || die "mermaid 失败不应产出 PDF"
grep -Fq "mermaid 渲染失败" "$EV/markers.jsonl" || die "mermaid 失败消息未上报"
finish_segment
rm -f "$VAULT/broken-mmd.md"

echo "== 段 C：黄金样例全量回归（accept-m3-export.sh）"
if bash "$ROOT/scripts/accept-m3-export.sh" >"$EV/golden-run.txt" 2>&1; then
  echo "黄金样例回归通过"
else
  echo "黄金样例回归失败" >&2
  tail -30 "$EV/golden-run.txt" >&2
  die "黄金样例回归未通过"
fi

echo "== 磁盘对账：dogfood 库零写入"
HASH_AFTER="$(hash_vault)"
echo "$HASH_AFTER" >"$EV/vault-after.sha256"
[ "$HASH_BEFORE" = "$HASH_AFTER" ] || die "导出过程改动了 vault 文件"

cp "$WORK/out/report-draft.docx" "$EV/m3-s6-report-draft.docx"
cp "$WORK/out/report-draft.pdf" "$EV/m3-s6-report-draft.pdf"
cp "$EV/golden-run.txt" "$EV/m3-s6-golden.txt"

echo "== 写入证据（${OUT}）"
mkdir -p "$OUT"
cp "$EV/markers-all.jsonl" "$OUT/m3-s6-markers.jsonl"
cp "$EV/vault-before.sha256" "$OUT/m3-s6-vault-before.sha256"
cp "$EV/vault-after.sha256" "$OUT/m3-s6-vault-after.sha256"
cp "$EV/m3-s6-form.png" "$OUT/m3-s6-form.png"
cp "$EV/m3-s6-progress.png" "$OUT/m3-s6-progress.png"
cp "$EV/m3-s6-fail.png" "$OUT/m3-s6-fail.png"
cp "$EV/m3-s6-report-draft.docx" "$OUT/m3-s6-report-draft.docx"
cp "$EV/m3-s6-report-draft.pdf" "$OUT/m3-s6-report-draft.pdf"
cp "$EV/m3-s6-golden.txt" "$OUT/m3-s6-golden.txt"
{
  echo "M3 S6 导出 UI 验收（v0.5.1）"
  echo "date=$(date -u +%Y-%m-%dT%H:%M:%SZ)"
  evidence_meta_lines
  echo "app=$APP"
  echo "export_docx=report-draft.docx ok（文本层含摘要/图 1/表 1）"
  echo "export_pdf=report-draft.pdf ok（投稿版演示）"
  echo "fail_io=readonly dest → export_ui_failed（可执行指引）"
  echo "fail_mermaid=broken-mmd.md → 显式中断，无产物"
  echo "progress_capture=${PROGRESS_CAPTURE}（skipped = 导出过快未截到进度态，显式 SKIP，不冒充）"
  echo "golden=accept-m3-export.sh PASS（见 m3-s6-golden.txt）"
  echo "vault_sha256_unchanged=true"
  echo "ok=E1"
} | tee "$OUT/m3-s6-summary.txt"

echo "PASS：S6 导出 UI 证据已写入 ${OUT}（人工核对见 m3-s6-manual-check.md）"

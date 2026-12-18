#!/usr/bin/env bash
# M3 S7 收口验收（macOS，E1）：DoD 真实报告 + 失败注入 + 黄金回归 + 磁盘对账。
#
# 覆盖（docs/m3/s7-closeout.md §4.1–§4.2）：
#   - DoD：dogfood/m3/report-final.md（真实材料定稿，图表/公式/脚注/callout/
#     交叉引用/合并表格/块锚点/跨文档块嵌入）经真实应用导出 docx + PDF；
#   - 渲染：真实应用打开定稿，callout/题注/公式/mermaid 渲染计数与窗口截图；
#   - 失败注入：目标只读（IO）、mermaid 渲染失败（EXPORT_FAILED）、
#     Pandoc 缺失 / 版本不符（EXPORT_DEPENDENCY，带可执行修复指引）；
#   - 黄金样例回归：accept-m3-export.sh 全量（三件套对拍）；
#   - 磁盘对账：dogfood 库前后 sha256 一致（导出零写入）。
#
# 证据：m3-s7-{report-final.docx,pdf,rendered.png,markers.jsonl,summary.txt,
#              vault-{before,after}.sha256,golden.txt}
# 前置：pnpm tauri build --debug --no-bundle；辅助功能权限；屏幕录制权限；
#       bash scripts/fetch-export-deps.sh；黄金 PDF 文本层需要 pypdf（MIMO_PYTHON）。
# 用法：bash scripts/accept-m3-s7.sh [--force] [--out <目录>] [--skip-build] [--help]
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
PY="${MIMO_PYTHON:-python3}"
APP="$ROOT/target/debug/iris-app"
WORK="$(mktemp -d)"
VAULT="$ROOT/dogfood/m3"
EV="$WORK/evidence"

# v0.8.0：章节编号按偏好断言——偏好关（默认）→ 计数必须为 0；开启 → 必须 ≥1。
numbering_on() {
  "$PY" - "$EV/markers.jsonl" <<'PY'
import json, sys
on = False
try:
    for line in open(sys.argv[1], encoding="utf-8"):
        if not line.strip():
            continue
        v = json.loads(line)
        if v.get("step") not in ("settings_effective", "appearance_effective", "appearance_loaded"):
            continue
        d = v.get("data") or {}
        if "headingNumbering" in d:
            on = bool(d["headingNumbering"])
        elif "heading_numbering" in d:
            on = bool(d["heading_numbering"])
except FileNotFoundError:
    pass
print("on" if on else "off")
PY
}

# v0.6.0 S12 修：lib 必须在首次使用 evidence_version_dir 之前 source
# （v0.5.3 的 S1 把 OUT 改成 evidence_version_dir，但 source 在其后——
#  函数还不存在，`command not found` 后 set -e 退出；脚本此前未实跑故未暴露）。
# v0.12.20：参数解析与脏树守卫必须早于 evidence_version_dir——否则
#   CURRENT_MILESTONE_DIR 为空时连 --help / 显式 --out 都先 exit 2（CI 的
#   --out "$RUNNER_TEMP/…" 步骤因此必然失败）。仅未给 --out 时才推导里程碑目录。
# shellcheck source=lib/evidence-out.sh
. "$ROOT/scripts/lib/evidence-out.sh"
OUT=""
DOC="report-final.md"
FORCE=0
SKIP_BUILD=0

usage() {
  cat <<'EOF'
用法：bash scripts/accept-m3-s7.sh [--force] [--out <目录>] [--skip-build] [--help]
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
  m3-s7-rendered.png
  m3-s7-report-final.docx
  m3-s7-report-final.pdf
  m3-s7-markers.jsonl
  m3-s7-summary.txt
  m3-s7-vault-before.sha256
  m3-s7-vault-after.sha256
  m3-s7-golden.txt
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
cleanup() {
  rm -f "$VAULT/broken-mmd.md"
}
trap cleanup EXIT

# Pandoc 版本不符注入：首行版本不是锁定的 3.14
cat >"$WORK/fake-pandoc" <<'SH'
#!/bin/sh
echo 'pandoc 9.99'
SH
chmod 755 "$WORK/fake-pandoc"

hash_vault() {
  # broken-mmd.md 是失败注入临时件，不参与零写入对账；.iris/ 是缓存。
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
  [ -f "$EV/markers.jsonl" ] && cat "$EV/markers.jsonl" >>"$EV/markers-all.jsonl"
  rm -f "$EV/markers.jsonl"
}

die() {
  echo "失败：$1" >&2
  [ -f "$EV/markers.jsonl" ] && tail -20 "$EV/markers.jsonl" >&2
  exit 1
}

shot_window() { # 输出文件（窗口级截图，同 S4/S5/S6 口径）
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
  osascript -e 'tell application "System Events" to key code 36' \
    2>"$WORK/key.err" || {
    cat "$WORK/key.err" >&2
    die "无法发送键盘事件（辅助功能权限？）"
  }
}

scroll_editor() { # $1 = Page Down 次数（编辑器 autoFocus；Page Down 滚动视口）
  local n="${1:-1}" i=0
  while [ "$i" -lt "$n" ]; do
    osascript -e 'tell application "System Events" to key code 121' \
      2>"$WORK/key.err" || {
      cat "$WORK/key.err" >&2
      die "无法发送 Page Down（辅助功能权限？）"
    }
    sleep 0.4
    i=$((i + 1))
  done
}

launch_app() { # $1=doc $2=export_drive $3=tag $4=pandoc_override $5=scroll_to
  local doc="$1" drive="$2" tag="$3" pandoc_override="${4:-}" scroll_to="${5:-}"
  local -a envs=(
    "IRIS_TEST_HOOK=1"
    "IRIS_TEST_VAULT=$VAULT"
    "IRIS_TEST_DOC=$doc"
    "IRIS_EVIDENCE_DIR=$EV"
    "IRIS_AUDIT_DIR=$WORK/audit"
  )
  [ -n "$drive" ] && envs+=("IRIS_TEST_EXPORT_DRIVE=$drive")
  [ -n "$pandoc_override" ] && envs+=("IRIS_PANDOC=$pandoc_override")
  [ -n "$scroll_to" ] && envs+=("IRIS_TEST_SCROLL_TO=$scroll_to")
  env "${envs[@]}" "$APP" >"$WORK/render-$tag.log" 2>&1 &
  PID=$!
  trap 'kill -9 "$PID" 2>/dev/null || true' EXIT
  wait_marker "editor_ready" 150 || die "editor_ready 超时（${tag}）"
  osascript -e 'tell application "System Events" to tell process "iris-app" to set frontmost to true' \
    2>/dev/null || die "无法把 iris-app 置前"
  if [ -n "$drive" ]; then
    wait_marker "export_ui_open" 150 || die "export_ui_open 超时（${tag}）"
  fi
}

max_count() { # max_count <step> <field> → 该段 markers 里字段最大值
  "$PY" - "$EV/markers.jsonl" "$1" "$2" <<'PY'
import json, sys
path, step, field = sys.argv[1], sys.argv[2], sys.argv[3]
best = 0
for line in open(path, encoding="utf-8"):
    try:
        v = json.loads(line)
    except Exception:
        continue
    if v.get("step") == step:
        best = max(best, int((v.get("data") or {}).get(field) or 0))
print(best)
PY
}

wait_count() { # wait_count <step> <field> <至少> [重试次数]
  local step=$1 field=$2 want=$3 tries=${4:-100} i=0 got=0
  while [ "$i" -lt "$tries" ]; do
    got="$(max_count "$step" "$field")"
    [ "$got" -ge "$want" ] && return 0
    sleep 0.1
    i=$((i + 1))
  done
  echo "等待计数超时：${step}.${field} 期望 ≥${want}，实际 ${got}" >&2
  return 1
}

counts_ready() { # 本轮渲染证据所需的组件是否都已出现（max 计数，跨屏累计）
  [ "$(max_count longform_views_rendered callout)" -ge 1 ] &&
    [ "$(max_count longform_views_rendered figure)" -ge 1 ] &&
    [ "$(max_count longform_views_rendered table_caption)" -ge 1 ] &&
    [ "$(max_count longform_views_rendered footnote_marker)" -ge 1 ] &&
    [ "$(max_count longform_rendered mermaid_svg)" -ge 1 ] &&
    [ "$(max_count longform_rendered math_block)" -ge 1 ]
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

echo "== 段 0：真实应用打开定稿（渲染 + 窗口截图）"
launch_app "$DOC" "" render
# 首屏只渲染视口内组件；逐屏下翻，让 figure/callout/mermaid/表格依次入镜。
# 计数取整段最大值（S4 的 scroll_to 只适用短 fixture；长报告用 Page Down）。
# 滚动步长随插图加载后的布局变化，不能写死次数：翻到所需组件全部出现过为止。
scrolled=0
for _ in $(seq 1 10); do
  scroll_editor 1
  scrolled=$((scrolled + 1))
  sleep 0.5
  if counts_ready; then
    break
  fi
done
sleep 0.5
# 计数是整段最大值（跨屏累计）；截图要回到固定观感位置：Cmd+Up 到文档开头，
# 再 Page Down 三屏，正落在「图 1 + callout」所在页（试跑截图验证过），最后按
# 一次 Down 把光标移出标题，让语法标记按 spec §3.1 隐藏。
osascript -e 'tell application "System Events" to key code 126 using command down' 2>/dev/null || true
sleep 0.5
scroll_editor 3
sleep 0.5
osascript -e 'tell application "System Events" to key code 125' 2>/dev/null || true
sleep 0.4
shot_window "$EV/m3-s7-rendered.png"
wait_marker "longform_views_rendered" 200 || die "未收到 longform_views_rendered（渲染计数）"
wait_marker "longform_rendered" 200 || die "未收到 longform_rendered（公式/mermaid 计数）"
callout="$(max_count longform_views_rendered callout)"
figure="$(max_count longform_views_rendered figure)"
table_caption="$(max_count longform_views_rendered table_caption)"
heading_number="$(max_count longform_views_rendered heading_number)"
crossref="$(max_count longform_views_rendered crossref)"
footnote_marker="$(max_count longform_views_rendered footnote_marker)"
margin_note="$(max_count longform_views_rendered margin_note)"
table_widget="$(max_count longform_views_rendered table_widget)"
table_broken="$(max_count longform_views_rendered table_broken)"
math_inline="$(max_count longform_rendered math_inline)"
math_block="$(max_count longform_rendered math_block)"
mermaid_svg="$(max_count longform_rendered mermaid_svg)"
math_error="$(max_count longform_rendered math_error)"
mermaid_error="$(max_count longform_rendered mermaid_error)"
echo "渲染计数：callout=$callout figure=$figure table_caption=$table_caption heading_number=$heading_number crossref=$crossref footnote_marker=$footnote_marker margin_note=$margin_note table_widget=$table_widget table_broken=$table_broken math_inline=$math_inline math_block=$math_block mermaid_svg=$mermaid_svg math_error=$math_error mermaid_error=$mermaid_error"
[ "$callout" -ge 1 ] || die "callout 未渲染"
[ "$figure" -ge 1 ] || die "图题注未渲染"
[ "$table_caption" -ge 1 ] || die "表题注未渲染"
if [ "$(numbering_on)" = "on" ]; then
  [ "$heading_number" -ge 1 ] || die "章节编号偏好开启但未渲染"
else
  [ "$heading_number" -eq 0 ] || die "章节编号偏好关闭但仍渲染了 $heading_number 个编号"
fi
[ "$crossref" -ge 1 ] || die "交叉引用未渲染"
[ "$footnote_marker" -ge 1 ] || die "脚注标记未渲染"
[ "$mermaid_svg" -ge 1 ] || die "mermaid 未渲染（导出会显式失败，真实应用应能渲染）"
[ "$math_error" -eq 0 ] || die "公式渲染错误 $math_error 处"
[ "$mermaid_error" -eq 0 ] || die "mermaid 渲染错误 $mermaid_error 处"
kill -9 "$PID" 2>/dev/null || true
trap - EXIT
finish_segment

echo "== 段 A：docx 导出（真实报告定稿）"
launch_app "$DOC" "docx:$WORK/out/report-final.docx" a
sleep 0.3
press_export
wait_marker "export_ui_done" 900 || die "export_ui_done 超时（docx）"
kill -9 "$PID" 2>/dev/null || true
trap - EXIT
[ -s "$WORK/out/report-final.docx" ] || die "docx 产物缺失"
"$PY" - "$WORK/out/report-final.docx" <<'PY' || die "docx 文本层/结构对账未通过"
import sys, zipfile, re
with zipfile.ZipFile(sys.argv[1]) as z:
    doc = z.read("word/document.xml").decode("utf-8")
    foot = z.read("word/footnotes.xml").decode("utf-8")
text = re.sub(r"<[^>]+>", "", doc + foot)
need = ["面向长文档理解的注意力机制", "摘要", "图 1", "表 1", "表 2", "表 3",
        "实验配置", "64k 档端到端延迟", "注意力权重由前馈网络", "1×A100 80G"]
missing = [s for s in need if s not in text]
if missing:
    print("docx 缺关键内容：", missing, file=sys.stderr)
    raise SystemExit(1)
checks = {
    "gridSpan": "w:gridSpan" in doc,
    "vMerge": "w:vMerge" in doc,
    "footnote": "FootnoteReference" in doc,
    "ref_fields": doc.count("w:fldSimple") >= 5,
}
bad = [k for k, ok in checks.items() if not ok]
if bad:
    print("docx 结构断言失败：", bad, file=sys.stderr)
    raise SystemExit(1)
print("docx 文本层 + 结构对账通过：", "、".join(need))
PY
finish_segment

echo "== 段 B：PDF 导出（投稿版）"
launch_app "$DOC" "pdf:$WORK/out/report-final.pdf" b
sleep 0.3
press_export
wait_marker "export_ui_done" 900 || die "export_ui_done 超时（pdf）"
kill -9 "$PID" 2>/dev/null || true
trap - EXIT
[ -s "$WORK/out/report-final.pdf" ] || die "pdf 产物缺失"
PDF_TEXT="$(pdftotext "$WORK/out/report-final.pdf" - 2>/dev/null || true)"
[ -n "$PDF_TEXT" ] || die "pdftotext 抽取为空"
"$PY" - "$WORK/out/report-final.pdf" "$PDF_TEXT" <<'PY' || die "PDF 文本层对账未通过"
import sys, re
pdf, text = sys.argv[1], sys.argv[2]
flat = "".join(text.split())
need = ["图1", "表1", "表2", "表3", "实验配置", "64k档端到端延迟",
        "注意力权重由前馈网络", "分块与锚定", "导出与归档", "实验设置"]
missing = [s for s in need if s not in flat]
if missing:
    print("pdf 缺关键内容：", missing, file=sys.stderr)
    raise SystemExit(1)
for bad in ["Table:", "```mermaid", "{#"]:
    if bad in flat:
        print("pdf 残留源码标记：", bad, file=sys.stderr)
        raise SystemExit(1)
print(f"pdf 文本层对账通过：{len(flat)} chars（含题注/交叉引用/mermaid 标签/footnote）")
PY
PDF_PAGES="$(pdfinfo "$WORK/out/report-final.pdf" | sed -n 's/^Pages:[[:space:]]*//p')"
echo "PDF 页数：${PDF_PAGES:-unknown}"
finish_segment

echo "== 段 C：失败注入——目标只读（IO，须给可执行修复指引）"
launch_app "$DOC" "pdf:$WORK/ro/report-final.pdf" c
sleep 0.3
press_export
wait_marker "export_ui_failed" 300 || die "export_ui_failed 超时（只读目标）"
kill -9 "$PID" 2>/dev/null || true
trap - EXIT
[ ! -e "$WORK/ro/report-final.pdf" ] || die "只读目标不应产出 PDF"
"$PY" - "$EV/markers.jsonl" <<'PY' || die "失败态指引断言未通过（只读）"
import json, sys
for line in open(sys.argv[1], encoding="utf-8"):
    try:
        v = json.loads(line)
    except Exception:
        continue
    if v.get("step") == "export_ui_failed":
        data = v.get("data") or {}
        guide = data.get("guidance") or ""
        if data.get("title") != "无法写入目标" or "可写" not in guide:
            print("只读目标未映射到 IO 失败态：", data, file=sys.stderr)
            raise SystemExit(1)
        print("失败态指引：", data["title"], "→", guide[:80])
        break
else:
    raise SystemExit(1)
PY
finish_segment

echo "== 段 D：失败注入——mermaid 渲染失败（显式中断，不落空图）"
launch_app "broken-mmd.md" "pdf:$WORK/out/broken.pdf" d
sleep 0.3
press_export
wait_marker "export_ui_failed" 300 || die "export_ui_failed 超时（mermaid）"
kill -9 "$PID" 2>/dev/null || true
trap - EXIT
[ ! -e "$WORK/out/broken.pdf" ] || die "mermaid 失败不应产出 PDF"
grep -Fq "mermaid 渲染失败" "$EV/markers.jsonl" || die "mermaid 失败消息未上报"
finish_segment

echo "== 段 E：失败注入——Pandoc 缺失（EXPORT_DEPENDENCY + 可执行指引）"
launch_app "$DOC" "docx:$WORK/out/missing.docx" e "$WORK/no-such-pandoc"
sleep 0.3
press_export
wait_marker "export_ui_failed" 300 || die "export_ui_failed 超时（Pandoc 缺失）"
kill -9 "$PID" 2>/dev/null || true
trap - EXIT
[ ! -e "$WORK/out/missing.docx" ] || die "Pandoc 缺失不应产出 docx"
"$PY" - "$EV/markers.jsonl" <<'PY' || die "Pandoc 缺失指引断言未通过"
import json, sys
for line in open(sys.argv[1], encoding="utf-8"):
    try:
        v = json.loads(line)
    except Exception:
        continue
    if v.get("step") == "export_ui_failed":
        data = v.get("data") or {}
        guide = data.get("guidance") or ""
        if "Pandoc" not in guide or "fetch-export-deps.sh" not in guide:
            print("指引未包含 Pandoc 修复路径：", guide, file=sys.stderr)
            raise SystemExit(1)
        print("Pandoc 缺失指引：", data.get("title"), "→", guide[:100])
        break
else:
    raise SystemExit(1)
PY
finish_segment

echo "== 段 F：失败注入——Pandoc 版本不符（EXPORT_DEPENDENCY）"
launch_app "$DOC" "docx:$WORK/out/badver.docx" f "$WORK/fake-pandoc"
sleep 0.3
press_export
wait_marker "export_ui_failed" 300 || die "export_ui_failed 超时（Pandoc 版本）"
kill -9 "$PID" 2>/dev/null || true
trap - EXIT
[ ! -e "$WORK/out/badver.docx" ] || die "Pandoc 版本不符不应产出 docx"
grep -Fq "版本不符" "$EV/markers.jsonl" || die "Pandoc 版本不符消息未上报"
finish_segment

echo "== 段 G：黄金样例全量回归（accept-m3-export.sh）"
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

cp "$WORK/out/report-final.docx" "$EV/m3-s7-report-final.docx"
cp "$WORK/out/report-final.pdf" "$EV/m3-s7-report-final.pdf"
cp "$EV/golden-run.txt" "$EV/m3-s7-golden.txt"

echo "== 写入证据（${OUT}）"
mkdir -p "$OUT"
cp "$EV/markers-all.jsonl" "$OUT/m3-s7-markers.jsonl"
cp "$EV/vault-before.sha256" "$OUT/m3-s7-vault-before.sha256"
cp "$EV/vault-after.sha256" "$OUT/m3-s7-vault-after.sha256"
cp "$EV/m3-s7-rendered.png" "$OUT/m3-s7-rendered.png"
cp "$EV/m3-s7-report-final.docx" "$OUT/m3-s7-report-final.docx"
cp "$EV/m3-s7-report-final.pdf" "$OUT/m3-s7-report-final.pdf"
cp "$EV/m3-s7-golden.txt" "$OUT/m3-s7-golden.txt"
{
  echo "M3 S7 DoD 验收（v0.5.1）"
  echo "date=$(date -u +%Y-%m-%dT%H:%M:%SZ)"
  evidence_meta_lines
  echo "app=$APP"
  echo "doc=dogfood/m3/$DOC"
  # errors 此前是硬编码字面量 0；改为实测（变量已由下方断言算出）。
  # margin_note / table_broken / math_error / mermaid_error 此前算出但从未落 summary。
  echo "render=callout=$callout figure=$figure table_caption=$table_caption heading_number=$heading_number crossref=$crossref footnote_marker=$footnote_marker table_widget=$table_widget math_inline=$math_inline math_block=$math_block mermaid_svg=$mermaid_svg margin_note=$margin_note table_broken=$table_broken errors=$((math_error + mermaid_error))"
  echo "export_docx=report-final.docx ok（文本层含图 1/表 1/表 2/表 3；gridSpan/vMerge/脚注/REF 域）"
  echo "export_pdf=report-final.pdf ok（含题注/交叉引用/mermaid 中文标签；$PDF_PAGES 页）"
  echo "fail_io=readonly dest → export_ui_failed（可执行指引）"
  echo "fail_mermaid=broken-mmd.md → 显式中断，无产物"
  echo "fail_pandoc_missing=no-such-pandoc → EXPORT_DEPENDENCY（修复指引含 fetch-export-deps.sh）"
  echo "fail_pandoc_version=fake pandoc 9.99 → EXPORT_DEPENDENCY（版本不符）"
  echo "golden=accept-m3-export.sh PASS（见 m3-s7-golden.txt）"
  echo "vault_sha256_unchanged=true"
  echo "ok=E1"
} | tee "$OUT/m3-s7-summary.txt"

echo "PASS：S7 DoD 证据已写入 ${OUT}（人工抽检见 m3-s7-manual-check.md）"

#!/usr/bin/env bash
# M3 S4 长文组件验收（macOS，E1）：真实应用 + 窗口级截图 + 机器断言（宽屏 / 窄屏）。
#
# 覆盖（docs/m3/s4-longform-render.md 验收表）：
#   - callout 卡片（含未知类型退化标注）与标记显隐
#   - 图/表题注样式 + 自动编号（解析层计数）
#   - 交叉引用渲染与悬空标记
#   - 脚注：上标标记 + 右页边槽内容；≤880px 退化为文末脚注（窄屏段断言）
#
# marker 契约（前端侧，longformViews.ts）：
#   testMarker("longform_views_rendered", {
#     callout, callout_unknown, figure, table_caption, heading_number,
#     crossref, crossref_dangling, footnote_marker, margin_note, footnote_end
#   })
#   宽屏段：callout≥2 / callout_unknown≥1 / figure≥1 / table_caption≥1 /
#           heading_number≥1 / crossref≥5 / crossref_dangling≥1 /
#           footnote_marker≥3 / margin_note≥2 / footnote_end=0
#   窄屏段（窗口 800×560）：footnote_end≥1 / margin_note=0
#
# 证据三件套：m3-s4-markers.jsonl / m3-s4-summary.txt /
#            m3-s4-vault-{before,after}.sha256 + m3-s4-wide.png + m3-s4-narrow.png
# 前置：pnpm tauri build --debug --no-bundle；辅助功能权限；屏幕录制权限。
# 用法：bash scripts/accept-m3-s4.sh [--force] [--out <目录>] [--skip-build] [--help]
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
PY="${MIMO_PYTHON:-python3}"
APP="$ROOT/target/debug/iris-app"
WORK="$(mktemp -d)"
VAULT="$WORK/vault"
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
FORCE=0
SKIP_BUILD=0

usage() {
  cat <<'EOF'
用法：bash scripts/accept-m3-s4.sh [--force] [--out <目录>] [--skip-build] [--help]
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

# 证据输出守卫（维护规则 8）：--out 指向历史/已入库证据目录时拒绝
# 历史里程碑证据目录（docs/m1a|m1b|m2/evidence）不得覆盖（维护规则 8）；
# 当前里程碑目录只追加新证据，同名文件由下方 EVIDENCE_FILES 检查防覆盖。
# v0.5.3 自查 D5：改走 lib/evidence-out.sh 的守卫。原内联 case 只拒
# docs/(m1a|m1b|m2)/evidence，**不拒「目录内已有 git 已跟踪文件」**，且提示引导
# `--force` 覆盖历史证据——v0.5.2 的 S4 把 v0.5.1/gates.txt 入库后，写死 v0.5.1 的
# 缺省路径就成了「指向已入库历史证据」。
OUT="$(IRIS_EVIDENCE_FORCE="$FORCE" evidence_guard_dir "$OUT")" || {
  echo "  可执行做法：不指定 --out（写临时目录）/ --out <新目录> / 确需覆盖时追加 --force" >&2
  exit 2
}

EVIDENCE_FILES=(
  m3-s4-wide.png
  m3-s4-narrow.png
  m3-s4-markers.jsonl
  m3-s4-summary.txt
  m3-s4-vault-before.sha256
  m3-s4-vault-after.sha256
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
mkdir -p "$VAULT" "$EV"

printf 'dialect: 1\nplugins:\n  enabled: []\n' >"$VAULT/iris.yaml"
mkdir -p "$VAULT/assets"
cp "$ROOT/tests/golden/m3-export/assets/fig-attention-flow.png" "$VAULT/assets/fig-attention-flow.png"
cat >"$VAULT/render.md" <<'MD'
---
type: report
title: S4 长文组件
---

# 第一章 {#sec:one}

## 未编号摘要 {-#sec:abs}

> [!note] 提示标题
> note 卡片正文。

> [!warning] 显存
> 警告正文：如 [@fig:flow] 所示。

> [!weird] 未知类型
> 未知类型退化为引用块并标注。

![流程示意](assets/fig-attention-flow.png){#fig:flow}

图引用 [@fig:flow]、表引用 [@tbl:cmp]、节引用 [@sec:one] 与未编号 [@sec:abs]、悬空 [@fig:gone]。

Table: 参数量对比 {#tbl:cmp}

| 模型 | 参数量 |
|---|---|
| A | 7B |

正文脚注[^a]与重复[^a]、[^b]。

[^a]: 甲——第一条脚注。
[^b]: 乙——第二条脚注。
MD

hash_vault() {
  find "$VAULT" -type f \( -name '*.md' -o -name 'iris.yaml' -o -name '*.png' \) -print0 |
    sort -z | xargs -0 shasum -a 256
}

wait_marker() { # 固定串，重试次数（0.1s）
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

wait_marker_count() { # 固定串，出现次数，重试次数
  local pattern=$1 want=$2 tries=${3:-100}
  local i=0
  while [ "$i" -lt "$tries" ]; do
    if [ -f "$EV/markers.jsonl" ]; then
      local n
      n="$(grep -Fc "$pattern" "$EV/markers.jsonl" || true)"
      [ "${n:-0}" -ge "$want" ] && return 0
    fi
    sleep 0.1
    i=$((i + 1))
  done
  return 1
}

die() {
  echo "失败：$1" >&2
  [ -f "$EV/markers.jsonl" ] && tail -20 "$EV/markers.jsonl" >&2
  exit 1
}

latest_counts() { # 取最后一条 longform_views_rendered 的计数
  "$PY" - "$EV/markers.jsonl" <<'PY'
import json, sys

need = [
    "callout", "callout_unknown", "figure", "figure_error", "table_caption",
    "heading_number", "crossref", "crossref_dangling", "footnote_marker",
    "margin_note", "footnote_end",
]
best = {k: 0 for k in need}
found = False
for line in open(sys.argv[1], encoding="utf-8"):
    try:
        v = json.loads(line)
    except Exception:
        continue
    if v.get("step") != "longform_views_rendered":
        continue
    found = True
    data = v.get("data") or {}
    for k in need:
        try:
            best[k] = int(data.get(k, 0))
        except (TypeError, ValueError):
            pass
print(json.dumps({"found": found, **best}, ensure_ascii=False))
PY
}

assert_counts() { # json, 期望（k=v 空格分隔）
  local json="$1" expect="$2"
  "$PY" - "$json" "$expect" <<'PY'
import json, sys

c = json.loads(sys.argv[1])
problems = []
if not c.get("found"):
    problems.append("未找到 longform_views_rendered marker")
for item in sys.argv[2].split():
    if ">=" in item:
        k, v = item.split(">=", 1)
        want = int(v)
        got = int(c.get(k, 0))
        if got < want:
            problems.append(f"{k} 计数 {got}（应 ≥{want}）")
    else:
        k, v = item.split("=", 1)
        want = int(v)
        got = int(c.get(k, 0))
        if got != want:
            problems.append(f"{k} 计数 {got}（应 = {want}）")
if problems:
    for p in problems:
        print("断言失败：" + p, file=sys.stderr)
    raise SystemExit(1)
print("断言通过：counts=" + json.dumps(c, ensure_ascii=False))
PY
}

wait_counts() { # 期望表达式 超时秒 → stdout 为最终计数 json；失败返回 1
  # 图注 pending→rendered 会补报第二条 marker，不能只读 wait_marker 后的那一次；
  # 轮询到计数达标（或超时）再断言，去掉对 sleep 时序的依赖
  local expect="$1" timeout="${2:-30}"
  local deadline=$(( $(date +%s) + timeout ))
  local json=""
  while :; do
    json="$(latest_counts)"
    if assert_counts "$json" "$expect" >/dev/null 2>&1; then
      echo "$json"
      return 0
    fi
    [ "$(date +%s)" -lt "$deadline" ] || break
    sleep 0.5
  done
  echo "$json"
  echo "轮询 ${timeout}s 计数仍未达标" >&2
  assert_counts "$json" "$expect" >&2 || true
  return 1
}

shot_window() { # 输出文件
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
  local winid=""
  if command -v swiftc >/dev/null 2>&1 && swiftc -O -o "$WORK/winid" "$winid_src" >"$WORK/swiftc.log" 2>&1; then
    winid="$("$WORK/winid" 2>/dev/null | head -1 || true)"
  fi
  if [ -n "$winid" ] && [ "$winid" != "0" ]; then
    screencapture -x -l "$winid" "$shot" || die "窗口级截图失败（window id=${winid}）"
    echo "截图方式：screencapture -l ${winid}（CGWindowID）"
  else
    local bounds x y w h
    bounds="$(osascript -e 'tell application "System Events" to tell process "iris-app" to get {position, size} of window 1' 2>/dev/null || true)"
    [ -n "$bounds" ] || die "取不到窗口 bounds（辅助功能权限？）"
    x="$(printf '%s' "$bounds" | awk -F', *' '{print $1}')"
    y="$(printf '%s' "$bounds" | awk -F', *' '{print $2}')"
    w="$(printf '%s' "$bounds" | awk -F', *' '{print $3}')"
    h="$(printf '%s' "$bounds" | awk -F', *' '{print $4}')"
    [ -n "$x" ] && [ -n "$y" ] && [ -n "$w" ] && [ -n "$h" ] || die "窗口 bounds 解析失败：${bounds}"
    screencapture -x -R"${x},${y},${w},${h}" "$shot" || die "按窗口 bounds 截图失败"
    echo "截图方式：screencapture -R ${x},${y},${w},${h}（窗口实际 bounds）"
  fi
  [ -s "$shot" ] || die "截图为空"
  local gz
  gz="$(gzip -c "$shot" | wc -c | tr -d ' ')"
  [ "${gz:-0}" -gt 12000 ] || die "截图疑似被屏幕录制权限拦截（gzip=${gz}）"
  SHOT_GZ="$gz"
  SHOT_DIMS="$(sips -g pixelWidth -g pixelHeight "$shot" 2>/dev/null | awk '/pixelWidth/ {w=$2} /pixelHeight/ {h=$2} END {print w "x" h}' || true)"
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

echo "启动真实应用…"
IRIS_TEST_HOOK=1 IRIS_TEST_VAULT="$VAULT" IRIS_TEST_DOC="render.md" \
  IRIS_TEST_SCROLL_TO='[data-longform="fn-marker"]' \
  IRIS_EVIDENCE_DIR="$EV" IRIS_AUDIT_DIR="$WORK/audit" \
  "$APP" >"$WORK/render.log" 2>&1 &
PID=$!
trap 'kill -9 "$PID" 2>/dev/null || true' EXIT

wait_marker "editor_ready" 150 || die "editor_ready 超时"

if ! osascript -e 'tell application "System Events" to tell process "iris-app" to set frontmost to true' \
  2>"$WORK/frontmost.err"; then
  cat "$WORK/frontmost.err" >&2
  die "无法把 iris-app 置前（辅助功能权限？）"
fi

echo "== 宽屏段：等待 longform_views_rendered"
wait_marker "longform_views_rendered" 200 || die "未收到 longform_views_rendered marker（截图字节数不能替代 DOM 断言）"
# figure_error=0 是「插图真的加载了」的机器断言：FigureWidget 把 load / error /
# 无 url 三条路径以及「load 但 naturalWidth=0」都置 error，只有真正解码出尺寸才置
# rendered。此前三条路径都标 rendered，figure>=1 对「〔插图不可用〕」恒真——
# asset 协议未启用导致的插图全链路故障因此在 S4/S5/S6 三步验收全绿的情况下存活到
# S7 才被人工看图发现（ADR-0022 背景节自述）。
#
# 已知缺口：宽屏截图滚到 fn-marker，插图在视口上方、不入画，人工复核仍看不到图。
# 断言已覆盖加载结果，截图覆盖留待 E1 实跑时补一段插图区截图（滚动副作用需实测）。
# 图题注图片异步加载：等落位再截图（否则滚动/截图时机影响版面）
sleep 2
NUM_SPEC=$([ "$(numbering_on)" = "on" ] && echo ">=1" || echo "=0")
WIDE="$(wait_counts \
  "callout>=2 callout_unknown>=1 figure>=1 figure_error=0 table_caption>=1 heading_number${NUM_SPEC} crossref>=5 crossref_dangling>=1 footnote_marker>=3 margin_note>=2 footnote_end=0" \
  30)" || die "宽屏段 marker 断言未通过（章节编号偏好=$(numbering_on)）"
echo "wide_counts=${WIDE}"

echo "== 宽屏截图"
SHOT_WIDE="$EV/m3-s4-wide.png"
shot_window "$SHOT_WIDE"
WIDE_GZ="$SHOT_GZ"
WIDE_DIMS="$SHOT_DIMS"

echo "== 窄屏段：窗口缩到 800×560（≤880px 退化为文末脚注）"
if ! osascript -e 'tell application "System Events" to tell process "iris-app" to set size of window 1 to {800, 560}' \
  2>"$WORK/resize.err"; then
  cat "$WORK/resize.err" >&2
  die "无法调整窗口尺寸（辅助功能权限？）"
fi
sleep 0.5
wait_marker_count "longform_views_rendered" 2 300 || die "窄屏段未收到新的 longform_views_rendered（模式切换后计数未刷新？）"
NARROW="$(wait_counts "figure_error=0 footnote_end>=1 margin_note=0" 30)" || die "窄屏段 marker 断言未通过"
echo "narrow_counts=${NARROW}"

echo "== 窄屏截图"
SHOT_NARROW="$EV/m3-s4-narrow.png"
shot_window "$SHOT_NARROW"
NARROW_GZ="$SHOT_GZ"
NARROW_DIMS="$SHOT_DIMS"

HASH_AFTER="$(hash_vault)"
echo "$HASH_AFTER" >"$EV/vault-after.sha256"
[ "$HASH_BEFORE" = "$HASH_AFTER" ] || die "渲染验收改动了 vault 文件"

kill -9 "$PID" 2>/dev/null || true
trap - EXIT

echo "== 写入证据（${OUT}）"
mkdir -p "$OUT"
cp "$EV/markers.jsonl" "$OUT/m3-s4-markers.jsonl"
cp "$EV/vault-before.sha256" "$OUT/m3-s4-vault-before.sha256"
cp "$EV/vault-after.sha256" "$OUT/m3-s4-vault-after.sha256"
cp "$SHOT_WIDE" "$OUT/m3-s4-wide.png"
cp "$SHOT_NARROW" "$OUT/m3-s4-narrow.png"
{
  echo "M3 S4 长文组件渲染验收（v0.5.1）"
  echo "date=$(date -u +%Y-%m-%dT%H:%M:%SZ)"
  evidence_meta_lines
  echo "app=$APP"
  echo "wide_counts=${WIDE}"
  echo "wide_screenshot_dims=${WIDE_DIMS}"
  echo "wide_screenshot_gzip_bytes=${WIDE_GZ}"
  echo "narrow_counts=${NARROW}"
  echo "narrow_screenshot_dims=${NARROW_DIMS}"
  echo "narrow_screenshot_gzip_bytes=${NARROW_GZ}"
  echo "vault_sha256_unchanged=true"
  echo "ok=E1"
} | tee "$OUT/m3-s4-summary.txt"

echo "PASS：S4 渲染证据已写入 ${OUT}（人工核对：callout 卡片、题注编号、交叉引用、页边脚注与窄屏文末列表）"

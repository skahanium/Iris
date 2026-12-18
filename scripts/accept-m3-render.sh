#!/usr/bin/env bash
# M3 S3 长文组件渲染验收（macOS，E1）：真实应用 + 窗口级截图 + 机器断言。
#
# v0.5.0 自检修的三处：
#   - 唯一机器断言是「截图 gzip > 12000 字节」，截的是屏幕固定区域
#     （screencapture -R100,80,1200,800），窗口挪动/被遮挡即失真；
#   - `set frontmost` 失败被 `|| true` 吞掉（截到别的窗口也照样 PASS）；
#   - 每次运行无条件 cp 覆盖已入库证据（docs/README 维护规则 8）。
#
# 现在的口径：
#   - 窗口级截图：Swift 读 CGWindowList 取 iris-app 的 CGWindowID，screencapture -l <id>；
#     取不到时退化为「按窗口实际 bounds 截区域」（仍不是写死屏幕坐标），并在摘要里记录方法；
#   - 机器断言走 marker：前端渲染稳定后需发一条 `longform_rendered`（数据见下），
#     脚本断言 行内公式 / 块级公式 / mermaid SVG / 公式失败态 / mermaid 失败态 五项都 ≥1；
#     缺 marker 即失败（不拿截图字节数冒充 DOM 断言）；
#   - 沿用 M2 三件套：*-markers.jsonl + *-summary.txt + vault-{before,after}.sha256；
#   - 默认拒绝覆盖已有证据，--force 才覆盖。
#
# marker 契约（前端侧，需 src/ 配合）：
#   testMarker("longform_rendered", {
#     math_inline: n,   // 行内公式 widget（渲染成功）
#     math_block: n,    // 块级公式 widget（渲染成功）
#     mermaid_svg: n,   // mermaid 渲染成 SVG 的 widget
#     math_error: n,    // 公式解析失败（显示原文 + 提示）的 widget
#     mermaid_error: n, // mermaid 渲染失败（显式报错）的 widget
#   })
#
# 前置：pnpm tauri build --debug --no-bundle；辅助功能权限；屏幕录制权限。
# 用法：bash scripts/accept-m3-render.sh [--force] [--out <目录>] [--skip-build] [--help]
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
PY="${MIMO_PYTHON:-python3}"
APP="$ROOT/target/debug/iris-app"
WORK="$(mktemp -d)"
VAULT="$WORK/vault"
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
FORCE=0
SKIP_BUILD=0

usage() {
  cat <<'EOF'
用法：bash scripts/accept-m3-render.sh [--force] [--out <目录>] [--skip-build] [--help]
  --force       覆盖已存在的证据文件（缺省拒绝覆盖）
  --out <目录>  证据目录（缺省 docs/<当前里程碑>/evidence/v<版本>，evidence_version_dir 推导）
  --skip-build  跳过 pnpm tauri build（调试用；正式证据请勿加）
  --help        显示本帮助
证据三件套：m3-render-markers.jsonl / m3-render-summary.txt /
           m3-render-vault-{before,after}.sha256 + m3-render-window.png
机器断言：longform_rendered marker 的五项计数都 ≥1（缺 marker 即失败）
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

# v0.5.3 自查 D5：本脚本原先既无历史目录守卫、也没 mkdir OUT（写 $OUT/$f 会直接失败）。
# 改走 lib/evidence-out.sh 的守卫：拒历史里程碑目录 + 拒已有 git 跟踪文件的目录。
OUT="$(IRIS_EVIDENCE_FORCE="$FORCE" evidence_guard_dir "$OUT")" || {
  echo "  可执行做法：不指定 --out（写临时目录）/ --out <新目录> / 确需覆盖时追加 --force" >&2
  exit 2
}

EVIDENCE_FILES=(
  m3-render-window.png
  m3-render-markers.jsonl
  m3-render-summary.txt
  m3-render-vault-before.sha256
  m3-render-vault-after.sha256
)
if [ "$FORCE" -eq 0 ]; then
  existing=()
  for f in "${EVIDENCE_FILES[@]}"; do
    if [ -e "$OUT/$f" ]; then
      existing+=("$f")
    fi
  done
  if [ "${#existing[@]}" -gt 0 ]; then
    echo "已存在证据：${OUT}/{${existing[*]}}（docs/README 维护规则 8）" >&2
    echo "确认要覆盖请加 --force，或用 --out 写到别处" >&2
    exit 2
  fi
fi
mkdir -p "$VAULT" "$EV"

printf 'dialect: 1\nplugins:\n  enabled: []\n' >"$VAULT/iris.yaml"
cat >"$VAULT/render.md" <<'MD'
# 长文组件渲染验收

行内公式 $e=mc^2$ 与 $\sqrt{d_k}$ 正常渲染。

$$
\mathrm{Attention}(Q,K,V)=\mathrm{softmax}\left(\frac{QK^{T}}{\sqrt{d_k}}\right)V
$$

```mermaid
flowchart LR
  A[源码] --> B[SVG]
```

失败态：坏公式 $\frac($ 应显示原文；坏图如下。

```mermaid
flowchart LR
  this is -- not valid mermaid
```
MD

hash_vault() {
  find "$VAULT" -type f \( -name '*.md' -o -name 'iris.yaml' \) -print0 |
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

die() {
  echo "失败：$1" >&2
  [ -f "$EV/markers.jsonl" ] && tail -20 "$EV/markers.jsonl" >&2
  exit 1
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
  IRIS_EVIDENCE_DIR="$EV" IRIS_AUDIT_DIR="$WORK/audit" \
  "$APP" >"$WORK/render.log" 2>&1 &
PID=$!
trap 'kill -9 "$PID" 2>/dev/null || true' EXIT

wait_marker "editor_ready" 150 || die "editor_ready 超时"

# 前置到最前：失败必须致命（旧实现用 || true 吞掉，截到别的窗口也 PASS）。
if ! osascript -e 'tell application "System Events" to tell process "iris-app" to set frontmost to true' \
  2>"$WORK/frontmost.err"; then
  cat "$WORK/frontmost.err" >&2
  die "无法把 iris-app 置前（辅助功能权限？）"
fi

echo "等待长文组件渲染稳定（longform_rendered marker）…"
if ! wait_marker "longform_rendered" 200; then
  echo "未收到 longform_rendered marker：无法做 DOM 断言（截图字节数不能替代）。" >&2
  echo "需要的 marker 契约见本脚本头部：testMarker(\"longform_rendered\", {math_inline, math_block, mermaid_svg, math_error, mermaid_error})" >&2
  echo "原始 markers：$EV/markers.jsonl" >&2
  exit 1
fi
sleep 1

echo "== 机器断言（marker 计数）"
COUNTS="$("$PY" - "$EV/markers.jsonl" <<'PY'
import json, sys

need = ["math_inline", "math_block", "mermaid_svg", "math_error", "mermaid_error"]
best = {k: 0 for k in need}
found = False
for line in open(sys.argv[1], encoding="utf-8"):
    try:
        v = json.loads(line)
    except Exception:
        continue
    if v.get("step") != "longform_rendered":
        continue
    found = True
    data = v.get("data") or {}
    for k in need:
        try:
            best[k] = max(best[k], int(data.get(k, 0)))
        except (TypeError, ValueError):
            pass
print(json.dumps({"found": found, **best}, ensure_ascii=False))
PY
)" || die "解析 longform_rendered 失败"
echo "counts=${COUNTS}"
"$PY" - "$COUNTS" <<'PY' || die "longform_rendered 断言未通过"
import json, sys

c = json.loads(sys.argv[1])
problems = []
if not c.get("found"):
    problems.append("未找到 longform_rendered marker")
for k in ("math_inline", "math_block", "mermaid_svg", "math_error", "mermaid_error"):
    if int(c.get(k, 0)) < 1:
        problems.append(f"{k} 计数为 {c.get(k, 0)}（应 ≥1）")
if problems:
    for p in problems:
        print("断言失败：" + p, file=sys.stderr)
    raise SystemExit(1)
print("断言通过：行内公式 / 块级公式 / mermaid SVG / 公式失败态 / mermaid 失败态 均 ≥1")
PY

echo "== 窗口级截图"
WINID_SRC="$WORK/winid.swift"
cat >"$WINID_SRC" <<'SWIFT'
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
SHOT="$EV/m3-render-window.png"
CAPTURE_METHOD="window-id"
WINID=""
if command -v swiftc >/dev/null 2>&1 && swiftc -O -o "$WORK/winid" "$WINID_SRC" >"$WORK/swiftc.log" 2>&1; then
  WINID="$("$WORK/winid" 2>/dev/null | head -1 || true)"
fi
if [ -n "$WINID" ] && [ "$WINID" != "0" ]; then
  screencapture -x -l "$WINID" "$SHOT" || die "窗口级截图失败（window id=${WINID}）"
  echo "截图方式：screencapture -l ${WINID}（CGWindowID）"
else
  CAPTURE_METHOD="window-bounds"
  BOUNDS="$(osascript -e 'tell application "System Events" to tell process "iris-app" to get {position, size} of window 1' 2>/dev/null || true)"
  [ -n "$BOUNDS" ] || die "取不到窗口 bounds（辅助功能权限？）"
  # AppleScript 返回形如 "100, 80, 1200, 800"
  X="$(printf '%s' "$BOUNDS" | awk -F', *' '{print $1}')"
  Y="$(printf '%s' "$BOUNDS" | awk -F', *' '{print $2}')"
  W="$(printf '%s' "$BOUNDS" | awk -F', *' '{print $3}')"
  H="$(printf '%s' "$BOUNDS" | awk -F', *' '{print $4}')"
  [ -n "$X" ] && [ -n "$Y" ] && [ -n "$W" ] && [ -n "$H" ] || die "窗口 bounds 解析失败：${BOUNDS}"
  screencapture -x -R"${X},${Y},${W},${H}" "$SHOT" || die "按窗口 bounds 截图失败"
  echo "截图方式：screencapture -R ${X},${Y},${W},${H}（窗口实际 bounds）"
fi

[ -s "$SHOT" ] || die "截图为空"
GZ="$(gzip -c "$SHOT" | wc -c | tr -d ' ')"
[ "${GZ:-0}" -gt 12000 ] || die "渲染截图疑似被屏幕录制权限拦截（gzip=${GZ}）"
DIMS="$(sips -g pixelWidth -g pixelHeight "$SHOT" 2>/dev/null | awk '/pixelWidth/ {w=$2} /pixelHeight/ {h=$2} END {print w "x" h}' || true)"

HASH_AFTER="$(hash_vault)"
echo "$HASH_AFTER" >"$EV/vault-after.sha256"
[ "$HASH_BEFORE" = "$HASH_AFTER" ] || die "渲染验收改动了 vault 文件"

kill -9 "$PID" 2>/dev/null || true
trap - EXIT

echo "== 写入证据（${OUT}）"
mkdir -p "$OUT"
cp "$EV/markers.jsonl" "$OUT/m3-render-markers.jsonl"
cp "$EV/vault-before.sha256" "$OUT/m3-render-vault-before.sha256"
cp "$EV/vault-after.sha256" "$OUT/m3-render-vault-after.sha256"
cp "$SHOT" "$OUT/m3-render-window.png"
{
  echo "M3 S3 长文组件渲染验收（v0.5.1）"
  echo "date=$(date -u +%Y-%m-%dT%H:%M:%SZ)"
  evidence_meta_lines
  echo "app=$APP"
  echo "capture_method=${CAPTURE_METHOD}"
  echo "screenshot_dims=${DIMS}"
  echo "screenshot_gzip_bytes=${GZ}"
  echo "longform_counts=${COUNTS}"
  echo "vault_sha256_unchanged=true"
  echo "ok=E1"
} | tee "$OUT/m3-render-summary.txt"

echo "PASS：渲染证据已写入 ${OUT}（人工核对：行内/块级公式、mermaid SVG、两个失败态）"

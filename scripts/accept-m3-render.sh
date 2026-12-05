#!/usr/bin/env bash
# M3 S3 长文组件渲染验收（macOS，E1）：真实应用 + 真实窗口截图。
#
# 覆盖（屏 9 基线）：行内/块级公式渲染、mermaid 渲染、失败态（公式解析失败
# 显示原文 + 提示；mermaid 失败显式）。
# 前置：pnpm tauri build --debug --no-bundle；屏幕录制权限（screencapture）。
# 用法：bash scripts/accept-m3-render.sh
set -eu

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
APP="$ROOT/target/debug/iris-app"
WORK="$(mktemp -d)"
VAULT="$WORK/vault"
EV="$WORK/evidence"
OUT="$ROOT/docs/m3/evidence/v0.5.0"
mkdir -p "$VAULT" "$EV" "$OUT"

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

wait_marker() { # fixed string, tries(0.1s)
  local pattern=$1 tries=${2:-100}
  for _ in $(seq 1 "$tries"); do
    if [ -f "$EV/markers.jsonl" ] && grep -Fq "$pattern" "$EV/markers.jsonl"; then
      return 0
    fi
    sleep 0.1
  done
  return 1
}

die() {
  echo "失败：$1" >&2
  [ -f "$EV/markers.jsonl" ] && tail -20 "$EV/markers.jsonl" >&2
  exit 1
}

assert_screenshot() {
  local file=$1
  [ -s "$file" ] || return 1
  local gz
  gz="$(gzip -c "$file" | wc -c | tr -d ' ')"
  [ "${gz:-0}" -gt 12000 ]
}

echo "构建应用（debug）…"
(cd "$ROOT" && pnpm tauri build --debug --no-bundle >/dev/null)

echo "启动真实应用…"
IRIS_TEST_HOOK=1 IRIS_TEST_VAULT="$VAULT" IRIS_TEST_DOC="render.md" \
IRIS_EVIDENCE_DIR="$EV" IRIS_AUDIT_DIR="$WORK/audit" \
  "$APP" >"$WORK/render.log" 2>&1 &
PID=$!
trap 'kill -9 "$PID" 2>/dev/null || true' EXIT

wait_marker "editor_ready" 100 || die "editor_ready 超时"
sleep 2   # 等 KaTeX/mermaid 懒渲染完成

osascript <<'OSA' || true
tell application "System Events"
  tell process "iris-app" to set frontmost to true
end tell
OSA
sleep 0.5

screencapture -x -R100,80,1200,800 "$EV/m3-render-window.png"
assert_screenshot "$EV/m3-render-window.png" || die "渲染截图疑似被屏幕录制权限拦截"

kill -9 "$PID" 2>/dev/null || true
cp "$EV/m3-render-window.png" "$OUT/m3-render-window.png"
echo "PASS：渲染证据 $OUT/m3-render-window.png（人工核对：行内/块级公式、mermaid SVG、两个失败态）"

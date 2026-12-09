#!/usr/bin/env bash
# v0.9.0 系统 chrome 几何 E1（macOS）：真实应用 + 截图 + 像素测量。
#
# 覆盖：窗口顶栏高度与 macOS 红绿灯中心的对齐（判据 |灯中心 − 栏中心| ≤ 1 CSS px）。
#
# 为什么单独一个脚本：红绿灯由 AppKit 绘制、位置在**窗口创建时**由
# `tauri.conf.json` 的 `trafficLightPosition` 决定、运行时无 API 可改。headless 视觉
# 回归与 jsdom 都看不见它——v0.9.0 把顶栏从 38px 放宽到 44px 时 `y` 忘了跟，实测灯
# 偏上 3.50 CSS px，而门禁 28 步、60 张基线、658 个测试全部无感。
# 像素分析在 scripts/measure-chrome.mjs（本脚本只负责起应用、截图、跑断言）。
#
# 用法：bash scripts/accept-chrome-geometry.sh
set -eu

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
APP="$ROOT/target/debug/iris-app"
WORK="$(mktemp -d)"
. "$ROOT/scripts/lib/evidence-out.sh"
OUT="$(evidence_out accept-chrome-geometry)"
VAULT="$WORK/vault"
EV="$WORK/ev"
mkdir -p "$VAULT/docs" "$EV" "$OUT"
printf '# A\n\nA 正文。\n' >"$VAULT/docs/a.md"

[ -x "$APP" ] || { echo "未找到 ${APP}；先 pnpm tauri build --debug --no-bundle" >&2; exit 1; }

osa() { osascript "$@" >/dev/null 2>&1 || true; }
frontmost() {
  osa -e "tell application \"System Events\" to set frontmost of (first process whose unix id is ${APP_PID}) to true"
}
wait_marker() {
  local file=$1 pattern=$2 tries=${3:-150}
  for _ in $(seq 1 "$tries"); do
    [ -f "$file" ] && grep -Fq "$pattern" "$file" && return 0
    sleep 0.1
  done
  return 1
}
kill_app() {
  kill -9 "${APP_PID:-0}" 2>/dev/null || true
  wait "${APP_PID:-0}" 2>/dev/null || true
}
trap 'rc=$?; kill_app; if [ "$rc" = 0 ]; then rm -rf "$WORK"; else echo "保留现场：$WORK" >&2; fi' EXIT

# 固定窗口位置与尺寸：截图用屏幕区域 -R，必须与窗口几何完全一致
WIN_X=100
WIN_Y=80
WIN_W=1200
WIN_H=800

IRIS_TEST_HOOK=1 IRIS_TEST_VAULT="$VAULT" IRIS_TEST_DOC="docs/a.md" \
IRIS_EVIDENCE_DIR="$EV" IRIS_AUDIT_DIR="$WORK/audit" \
  "$APP" >"$WORK/app.log" 2>&1 &
APP_PID=$!
wait_marker "$EV/markers.jsonl" '"step":"editor_ready"' 200 || { echo "editor_ready 超时" >&2; exit 1; }
frontmost
for _ in $(seq 1 20); do
  osa -e "tell application \"System Events\" to tell (first process whose unix id is ${APP_PID}) to set position of window 1 to {${WIN_X}, ${WIN_Y}}"
  osa -e "tell application \"System Events\" to tell (first process whose unix id is ${APP_PID}) to set size of window 1 to {${WIN_W}, ${WIN_H}}"
  POS="$(osascript -e "tell application \"System Events\" to tell (first process whose unix id is ${APP_PID}) to get position of window 1" 2>/dev/null || true)"
  [ "$POS" = "${WIN_X}, ${WIN_Y}" ] && break
  sleep 0.1
done
[ "$POS" = "${WIN_X}, ${WIN_Y}" ] || { echo "窗口定位失败：$POS" >&2; exit 1; }
# 窗口失焦时 AppKit 会把红绿灯画成灰色（低饱和），像素分簇会失败——必须先置前再截
frontmost
sleep 0.6

SHOT="$EV/chrome.png"
screencapture -x -R"${WIN_X},${WIN_Y},${WIN_W},${WIN_H}" "$SHOT"
[ -s "$SHOT" ] || { echo "截图失败（Screen Recording 权限？）" >&2; exit 1; }

set +e
node "$ROOT/scripts/measure-chrome.mjs" "$SHOT" --assert
RC=$?
set -e

node "$ROOT/scripts/measure-chrome.mjs" "$SHOT" --json >"$OUT/chrome-geometry.json"
cp "$SHOT" "$OUT/chrome-geometry.png"
cp "$EV/markers.jsonl" "$OUT/chrome-geometry-markers.jsonl" 2>/dev/null || true

if [ "$RC" -ne 0 ]; then
  echo "红绿灯未与顶栏居中对齐（见上）。" >&2
  exit 1
fi

echo "系统 chrome 几何验收通过。"
echo "  $OUT/chrome-geometry.json"
echo "  $OUT/chrome-geometry.png"

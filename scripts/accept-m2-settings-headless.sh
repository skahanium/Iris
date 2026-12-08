#!/usr/bin/env bash
# M2 S1 设置验收（无窗口降级 E1）：真实应用进程 + 真实 WebView/localStorage。
#
# 背景：窗口级 E1（真实键鼠/截图）需要解锁的 Aqua 桌面；当前会话停在
# loginwindow 时 `iris-app` 拿不到 WindowServer 窗口。本脚本用同一应用、
# 同一 `updateAppearance` 写盘/即时生效路径，验证：
#   1. 改主题/字号/栏宽 → settings_changed + settings_effective；
#   2. 杀掉进程重启 → appearance_loaded 为上次取值（跨重启持久化）；
#   3. vault 的 md / iris.yaml sha256 前后一致（设置不写 vault）。
# 不模拟 DOM 点击；按钮/键盘/窄屏由组件+App 集成测试与窗口级脚本覆盖。
#
# 用法：bash scripts/accept-m2-settings-headless.sh
set -eu

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
APP="$ROOT/target/debug/iris-app"
WORK="$(mktemp -d)"
VAULT="$WORK/vault"
EV="$WORK/evidence"
. "$ROOT/scripts/lib/evidence-out.sh"
OUT="$(evidence_out accept-m2-settings-headless)"
mkdir -p "$VAULT" "$EV" "$OUT"

cat >"$VAULT/iris.yaml" <<'YAML'
dialect: 1
types:
  source:
    properties:
      title: { type: text, label: 标题 }
plugins:
  enabled: []
YAML
cat >"$VAULT/a.md" <<'MD'
---
type: source
title: 设置无窗口验收
---
正文。
MD
printf '纯正文。\n' >"$VAULT/b.md"

TARGET_THEME=dark
TARGET_FS=19
TARGET_W=70
# v0.8.0：章节编号开关——无窗口驱动把它打开，覆盖「开启」路径（默认关）。
TARGET_NUMBERING=true

wait_marker_new() { # step, previous count, tries
  local step=$1 before=$2 tries=${3:-120}
  for _ in $(seq 1 "$tries"); do
    if [ -f "$EV/markers.jsonl" ]; then
      local now
      now="$(grep -F "\"step\":\"$step\"" "$EV/markers.jsonl" 2>/dev/null | wc -l | tr -d ' ')"
      [ "${now:-0}" -gt "$before" ] && return 0
    fi
    sleep 0.1
  done
  return 1
}

wait_step_field() { # step, substring, tries
  local step=$1 needle=$2 tries=${3:-120}
  for _ in $(seq 1 "$tries"); do
    if [ -f "$EV/markers.jsonl" ] && \
      grep -F "\"step\":\"$step\"" "$EV/markers.jsonl" | grep -Fq "$needle"; then
      return 0
    fi
    sleep 0.1
  done
  return 1
}

assert_marker() { # step, theme, fontSize, contentWidth[, numbering]
  python3 - "$EV/markers.jsonl" "$1" "$2" "$3" "$4" "${5:-}" <<'PY'
import json, sys

rows = [json.loads(line) for line in open(sys.argv[1], encoding="utf-8") if line.strip()]
hits = [r for r in rows if r.get("step") == sys.argv[2]]
assert hits, f"没有 {sys.argv[2]}"
data = hits[-1]["data"]
assert data.get("theme") == sys.argv[3], data
assert data.get("fontSize") == int(sys.argv[4]), data
assert data.get("contentWidth") == int(sys.argv[5]), data
# v0.8.0：章节编号（可选第五参；给定时断言）
if len(sys.argv) > 6 and sys.argv[6]:
    assert data.get("headingNumbering", False) == (sys.argv[6] == "true"), data
print(f"{sys.argv[2]}_ok=true")
PY
}

hash_vault() {
  (cd "$VAULT" && shasum -a 256 iris.yaml ./*.md | LC_ALL=C sort)
}

kill_app() {
  kill -9 "${APP_PID:-0}" 2>/dev/null || true
  wait "${APP_PID:-0}" 2>/dev/null || true
}
trap 'kill_app; rm -rf "$WORK"' EXIT

if [ ! -x "$APP" ]; then
  echo "未找到 ${APP}；先运行 pnpm tauri build --debug --no-bundle" >&2
  exit 1
fi

launch() {
  IRIS_TEST_HOOK=1 IRIS_TEST_VAULT="$VAULT" IRIS_TEST_DOC="a.md" \
  IRIS_TEST_SETTINGS_DRIVE="$TARGET_THEME:$TARGET_FS:$TARGET_W:$TARGET_NUMBERING" \
  IRIS_EVIDENCE_DIR="$EV" IRIS_AUDIT_DIR="$WORK/audit" \
    "$APP" >"$WORK/app.log" 2>&1 &
  APP_PID=$!
}

HASH_BEFORE="$(hash_vault)"
echo "$HASH_BEFORE" >"$EV/vault-before.sha256"

echo "首次启动：驱动设置…"
launch
wait_marker_new app_started 0 120 || { echo "失败：app_started 超时" >&2; exit 1; }
wait_marker_new settings_driven 0 120 || { echo "失败：settings_driven 未输出" >&2; exit 1; }
wait_step_field settings_changed "\"theme\":\"$TARGET_THEME\"" 80 || { echo "失败：settings_changed 未到目标" >&2; exit 1; }
wait_step_field settings_changed "\"fontSize\":$TARGET_FS" 80 || { echo "失败：字号未写入" >&2; exit 1; }
wait_step_field settings_changed "\"contentWidth\":$TARGET_W" 80 || { echo "失败：栏宽未写入" >&2; exit 1; }
wait_step_field settings_effective "\"theme_attr\":\"$TARGET_THEME\"" 80 || { echo "失败：主题未即时生效" >&2; exit 1; }
wait_step_field settings_effective "\"fs_prose\":\"${TARGET_FS}px\"" 80 || { echo "失败：字号未即时生效" >&2; exit 1; }
wait_step_field settings_effective "\"content_width\":\"${TARGET_W}ch\"" 80 || { echo "失败：栏宽未即时生效" >&2; exit 1; }
# v0.8.0：章节编号开关（第四段 drive）
wait_step_field settings_changed "\"headingNumbering\":$TARGET_NUMBERING" 80 || { echo "失败：章节编号未写入" >&2; exit 1; }
wait_step_field settings_effective "\"heading_numbering\":$TARGET_NUMBERING" 80 || { echo "失败：章节编号未即时生效" >&2; exit 1; }
assert_marker settings_driven "$TARGET_THEME" "$TARGET_FS" "$TARGET_W" "$TARGET_NUMBERING"

HASH_AFTER="$(hash_vault)"
[ "$HASH_BEFORE" = "$HASH_AFTER" ] || { echo "失败：设置改动了 vault 文件" >&2; exit 1; }
echo "$HASH_AFTER" >"$EV/vault-after.sha256"

echo "重启：验证偏好保持…"
LOADED_BEFORE="$(grep -Fc '"step":"appearance_loaded"' "$EV/markers.jsonl" 2>/dev/null || true)"
kill_app
sleep 0.5
launch
wait_marker_new appearance_loaded "${LOADED_BEFORE:-0}" 120 || { echo "失败：重启后 appearance_loaded 超时" >&2; exit 1; }
assert_marker appearance_loaded "$TARGET_THEME" "$TARGET_FS" "$TARGET_W" "$TARGET_NUMBERING" ||
  { echo "失败：重启后偏好未保持" >&2; exit 1; }
wait_step_field appearance_effective "\"heading_numbering\":$TARGET_NUMBERING" 80 || { echo "失败：重启后章节编号未恢复" >&2; exit 1; }

echo "写入证据…"
cp "$EV/markers.jsonl" "$OUT/m2-settings-headless-markers.jsonl"
cp "$EV/vault-before.sha256" "$OUT/m2-settings-headless-vault-before.sha256"
cp "$EV/vault-after.sha256" "$OUT/m2-settings-headless-vault-after.sha256"
{
  echo "M2 S1 无窗口降级 E1（v0.4.0）"
  echo "date=$(date -u +%Y-%m-%dT%H:%M:%SZ)"
  echo "app=$APP"
  echo "windowed_e1=SKIP（当前会话无 WindowServer 窗口；键鼠/截图需解锁桌面）"
  echo "settings_drive=$TARGET_THEME/$TARGET_FS/$TARGET_W/$TARGET_NUMBERING"
  echo "restart_persisted=true"
  echo "vault_sha256_unchanged=true"
  echo "ok=E1-degraded"
} | tee "$OUT/m2-settings-headless-summary.txt"

echo "M2 S1 无窗口验收通过（窗口级 E1 仍需桌面复跑）。"

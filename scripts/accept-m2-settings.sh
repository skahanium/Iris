#!/usr/bin/env bash
# M2 S1 设置面板验收（macOS）：真实应用 + 真实键鼠 + 磁盘/审计。
#
# 覆盖：
#   1. 状态栏齿轮 → app.openSettings → 半透明遮罩设置浮层（屏 6）；
#   2. 四项：主题深浅/正文字号/正文栏宽/关于；改后 settings_changed +
#      settings_effective（root data-theme / --fs-prose / --content-width）；
#   3. Esc 关闭；重启后 prefs 保持（appearance_loaded / appearance_effective）；
#   4. 800×560 窄屏浮层不溢出（settings_geometry viewport/panel 断言）；
#   5. vault 零写入：md 与 iris.yaml 的 sha256 前后一致。
#
# 用法：bash scripts/accept-m2-settings.sh
# 前提：pnpm tauri build --debug --no-bundle；辅助功能权限（System Events）。
set -eu

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
APP="$ROOT/target/debug/iris-app"
WORK="$(mktemp -d)"
VAULT="$WORK/vault"
EV="$WORK/evidence"
. "$ROOT/scripts/lib/evidence-out.sh"
OUT="$(evidence_out accept-m2-settings)"
# v0.7.1 S21：补脏树守卫（同 accept-shell-tabs.sh）。
evidence_guard_clean_tree || exit 2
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
title: 设置验收
---
正文。
MD
printf '纯正文。\n' >"$VAULT/b.md"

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

wait_marker_new() { # step, previous count, tries
  local step=$1 before=$2 tries=${3:-100}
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

wait_step_field() { # step, fixed substring, tries
  local step=$1 needle=$2 tries=${3:-80}
  for _ in $(seq 1 "$tries"); do
    if [ -f "$EV/markers.jsonl" ] && \
      grep -F "\"step\":\"$step\"" "$EV/markers.jsonl" | grep -Fq "$needle"; then
      return 0
    fi
    sleep 0.1
  done
  return 1
}

wait_geometry_after() { # previous count, tries
  local before=$1 tries=${2:-80}
  for _ in $(seq 1 "$tries"); do
    if [ -f "$EV/markers.jsonl" ]; then
      local now
      now="$(grep -Fc '"step":"settings_geometry"' "$EV/markers.jsonl" 2>/dev/null || true)"
      [ "${now:-0}" -gt "$before" ] && return 0
    fi
    sleep 0.1
  done
  return 1
}

read_prefs() { # step
  python3 - "$EV/markers.jsonl" "$1" <<'PY'
import json, sys

rows = [json.loads(line) for line in open(sys.argv[1], encoding="utf-8") if line.strip()]
hits = [r for r in rows if r.get("step") == sys.argv[2]]
assert hits, f"没有 {sys.argv[2]}"
data = hits[-1]["data"]
assert data.get("theme") in ("light", "dark"), data
assert 15 <= data.get("fontSize", 0) <= 21, data
assert 48 <= data.get("contentWidth", 0) <= 96, data
# v0.8.0：第五项「章节编号」开关（布尔；旧 marker 缺字段时按默认 false）。
numbering = data.get("headingNumbering", False)
assert isinstance(numbering, bool), data
print(data["theme"], data["fontSize"], data["contentWidth"], "true" if numbering else "false")
PY
}

geometry_xy() { # step, key
  python3 - "$EV/markers.jsonl" "$1" "$2" "$OX" "$OY" <<'PY'
import json, sys

path, step, key, ox, oy = sys.argv[1], sys.argv[2], sys.argv[3], int(sys.argv[4]), int(sys.argv[5])
rows = [json.loads(line) for line in open(path, encoding="utf-8") if line.strip()]
for row in reversed(rows):
    if row.get("step") != step:
        continue
    data = row.get("data") or {}
    if step == "chrome_geometry":
        item = data.get(key)
    else:
        item = next((c for c in data.get("controls", []) if c.get("key") == key), None)
    if item:
        print(round(ox + item["x"] + item["w"] / 2), round(oy + item["y"] + item["h"] / 2))
        raise SystemExit(0)
raise SystemExit(f"没有 {step}/{key}")
PY
}

assert_prefs() { # step, theme, fontSize, contentWidth, numbering(true|false)
  python3 - "$EV/markers.jsonl" "$1" "$2" "$3" "$4" "$5" <<'PY'
import json, sys

path, step = sys.argv[1], sys.argv[2]
rows = [json.loads(line) for line in open(path, encoding="utf-8") if line.strip()]
hits = [r for r in rows if r.get("step") == step]
assert hits, f"没有 {step}"
data = hits[-1]["data"]
assert data.get("theme") == sys.argv[3], data
assert data.get("fontSize") == int(sys.argv[4]), data
assert data.get("contentWidth") == int(sys.argv[5]), data
# v0.8.0：章节编号开关
assert data.get("headingNumbering", False) == (sys.argv[6] == "true"), data
print(f"{step}_ok=true")
PY
}

assert_narrow_fits() {
  python3 - "$EV/markers.jsonl" <<'PY'
import json, sys

rows = [json.loads(line) for line in open(sys.argv[1], encoding="utf-8") if line.strip()]
geo = [r for r in rows if r.get("step") == "settings_geometry"]
assert geo, "没有 settings_geometry"
data = geo[-1]["data"]
w, h = data["viewport"]["w"], data["viewport"]["h"]
assert w <= 880, f"viewport 不是窄屏：{w}"
panel = data["panel"]
assert panel and panel["x"] >= -0.5 and panel["y"] >= -0.5, panel
assert panel["x"] + panel["w"] <= w + 0.5, (panel, w)
assert panel["y"] + panel["h"] <= h + 0.5, (panel, h)
for item in data["controls"]:
    assert item["x"] >= -0.5, item
    assert item["x"] + item["w"] <= w + 0.5, (item, w)
    assert item["y"] >= -0.5, item
    assert item["y"] + item["h"] <= h + 0.5, (item, h)
print(f"narrow_fits=true viewport={w}x{h} controls={len(data['controls'])}")
PY
}

hash_vault() {
  (cd "$VAULT" && shasum -a 256 iris.yaml ./*.md | LC_ALL=C sort)
}

osa() { osascript "$@" >/dev/null 2>&1 || true; }
key() { osa -e "tell application \"System Events\" to key code $1"; }
frontmost() {
  osa -e "tell application \"System Events\" to set frontmost of (first process whose unix id is ${APP_PID}) to true"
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

CLICK="$WORK/iclick"
cat >"$WORK/iclick.swift" <<'SWIFT'
import CoreGraphics
import Foundation
let args = CommandLine.arguments
guard args.count >= 3, let x = Double(args[1]), let y = Double(args[2]) else { exit(2) }
let p = CGPoint(x: x, y: y)
let src = CGEventSource(stateID: .hidSystemState)
CGEvent(mouseEventSource: src, mouseType: .mouseMoved, mouseCursorPosition: p, mouseButton: .left)?.post(tap: .cghidEventTap)
usleep(120_000)
CGEvent(mouseEventSource: src, mouseType: .leftMouseDown, mouseCursorPosition: p, mouseButton: .left)?.post(tap: .cghidEventTap)
usleep(90_000)
CGEvent(mouseEventSource: src, mouseType: .leftMouseUp, mouseCursorPosition: p, mouseButton: .left)?.post(tap: .cghidEventTap)
SWIFT
swiftc -O "$WORK/iclick.swift" -o "$CLICK" >/dev/null 2>&1 || {
  echo "无法编译鼠标点击辅助（需要 Xcode Command Line Tools）" >&2
  exit 1
}

# v0.9.0：滑杆必须**拖**而不是点。点落在拇指上（目标值与当前值只差 2 档时必然如此）
# 不会改变取值——mouseDown + mouseUp 在同一位置只是一次「按住再松开」。
# 这正是「− / + 按钮改成滑杆」后本脚本一直没跟上的一处：字号那项恰好目标在轨道
# 最右端（离拇指很远）所以侥幸通过，栏宽那项目标在中点附近、点到了拇指上，于是恒定失败。
DRAG="$WORK/idrag-slider"
cat >"$WORK/idrag-slider.swift" <<'SWIFT'
import CoreGraphics
import Foundation
let args = CommandLine.arguments
guard args.count >= 5,
      let x1 = Double(args[1]), let y1 = Double(args[2]),
      let x2 = Double(args[3]), let y2 = Double(args[4]) else { exit(2) }
let src = CGEventSource(stateID: .hidSystemState)
let a = CGPoint(x: x1, y: y1)
let b = CGPoint(x: x2, y: y2)
CGEvent(mouseEventSource: src, mouseType: .mouseMoved, mouseCursorPosition: a, mouseButton: .left)?.post(tap: .cghidEventTap)
usleep(120_000)
CGEvent(mouseEventSource: src, mouseType: .leftMouseDown, mouseCursorPosition: a, mouseButton: .left)?.post(tap: .cghidEventTap)
usleep(120_000)
for i in 1...12 {
  let t = Double(i) / 12
  let p = CGPoint(x: a.x + (b.x - a.x) * t, y: a.y + (b.y - a.y) * t)
  CGEvent(mouseEventSource: src, mouseType: .leftMouseDragged, mouseCursorPosition: p, mouseButton: .left)?.post(tap: .cghidEventTap)
  usleep(40_000)
}
CGEvent(mouseEventSource: src, mouseType: .leftMouseUp, mouseCursorPosition: b, mouseButton: .left)?.post(tap: .cghidEventTap)
SWIFT
swiftc -O "$WORK/idrag-slider.swift" -o "$DRAG" >/dev/null 2>&1 || {
  echo "无法编译滑杆拖拽辅助（需要 Xcode Command Line Tools）" >&2
  exit 1
}

# CGSSessionScreenIsLocked 是唯一可靠的锁屏判据；窗口数 0 在锁屏与
# 辅助功能缺失时都会出现，不能混为一谈。
SESSION_CHECK="$WORK/session-locked"
cat >"$WORK/session.swift" <<'SWIFT'
import CoreGraphics
import Foundation
let info = CGSessionCopyCurrentDictionary() as? [String: Any]
let locked = (info?["CGSSessionScreenIsLocked"] as? Int) ?? 0
exit(locked == 1 ? 0 : 1)
SWIFT
swiftc -O "$WORK/session.swift" -o "$SESSION_CHECK" >/dev/null 2>&1 || {
  echo "无法编译会话状态辅助（需要 Xcode Command Line Tools）" >&2
  exit 1
}
if "$SESSION_CHECK"; then
  echo "SKIP（环境）：macOS 屏幕已锁定（CGSSessionScreenIsLocked=1）。" >&2
  echo "解锁进入 Aqua 会话后复跑本脚本；键鼠/截图断言未执行，不冒充通过。" >&2
  exit 2
fi

assert_screenshot() { # file
  local file=$1
  [ -s "$file" ] || return 1
  local gz
  gz="$(gzip -c "$file" | wc -c | tr -d ' ')"
  [ "${gz:-0}" -gt 12000 ]
}

die() {
  echo "失败：$1" >&2
  [ -f "$EV/markers.jsonl" ] && tail -20 "$EV/markers.jsonl" >&2
  exit 1
}

launch() {
  IRIS_TEST_HOOK=1 IRIS_TEST_VAULT="$VAULT" IRIS_TEST_DOC="a.md" \
  IRIS_EVIDENCE_DIR="$EV" IRIS_AUDIT_DIR="$WORK/audit" \
    "$APP" >"$WORK/app.log" 2>&1 &
  APP_PID=$!
}

position_window() { # width, height
  for _ in $(seq 1 20); do
    osa -e "tell application \"System Events\" to tell (first process whose unix id is ${APP_PID}) to set position of window 1 to {100, 80}"
    osa -e "tell application \"System Events\" to tell (first process whose unix id is ${APP_PID}) to set size of window 1 to {$1, $2}"
    POS="$(osascript -e "tell application \"System Events\" to tell (first process whose unix id is ${APP_PID}) to get position of window 1" 2>/dev/null || true)"
    [ "$POS" = "100, 80" ] && break
    sleep 0.1
  done
  if [ -z "${POS:-}" ]; then
    # 已解锁却拿不到窗口：通常是终端/ZCode 未获辅助功能权限，
    # 或 WindowServer 会话不可用。不能冒充通过。
    die "iris-app 无 WindowServer 窗口（会话已解锁；检查辅助功能权限）"
  fi
  [ "$POS" = "100, 80" ] || die "窗口未能定位到 100,80（实际 ${POS}）"
  OX=100
  OY=80
}

HASH_BEFORE="$(hash_vault)"
echo "$HASH_BEFORE" >"$EV/vault-before.sha256"

echo "启动应用…"
launch
wait_marker '"step":"editor_ready"' 200 || die "editor_ready 超时"
frontmost
position_window 1200 800
sleep 0.3
wait_marker '"settings":{' 100 || die "chrome_geometry 未包含设置齿轮"

echo "点击齿轮打开设置…"
"$CLICK" $(geometry_xy chrome_geometry settings)
wait_marker '"step":"settings_opened"' 80 || die "app.openSettings 未打开设置浮层"
wait_marker '"step":"settings_geometry"' 80 || die "settings_geometry 未输出"
sleep 0.35  # 等 160ms 进入动画结束后的第二次几何测量
read -r INIT_THEME INIT_FS INIT_W INIT_NUMBERING <<<"$(read_prefs appearance_loaded)" ||
  die "初始偏好 marker 不可用"
echo "初始偏好：theme=$INIT_THEME fontSize=$INIT_FS contentWidth=$INIT_W numbering=$INIT_NUMBERING"

# 按当前值选择不会撞边界的改动（E1 在同一 WebView 数据目录重复跑也成立）。
if [ "$INIT_THEME" = "dark" ]; then
  TARGET_THEME=light
  THEME_CONTROL=theme-light
else
  TARGET_THEME=dark
  THEME_CONTROL=theme-dark
fi
# v0.9.0：字号与栏宽是滑杆（range input），不再是「− / +」按钮。
# 真实指针点击按目标值在轨道上的比例算 x——E1 要求真实点击，不能用脚本直接改 value。
FONT_CONTROL=font-size
WIDTH_CONTROL=content-width
if [ "$INIT_FS" -le 19 ]; then
  TARGET_FS=$((INIT_FS + 2))
else
  TARGET_FS=$((INIT_FS - 2))
fi
if [ "$INIT_W" -le 94 ]; then
  TARGET_W=$((INIT_W + 2))
else
  TARGET_W=$((INIT_W - 2))
fi

# v0.8.0：章节编号开关翻转（初始 true → 关，false → 开）
if [ "$INIT_NUMBERING" = "true" ]; then
  TARGET_NUMBERING=false
else
  TARGET_NUMBERING=true
fi
NUMBERING_CONTROL=heading-numbering

# 滑杆拖拽：起点 = 拇指当前位置，终点 = 目标值位置，y 取轨道中线。
# x = 轨道左端 + 轨道宽 × (值 − min) / (max − min)；拇指宽 16px，轨道两端各留半个拇指。
slider_xy() { # key, min, max, current, target —— 输出 "x1 y1 x2 y2"
  python3 - "$EV/markers.jsonl" "$1" "$2" "$3" "$4" "$5" "$OX" "$OY" <<'PYEOF'
import json, sys

path, key = sys.argv[1], sys.argv[2]
lo, hi = float(sys.argv[3]), float(sys.argv[4])
current, target = float(sys.argv[5]), float(sys.argv[6])
ox, oy = int(sys.argv[7]), int(sys.argv[8])
rows = [json.loads(line) for line in open(path, encoding="utf-8") if line.strip()]
for row in reversed(rows):
    if row.get("step") != "settings_geometry":
        continue
    item = next((c for c in (row.get("data") or {}).get("controls", []) if c.get("key") == key), None)
    if not item:
        continue
    pad = 8
    span = item["w"] - 2 * pad
    y = item["y"] + item["h"] / 2
    at = lambda v: int(round(item["x"] + pad + span * (v - lo) / (hi - lo) + ox))
    print(at(current), int(round(y + oy)), at(target), int(round(y + oy)))
    break
PYEOF
}

echo "改主题/字号/栏宽/章节编号 → $TARGET_THEME/$TARGET_FS/${TARGET_W}/numbering=${TARGET_NUMBERING}…"
"$CLICK" $(geometry_xy settings_geometry "$THEME_CONTROL")
wait_step_field settings_changed "\"theme\":\"$TARGET_THEME\"" 80 || die "主题未切换"
# shellcheck disable=SC2046
"$DRAG" $(slider_xy "$FONT_CONTROL" 15 21 "$INIT_FS" "$TARGET_FS")
wait_step_field settings_changed "\"fontSize\":$TARGET_FS" 80 || die "正文字号未到 $TARGET_FS"
# shellcheck disable=SC2046
"$DRAG" $(slider_xy "$WIDTH_CONTROL" 48 96 "$INIT_W" "$TARGET_W")
wait_step_field settings_changed "\"contentWidth\":$TARGET_W" 80 || die "正文栏宽未到 $TARGET_W"

"$CLICK" $(geometry_xy settings_geometry "$NUMBERING_CONTROL")
wait_step_field settings_changed "\"headingNumbering\":$TARGET_NUMBERING" 80 || die "章节编号未切到 $TARGET_NUMBERING"
echo "  ✓ 章节编号已切到 ${TARGET_NUMBERING}（settings_changed + settings_effective 均已断言）"
wait_step_field settings_effective "\"heading_numbering\":$TARGET_NUMBERING" 40 || die "章节编号未即时生效"
wait_step_field settings_effective "\"theme_attr\":\"$TARGET_THEME\"" 40 || die "主题未即时生效"
wait_step_field settings_effective "\"fs_prose\":\"${TARGET_FS}px\"" 40 || die "字号未即时生效"
wait_step_field settings_effective "\"content_width\":\"${TARGET_W}ch\"" 40 || die "栏宽未即时生效"
screencapture -x -R100,80,1200,800 "$EV/settings-window.png"
assert_screenshot "$EV/settings-window.png" || die "设置截图疑似被屏幕录制权限拦截"

echo "Esc 关闭浮层…"
key 53
wait_marker '"step":"settings_closed"' 40 || die "Esc 未关闭设置浮层"
sleep 1  # 给 WebView localStorage 落盘留时间，再杀进程验证重启持久化

HASH_AFTER="$(hash_vault)"
[ "$HASH_BEFORE" = "$HASH_AFTER" ] || die "设置改动了 vault 文件"
echo "$HASH_AFTER" >"$EV/vault-after.sha256"

echo "重启验证持久化…"
READY_BEFORE="$(grep -Fc '"step":"editor_ready"' "$EV/markers.jsonl" 2>/dev/null || true)"
kill_app
sleep 0.5
launch
wait_marker_new editor_ready "${READY_BEFORE:-0}" 200 || die "重启后 editor_ready 超时"
assert_prefs appearance_loaded "$TARGET_THEME" "$TARGET_FS" "$TARGET_W" "$TARGET_NUMBERING" || die "重启后偏好未保持"
wait_step_field appearance_effective "\"heading_numbering\":$TARGET_NUMBERING" 40 || die "重启后章节编号未恢复"
wait_step_field appearance_effective "\"theme_attr\":\"$TARGET_THEME\"" 40 || die "重启后主题未恢复"
wait_step_field appearance_effective "\"fs_prose\":\"${TARGET_FS}px\"" 40 || die "重启后字号未恢复"
wait_step_field appearance_effective "\"content_width\":\"${TARGET_W}ch\"" 40 || die "重启后栏宽未恢复"

echo "800×560 窄屏…"
CHROME_BEFORE="$(grep -Fc '"step":"chrome_geometry"' "$EV/markers.jsonl" 2>/dev/null || true)"
position_window 800 560
wait_marker_new chrome_geometry "${CHROME_BEFORE:-0}" 80 || die "窄屏 chrome_geometry 未刷新"
GEO_BEFORE="$(grep -Fc '"step":"settings_geometry"' "$EV/markers.jsonl" 2>/dev/null || true)"
OPENED_BEFORE="$(grep -Fc '"step":"settings_opened"' "$EV/markers.jsonl" 2>/dev/null || true)"
CLOSED_BEFORE="$(grep -Fc '"step":"settings_closed"' "$EV/markers.jsonl" 2>/dev/null || true)"
"$CLICK" $(geometry_xy chrome_geometry settings)
wait_marker_new settings_opened "${OPENED_BEFORE:-0}" 80 || die "窄屏未打开设置"
wait_geometry_after "${GEO_BEFORE:-0}" 80 || die "窄屏 settings_geometry 未刷新"
sleep 0.35  # 取动画结束后的几何
assert_narrow_fits || die "窄屏浮层溢出"
screencapture -x -R100,80,800,560 "$EV/settings-narrow.png"
assert_screenshot "$EV/settings-narrow.png" || die "窄屏截图疑似被屏幕录制权限拦截"
key 53
wait_marker_new settings_closed "${CLOSED_BEFORE:-0}" 40 || die "窄屏 Esc 未关闭"

echo "写入证据…"
cp "$EV/markers.jsonl" "$OUT/m2-settings-markers.jsonl"
cp "$EV/vault-before.sha256" "$OUT/m2-settings-vault-before.sha256"
cp "$EV/vault-after.sha256" "$OUT/m2-settings-vault-after.sha256"
cp "$EV/settings-window.png" "$OUT/m2-settings-window.png"
cp "$EV/settings-narrow.png" "$OUT/m2-settings-narrow.png"
{
  echo "M2 S1 设置面板验收（v0.4.0）"
  echo "date=$(date -u +%Y-%m-%dT%H:%M:%SZ)"
  echo "app=$APP"
  echo "prefs_after_restart=$TARGET_THEME/$TARGET_FS/$TARGET_W"
  echo "heading_numbering_after_restart=$TARGET_NUMBERING"
  echo "vault_sha256_unchanged=true"
  echo "narrow_800x560_fits=true"
  echo "ok=E1"
} | tee "$OUT/m2-settings-summary.txt"
# v0.7.1 S21：证据绑定元信息（head / branch / tree / dirty）。
{
  echo "---"
  evidence_meta_lines
} >>"$OUT/m2-settings-summary.txt"

# 复位：无窗口驱动回到运行前偏好，避免验收把用户外观留在测试值。
# 证据已复制，复位失败不影响 E1 结论。
kill_app
RESTORE_EV="$WORK/restore-ev"
mkdir -p "$RESTORE_EV"
IRIS_TEST_HOOK=1 IRIS_TEST_VAULT="$VAULT" IRIS_TEST_DOC="a.md" \
IRIS_TEST_SETTINGS_DRIVE="$INIT_THEME:$INIT_FS:$INIT_W:$INIT_NUMBERING" \
IRIS_EVIDENCE_DIR="$RESTORE_EV" IRIS_AUDIT_DIR="$WORK/audit" \
  "$APP" >"$WORK/restore.log" 2>&1 &
APP_PID=$!
RESET_OK=false
for _ in $(seq 1 100); do
  if [ -f "$RESTORE_EV/markers.jsonl" ] && \
    grep -Fq '"step":"settings_driven"' "$RESTORE_EV/markers.jsonl"; then
    RESET_OK=true
    break
  fi
  sleep 0.1
done
sleep 1
kill_app

# v0.8.1：复位结果必须留痕——此前这里「轮询不到就静默跳过」，v0.8.0 的 drive 格式不匹配
# 正是这样让复位无声失效（脚本仍打印「已复位」）。现在写进 summary 并在失败时告警。
{
  echo "reset_ok=${RESET_OK}"
  echo "reset_target=${INIT_THEME}/${INIT_FS}/${INIT_W}/numbering=${INIT_NUMBERING}"
} >>"$OUT/m2-settings-summary.txt"
if [ "$RESET_OK" != true ]; then
  echo "警告：复位未生效（settings_driven 未输出）——偏好可能停在测试值" >&2
fi

echo "M2 S1 设置验收通过（偏好复位 ${RESET_OK}：${INIT_THEME}/${INIT_FS}/${INIT_W}/numbering=${INIT_NUMBERING}）。"

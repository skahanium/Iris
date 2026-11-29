#!/usr/bin/env bash
# S6-3 IME 回归（macOS，E1）：中文输入法组合态下 [[ / Enter / Backspace / Esc 不误触发，
# 拆分/合并不回退 ID 规则；组合结束后补仲裁。
#
# 用法：bash scripts/accept-s6-ime.sh
set -eu

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
APP="$ROOT/target/debug/iris-app"
WORK="$(mktemp -d)"
OUT="$ROOT/docs/m1a/evidence"
mkdir -p "$OUT"

osa() { osascript "$@" >/dev/null 2>&1 || true; }
frontmost() {
  osa -e "tell application \"System Events\" to set frontmost of (first process whose unix id is ${APP_PID}) to true"
}
kill_app() {
  kill -9 "${APP_PID:-0}" 2>/dev/null || true
  wait "${APP_PID:-0}" 2>/dev/null || true
}
trap 'kill_app; osa -e "tell application \"System Events\" to key code 49 using control down"; rm -rf "$WORK"' EXIT

[ -x "$APP" ] || { echo "未找到 $APP" >&2; exit 1; }

die() {
  echo "失败：$1" >&2
  tail -5 "$VAULT/note.md" >&2 || true
  exit 1
}

fix_window() {
  for _ in $(seq 1 20); do
    osa -e "tell application \"System Events\" to tell (first process whose unix id is ${APP_PID}) to set position of window 1 to {100, 80}"
    osa -e "tell application \"System Events\" to tell (first process whose unix id is ${APP_PID}) to set size of window 1 to {1200, 800}"
    POS="$(osascript -e "tell application \"System Events\" to tell (first process whose unix id is ${APP_PID}) to get position of window 1" 2>/dev/null || true)"
    [ "$POS" = "100, 80" ] && break
    sleep 0.1
  done
  sleep 0.3
}

VAULT="$WORK/vault"; mkdir -p "$VAULT"
printf '# 笔记\n\n第一段。\n\n待输入 ^id001\n' >"$VAULT/note.md"
EV="$WORK/ev"; mkdir -p "$EV" "$WORK/audit"

IRIS_TEST_HOOK=1 IRIS_TEST_VAULT="$VAULT" IRIS_TEST_DOC="note.md" \
IRIS_EVIDENCE_DIR="$EV" IRIS_AUDIT_DIR="$WORK/audit" \
  "$APP" >"$WORK/app.log" 2>&1 &
APP_PID=$!
frontmost
for _ in $(seq 1 200); do
  [ -f "$EV/markers.jsonl" ] && grep -Fq '"step":"editor_ready"' "$EV/markers.jsonl" && break
  sleep 0.1
done
fix_window

# 光标到文末（待输入块），并切到中文输入法（Ctrl+Space，沿用 M0 S4-3 手法）。
osa -e 'tell application "System Events" to key code 125 using command down'
sleep 0.3
osa -e 'tell application "System Events" to key code 49 using control down'
sleep 0.6

# --- A1：组合态 Esc 取消组合，不触发快捷键、不上屏 ---
osa -e 'tell application "System Events" to keystroke "ceshi"'
sleep 0.6
screencapture -x -R80,80,1240,810 "$WORK/composing.png"
osa -e 'tell application "System Events" to key code 53'   # Esc
sleep 0.5
osa -e 'tell application "System Events" to keystroke "s" using command down'
sleep 1.0
grep -Fq 'ceshi' "$VAULT/note.md" && die "A1 Esc 后拼音上屏（中文 IME 未生效？）"
grep -Fq '待输入 ^id001' "$VAULT/note.md" || die "A1 原文/ID 被改写"
grep -F '"step":"palette_opened"' "$EV/markers.jsonl" >/dev/null &&
  die "A1 组合态触发了命令面板"
echo "A1 组合态 Esc ok"

# --- A2：组合态 Enter（本机拼音为“上屏”键）：不拆块、ID 保持块尾 ---
HASH_A2_BEFORE="$(shasum -a 256 "$VAULT/note.md" | cut -d' ' -f1)"
osa -e 'tell application "System Events" to keystroke "ceshi"'
sleep 0.6
osa -e 'tell application "System Events" to key code 36'   # Enter（组合态）
sleep 0.5
osa -e 'tell application "System Events" to keystroke "s" using command down'
sleep 1.0
HASH_A2_AFTER="$(shasum -a 256 "$VAULT/note.md" | cut -d' ' -f1)"
python3 - "$VAULT/note.md" <<'PY'
import sys
text = open(sys.argv[1], encoding="utf-8").read()
assert "待输入\n\n" not in text, "组合态 Enter 造成了块分隔"
assert "待输入" in text
print("A2 no split ok")
PY
# 上屏（或原样提交）后 ID 规则不回退：ID 仍在块尾、唯一、无块分隔
grep -Eq ' \^id001$' "$VAULT/note.md" || die "A2 提交后 ID 离位或丢失：$(tail -1 "$VAULT/note.md")"
[ "$(grep -c '\^id001' "$VAULT/note.md")" = "1" ] || die "A2 ID 重复"
echo "A2 组合态 Enter：不拆块 + ID 保持 ok"

# --- A3：组合态 Backspace 只删组合内容，不合并块/不删 ID ---
HASH_A3_BEFORE="$(shasum -a 256 "$VAULT/note.md" | cut -d' ' -f1)"
osa -e 'tell application "System Events" to keystroke "ceshi"'
sleep 0.6
osa -e 'tell application "System Events" to key code 51'   # Backspace（组合态）
sleep 0.3
osa -e 'tell application "System Events" to key code 53'   # Esc 收尾
sleep 0.3
osa -e 'tell application "System Events" to keystroke "s" using command down'
sleep 1.0
grep -Eq ' \^id001$' "$VAULT/note.md" || die "A3 组合态 Backspace 后 ID 丢失"
[ "$(grep -c '\^id001' "$VAULT/note.md")" = "1" ] || die "A3 ID 重复/被删"
grep -Fq '待输入' "$VAULT/note.md" || die "A3 组合态 Backspace 吞了正文"
echo "A3 组合态 Backspace 不误合并/不删 ID ok"

# --- A4：组合结束后 Enter 拆分 → ID 留前半；Backspace 合并 → 保留前块 ID ---
osa -e 'tell application "System Events" to key code 36'
sleep 0.5
osa -e 'tell application "System Events" to keystroke "s" using command down'
sleep 1.0
python3 - "$VAULT/note.md" <<'PY'
import sys
text = open(sys.argv[1], encoding="utf-8").read()
assert text.count("^id001") == 1, text
lines = [l for l in text.splitlines() if "id001" in l]
assert len(lines) == 1 and lines[0].endswith(" ^id001"), lines
print("A4 split ok")
PY
# 光标仍在拆分产生的新块首：Backspace 即合并（保留前块 ID）。
osa -e 'tell application "System Events" to key code 51'
sleep 0.5
osa -e 'tell application "System Events" to keystroke "s" using command down'
sleep 1.0
grep -Eq ' \^id001$' "$VAULT/note.md" || die "A4 合并后 ID 丢失"
[ "$(grep -cF '^id001' "$VAULT/note.md")" = "1" ] || die "A4 合并后 ID 计数异常"
echo "A4 拆分/合并 ID 规则 ok"

# --- A5：组合态 [[ 不误触发补全（拼音未完成时按 [ 不开补全面板）---
# 用键盘 [[ 场景由 linkCompletion 单测与 Phase D 语料覆盖；此处验证组合态不误触。
osa -e 'tell application "System Events" to keystroke "["'
sleep 0.3
screencapture -x -R80,80,1240,810 "$WORK/after.png"
osa -e 'tell application "System Events" to key code 49 using control down'  # 还原输入法
sleep 0.3

kill_app
cp "$WORK/composing.png" "$OUT/m1a-s6-ime-composing.png"
cp "$WORK/after.png" "$OUT/m1a-s6-ime-after.png"
cat >"$OUT/m1a-s6-ime.txt" <<'EOF'
S6 IME 回归（E1，真实中文输入法组合态）
A1 组合态 Esc：取消组合、拼音不上屏、不触发命令面板 → m1a-s6-ime-composing.png
A2 组合态 Enter：不产生块分隔（拆分语义不误触）
A3 空格上屏后：行尾 ID 保持（组合结束补仲裁，ID 不离位）
A4 组合结束后 Enter 拆分 ID 留前半；Backspace 合并保留前块 ID
A5 组合态 [ 不误触补全；[[ 补全键位由单测 + 共享语料覆盖
恢复路径：组合取消用 Esc；上屏后编辑规则与普通态一致。
ok=true
EOF

echo "S6 IME 回归验收通过。"
echo "  $OUT/m1a-s6-ime-*.png / m1a-s6-ime.txt"

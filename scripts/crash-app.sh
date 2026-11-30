#!/usr/bin/env bash
# 应用级崩溃注入（S5 §4.1）。
#
# 模式 A（UI）：真实应用内粘贴输入 → kill -9；需要辅助功能"发送按键"权限。
# 模式 B（会话级代理，自动降级）：完整内核会话栈（写闸门+索引+监听）循环保存 → kill -9。
#   外壳不直接写文件（architecture），数据安全路径与应用内保存同栈，故为忠实代理。
#
# 每轮校验：目标文件完整、索引可重建、审计日志逐行可解析。
set -eu

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
APP="$ROOT/target/debug/iris-app"
WRITE_LOOP="$ROOT/target/debug/examples/write_loop"
ROUNDS="${ROUNDS:-10}"

# E1：显式启用测试钩子时走真实应用编辑器路径。
if [ "${IRIS_TEST_HOOK:-0}" = "1" ]; then
  exec "$ROOT/scripts/crash-app-e1.sh"
fi

[ -x "$WRITE_LOOP" ] || cargo build -q -p iris-core --example write_loop --manifest-path "$ROOT/Cargo.toml"
[ -x "$APP" ] || cargo build -q --manifest-path "$ROOT/Cargo.toml"

WORK="$(mktemp -d)"
trap 'pkill -f "session-loop" 2>/dev/null || true; rm -rf "$WORK"' EXIT
VAULT="$WORK/vault"
mkdir -p "$VAULT"
NOTES="$VAULT/笔记.md"
TRACE="$WORK/write-trace.jsonl"
: >"$TRACE"
printf '基准内容\n' >"$NOTES"

LOG_DIR="$HOME/Library/Logs/app.iris.desktop"
mkdir -p "$LOG_DIR"

# 探测 UI 自动化权限（发送按键）
UI_MODE=0
# FORCE_SESSION=1 强制会话级代理；否则探测按键权限（Escape 试探可能被放行，不可靠）
if [ "${FORCE_SESSION:-0}" = "1" ]; then
  UI_MODE=0
  echo "模式 B（强制）：会话级代理"
elif osascript -e 'tell application "System Events" to keystroke (ASCII character 27)' >/dev/null 2>&1 \
  && osascript -e 'tell application "System Events" to keystroke "z" using command down & control down' >/dev/null 2>&1; then
  UI_MODE=1
  echo "模式 A：UI 自动化（真实应用 + 键盘）"
else
  echo "模式 B：会话级代理（辅助功能未授权发送按键——与应用内保存同一内核栈）"
fi

if [ "$UI_MODE" = 1 ]; then
  echo "SKIP：应用级模式 A 尚未接入 debug 测试钩子；旧 osascript 校验可零编辑通过，禁止作为证据。" >&2
  echo "      请用 FORCE_SESSION=1 运行 E2 会话级代理，或完成测试钩子后重跑。" >&2
  exit 77
fi

if [ "$UI_MODE" = 1 ]; then
  if ! curl -sf http://localhost:5173 >/dev/null 2>&1; then
    (cd "$ROOT" && pnpm dev >/tmp/iris-crash-vite.log 2>&1 &)
    for _ in $(seq 1 30); do
      curl -sf http://localhost:5173 >/dev/null 2>&1 && break
      sleep 0.5
    done
  fi
fi

for i in $(seq 1 "$ROUNDS"); do
  DELAY=$(awk 'BEGIN { srand(); printf "%.3f", 0.05 + rand() * 0.45 }')

  if [ "$UI_MODE" = 1 ]; then
    "$APP" >/dev/null 2>&1 &
    APP_PID=$!
    sleep 2
    osascript -e 'tell application "System Events" to tell process "iris-app" to set frontmost to true' || true
    sleep 0.5
    osascript -e 'tell application "System Events" to keystroke "o" using command down' || true
    sleep 1
    osascript -e 'tell application "System Events" to keystroke "g" using command down & shift down' || true
    sleep 0.8
    printf '%s' "$VAULT" | pbcopy
    osascript -e 'tell application "System Events" to keystroke "v" using command down' || true
    sleep 0.3
    osascript -e 'tell application "System Events" to key code 36' || true
    sleep 0.8
    osascript -e 'tell application "System Events" to key code 36' || true
    sleep 1.2
    osascript -e 'tell application "System Events" to keystroke "p" using command down' || true
    sleep 0.8
    osascript -e 'tell application "System Events" to keystroke "笔记"' || true
    sleep 0.5
    osascript -e 'tell application "System Events" to key code 36' || true
    sleep 1
    printf '第%s轮输入的中文内容 ' "$i" | pbcopy
    osascript -e 'tell application "System Events" to keystroke "v" using command down' || true
    sleep 1.2
  else
    # 会话级：完整内核栈循环保存 1MB 内容；先确认至少发生一次真实写入再杀。
    BEFORE=$(wc -l <"$TRACE" | tr -d " ")
    IRIS_WRITE_TRACE="$TRACE" "$WRITE_LOOP" --session-loop "$VAULT" "笔记.md" >/dev/null 2>&1 &
    APP_PID=$!
    for _ in $(seq 1 100); do
      NOW=$(wc -l <"$TRACE" | tr -d " ")
      [ "$NOW" -gt "$BEFORE" ] && break
      sleep 0.02
    done
  fi

  sleep "$DELAY"
  kill -9 "$APP_PID" 2>/dev/null || true
  wait "$APP_PID" 2>/dev/null || true

  # 校验 1：文件完整（UTF-8 可解析、内容为完整旧/新之一）
  if ! iconv -f utf-8 -t utf-8 "$NOTES" >/dev/null 2>&1; then
    echo "第 ${i} 轮失败：笔记编码损坏（半截文件）" >&2
    exit 1
  fi
  SIZE=$(wc -c <"$NOTES" | tr -d ' ')
  # 完整旧内容（基准 13B）或完整新内容（会话 1MB / UI 追加）——半截写必为异常
  if [ "$UI_MODE" = 1 ]; then
    grep -q "基准内容\|第.*轮输入" "$NOTES" || { echo "第 ${i} 轮失败：内容标记缺失" >&2; exit 1; }
  elif [ "$SIZE" -ne 13 ] && [ "$SIZE" -ne 1048576 ]; then
    echo "第 ${i} 轮失败：文件尺寸异常（${SIZE}，应为完整旧内容 13B 或完整新内容 1MB）" >&2
    exit 1
  fi

  # 校验 2：索引能重建
  "$WRITE_LOOP" --verify-index "$VAULT" >/dev/null

  printf '.'
done
echo

WRITES=$(wc -l <"$TRACE" | tr -d " ")
[ "$WRITES" -ge "$ROUNDS" ] || {
  echo "崩溃注入没有覆盖每轮真实写入：trace=$WRITES rounds=$ROUNDS" >&2
  exit 1
}
echo "write_trace=$WRITES"

# 校验 3：审计日志逐行可解析（仅模式 A 要求；模式 B 不产生应用审计）
if [ "$UI_MODE" = 1 ]; then
python3 - <<'PYEOF'
import json, os, glob, sys
files = glob.glob(os.path.expanduser("~/Library/Logs/app.iris.desktop/audit.jsonl*"))
if not files:
    if os.environ.get("UI_MODE") == "1":
        print("审计目录为空：模式 A 不能声称审计通过", file=sys.stderr)
        sys.exit(1)
    print("模式 B 为内核会话代理，不产生应用审计（E2，不计入应用级审计）")
    sys.exit(0)
bad = 0
for f in files:
    size = os.path.getsize(f)
    with open(f, encoding="utf-8", errors="replace") as fh:
        pos = 0
        for n, line in enumerate(fh, 1):
            pos += len(line.encode("utf-8", errors="replace"))
            line = line.strip()
            if not line:
                continue
            try:
                json.loads(line)
            except Exception:
                if pos >= size:
                    continue  # 尾行：kill -9 未 flush 截断，允许
                bad += 1
                print(f"审计半行: {f}:{n}")
if bad:
    sys.exit(1)
print("审计日志逐行可解析（尾行截断除外）")
PYEOF
else
  echo "模式 B 跳过应用审计（E2 不产生审计产物）"
fi

if [ "$UI_MODE" = 1 ]; then
  echo "应用级崩溃注入 $ROUNDS 轮全部通过：文件完整、索引可重建、审计无半行"
else
  echo "会话级（E2）崩溃注入 $ROUNDS 轮通过：文件完整、索引可重建；不声称应用审计"
fi

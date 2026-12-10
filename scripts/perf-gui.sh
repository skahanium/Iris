#!/usr/bin/env bash
# GUI 性能/冷启动/内存（macOS）：测试钩子自动打开 vault/doc；debug 构建（钩子仅 debug 可用）。
# 用法：bash scripts/perf-gui.sh [--strict] [--out <目录>] [--help]
# --strict：按 spec §4.1 断言冷启动/内存/输入 P95，失败 exit 1；默认只记录观察值。
# --out <目录>：把证据写入该目录（perf-gui.txt）；不给 --out 时只打印、不落盘。
#   v0.5.0 起不再缺省写 docs/m1b/evidence/v0.3.0/：那是已提交的 M1b 历史证据，
#   每次手动触发都会覆盖它（docs/README 维护规则 8）。要证据请显式给 --out。
set -eu

STRICT=0
OUT=""
usage() {
  cat <<'EOF'
用法：bash scripts/perf-gui.sh [--strict] [--out <目录>] [--help]
  --strict      按 spec §4.1 断言冷启动/内存/输入 P95（失败 exit 1）；缺省只记录观察值
  --out <目录>  把证据写入该目录（perf-gui.txt）；不给则只打印，不覆盖任何已入库证据
  --help        显示本帮助
EOF
}

while [ $# -gt 0 ]; do
  case "$1" in
    --strict) STRICT=1 ;;
    --out)
      OUT="${2:-}"
      [ -n "$OUT" ] || {
        echo "--out 需要目录参数" >&2
        exit 2
      }
      shift
      ;;
    -h | --help)
      usage
      exit 0
      ;;
    *)
      echo "用法：bash scripts/perf-gui.sh [--strict] [--out <目录>]" >&2
      exit 2
      ;;
  esac
  shift
done

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
# shellcheck source=lib/evidence-out.sh
. "$ROOT/scripts/lib/evidence-out.sh"
evidence_guard_clean_tree || exit 2
PROFILE="${IRIS_PERF_PROFILE:-debug}"
if [ "$PROFILE" != "debug" ]; then
  echo "perf-gui 依赖 debug 测试钩子，仅支持 debug；release 端到端用 scripts/archive/perf-release-blackbox.sh（v0.11.0 的 C24 归档已移入 archive/，要用需先移回 scripts/；当前 PARTIAL）" >&2
  exit 2
fi
APP="$ROOT/target/debug/iris-app"
BUILD_ARGS="--debug --no-bundle"
WORK="$(mktemp -d)"
COLD="$WORK/cold-vault"
PERF="$WORK/perf-vault"
mkdir -p "$COLD" "$PERF"
printf '# big ^perf1\n\n' >"$PERF/big.md"
python3 - "$PERF/big.md" <<'PY'
import sys
p=sys.argv[1]
with open(p,"a",encoding="utf-8") as f:
    f.write(("中文段落 with emoji 😀 and **bold**.\n\n")*800)
PY
node "$ROOT/scripts/archive/gen-vault.mjs" "$COLD" >/dev/null

echo "构建应用（${PROFILE}）…"
(cd "$ROOT" && pnpm tauri build $BUILD_ARGS >/dev/null)

kill_app() { kill -9 "$1" 2>/dev/null || true; wait "$1" 2>/dev/null || true; }
wait_marker() { # file, step, count, timeout-tenths
  local file=$1 step=$2 count=${3:-1} tries=${4:-100}
  for _ in $(seq 1 "$tries"); do
    if [ -f "$file" ] && [ "$(grep -c "\"step\":\"$step\"" "$file" 2>/dev/null || true)" -ge "$count" ]; then
      return 0
    fi
    sleep 0.1
  done
  return 1
}

# ---- 冷启动 + 内存（2k vault，先热身生成现有索引） ----
[ -x "$ROOT/target/debug/examples/write_loop" ] || \
  cargo build -q -p iris-core --example write_loop --manifest-path "$ROOT/Cargo.toml"
# v0.6.0 S11：缺省仍预热索引（热缓存口径，与既有证据可比）；`--no-prewarm` 跳过预热，
# 测「索引不存在」的冷启动。注意这只去掉**索引**预热——OS 页缓存的冷热另算，
# 真要冷盘缓存需先 `sudo purge`（summary 的 os_page_cache 字段记录是否执行过）。
PREWARM=1
for arg in "$@"; do
  case "$arg" in --no-prewarm) PREWARM=0 ;; esac
done
if [ "$PREWARM" -eq 1 ]; then
  "$ROOT/target/debug/examples/write_loop" --open-once "$COLD" >/dev/null
fi

EV="$WORK/cold-evidence"; mkdir -p "$EV"
IRIS_TEST_HOOK=1 IRIS_TEST_INPUT=1 IRIS_TEST_VAULT="$COLD" IRIS_TEST_DOC="长文/note-0000.md" \
IRIS_EVIDENCE_DIR="$EV" IRIS_AUDIT_DIR="$WORK/cold-audit" \
  "$APP" >"$WORK/cold.log" 2>&1 &
PID=$!
if ! wait_marker "$EV/markers.jsonl" editor_ready 1 100; then
  echo "冷启动失败：editor_ready 超时" >&2; kill_app "$PID"; exit 1
fi
wait_marker "$EV/markers.jsonl" input_accepted 1 30 || {
  echo "冷启动失败：input_accepted 超时" >&2; kill_app "$PID"; exit 1
}
sleep 0.2
COLD_MS=$(python3 - "$EV/markers.jsonl" <<'PY'
import json,sys
for line in open(sys.argv[1],encoding="utf-8"):
    v=json.loads(line)
    if v.get("step")=="input_accepted":
        print(v["elapsed_ms"]); break
PY
)
# 进程树 RSS（KB）
MEM_KB=$(python3 - "$PID" <<'PY'
import subprocess,sys
pid=int(sys.argv[1])
out=subprocess.check_output(["ps","-axo","pid,ppid,rss"],text=True).splitlines()[1:]
rss={}
children={}
for line in out:
    p,pp,r=line.split(None,2)
    p,pp,r=int(p),int(pp),int(r)
    rss[p]=r
    children.setdefault(pp,[]).append(p)
total=0; stack=[pid]; seen=set()
while stack:
    p=stack.pop()
    if p in seen: continue
    seen.add(p)
    total += rss.get(p,0)
    stack.extend(children.get(p,[]))
print(total)
PY
)
kill_app "$PID"
echo "cold_start_input_ms=$COLD_MS"
echo "memory_rss_kb=$MEM_KB"

# ---- 30k 击键 P95（CM6 keydown→rAF） ----
EV2="$WORK/perf-evidence"; mkdir -p "$EV2"
IRIS_TEST_HOOK=1 IRIS_TEST_PERF=1 IRIS_TEST_VAULT="$PERF" IRIS_TEST_DOC="big.md" \
IRIS_EVIDENCE_DIR="$EV2" IRIS_AUDIT_DIR="$WORK/perf-audit" \
  "$APP" >"$WORK/perf.log" 2>&1 &
PID=$!
if ! wait_marker "$EV2/markers.jsonl" editor_ready 1 100; then
  echo "P95 失败：editor_ready 超时" >&2; kill_app "$PID"; exit 1
fi
osascript <<'OSA' || true
tell application "System Events"
  tell process "iris-app" to set frontmost to true
  delay 0.2
  repeat 100 times
    keystroke "a"
    delay 0.01
  end repeat
end tell
OSA
wait_marker "$EV2/markers.jsonl" perf 100 50 || true
sleep 0.5
kill_app "$PID"
P95_LINE="$(python3 - "$EV2/markers.jsonl" <<'PY'
import json,sys
vals=[]
for line in open(sys.argv[1],encoding="utf-8"):
    v=json.loads(line)
    if v.get("step")=="perf" and isinstance(v.get("data"),dict) and "ms" in v["data"]:
        vals.append(float(v["data"]["ms"]))
assert len(vals) >= 20, f"perf 样本不足：{len(vals)}"
vals.sort()
p95=vals[int((len(vals)-1)*0.95)]
print(f"keystroke_p95_ms={p95:.2f} samples={len(vals)}")
PY
)"
echo "$P95_LINE"

P95="${P95_LINE#keystroke_p95_ms=}"
P95="${P95%% *}"
if [ "$STRICT" = 1 ]; then
  python3 - "$COLD_MS" "$MEM_KB" "$P95" <<'PY'
import sys
cold, mem, p95 = float(sys.argv[1]), float(sys.argv[2]), float(sys.argv[3])
assert cold < 1000, f"冷启动超出预算：{cold}ms"
assert mem < 600 * 1024, f"常驻内存超出预算：{mem}KB"
# keystroke_p95 = keydown→rAF = 输入延迟，对 spec §4.1 硬门槛 <50ms。
# spec §4.2 的 16ms 帧预算是「击键到绘制」（keydown→paint），与本指标不同。
assert p95 < 50, f"输入 P95 超出预算：{p95}ms"
print(f"strict ok：cold={cold}ms mem={mem}KB input_p95={p95}ms")
PY
  OK_LINE="ok=strict"
else
  OK_LINE="ok=observed"
fi

if [ -z "$OUT" ]; then
  echo "未给 --out：不写证据文件（避免覆盖已入库的 M1b 历史证据）"
  echo "cold_start_input_ms=${COLD_MS} memory_rss_kb=${MEM_KB} ${P95_LINE} ${OK_LINE}"
  exit 0
fi

mkdir -p "$OUT"
cat >"$OUT/perf-gui.txt" <<EOF
GUI 性能（${PROFILE}，测试钩子）
date=$(date -u +%Y-%m-%dT%H:%M:%SZ)
$(evidence_meta_lines)
machine=$(sysctl -n machdep.cpu.brand_string 2>/dev/null || echo unknown) / $(sw_vers -productVersion 2>/dev/null || echo unknown)
profile=$PROFILE
prewarmed=$([ "$PREWARM" -eq 1 ] && echo yes || echo no)
cold_start_input_ms=$COLD_MS
memory_rss_kb=$MEM_KB
$P95_LINE
说明：默认只记录观察值；--strict 按 spec §4.1 断言。release 端到端见 scripts/archive/perf-release-blackbox.sh（已归档；PARTIAL 时不以 debug 冒充）。
$OK_LINE
EOF
echo "证据：${OUT}/perf-gui.txt"

#!/usr/bin/env bash
# GUI 性能/冷启动/内存（macOS）：测试钩子自动打开 vault/doc。
# 用法：bash scripts/perf-gui.sh [--strict] [--no-prewarm] [--out <目录>] [--help]
# --strict：按 spec §4.1 断言冷启动/内存/输入 P95，失败 exit 1；默认只记录观察值。
# --no-prewarm：跳过 `write_loop --open-once` 的索引预热，测「索引不存在」的冷启动。
#   注意这只去掉**索引**预热——OS 页缓存的冷热另算，真要冷盘缓存需先 `sudo purge`。
# --out <目录>：把证据写入该目录（perf-gui.txt）；不给 --out 时只打印、不落盘。
#   v0.5.0 起不再缺省写 docs/m1b/evidence/v0.3.0/：那是已提交的 M1b 历史证据，
#   每次手动触发都会覆盖它（docs/README 维护规则 8）。要证据请显式给 --out。
#
# 档位：IRIS_PERF_PROFILE=debug（缺省）/ release。release 需 `--features perf-probe`
# 构建（见 src-tauri/Cargo.toml 与 ipc.rs::test_hook_enabled）——默认 release 仍零钩子。
set -eu

STRICT=0
OUT=""
# v0.11.7：`--no-prewarm` 此前是死代码——主 arg loop 对未知 flag 直接 exit 2，而即便
# 不 exit，循环末尾的 `shift` 也已把 "$@" 清空，到下面解析 PREWARM 时什么都不剩。
# 于是 `prewarmed=` 字段永远写 yes，docs/m3/results.md:56 记的「部分闭合」并不成立。
PREWARM=1
usage() {
  cat <<'EOF'
用法：bash scripts/perf-gui.sh [--strict] [--no-prewarm] [--out <目录>] [--help]
  --strict        按 spec §4.1 断言冷启动/内存/输入 P95（失败 exit 1）；缺省只记录观察值
  --no-prewarm    跳过索引预热，测「索引不存在」的冷启动（OS 页缓存冷热另算）
  --out <目录>    把证据写入该目录（perf-gui.txt）；不给则只打印，不覆盖任何已入库证据
  --help          显示本帮助
环境变量：
  IRIS_PERF_PROFILE=debug|release   缺省 debug；release 需 perf-probe 特性构建
  IRIS_PERF_LINKS=sparse|dense      夹具链接密度档位，缺省 sparse（见 gen-vault.mjs）
EOF
}

while [ $# -gt 0 ]; do
  case "$1" in
    --strict) STRICT=1 ;;
    --no-prewarm) PREWARM=0 ;;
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
      echo "用法：bash scripts/perf-gui.sh [--strict] [--no-prewarm] [--out <目录>]" >&2
      exit 2
      ;;
  esac
  shift
done

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
# shellcheck source=lib/evidence-out.sh
. "$ROOT/scripts/lib/evidence-out.sh"
evidence_guard_clean_tree || exit 2
# v0.11.15：机器负载守卫（debt G14）——冷启动 / 输入 P95 对机器是否空闲极敏感。
evidence_guard_machine_idle || exit 2
PROFILE="${IRIS_PERF_PROFILE:-debug}"
LINKS="${IRIS_PERF_LINKS:-sparse}"
if [ "$PROFILE" != "debug" ] && [ "$PROFILE" != "release" ]; then
  echo "IRIS_PERF_PROFILE 只接受 debug | release（当前：${PROFILE}）" >&2
  exit 2
fi
if [ "$LINKS" != "sparse" ] && [ "$LINKS" != "dense" ]; then
  echo "IRIS_PERF_LINKS 只接受 sparse | dense（当前：${LINKS}）" >&2
  exit 2
fi
if [ "$PROFILE" = "release" ]; then
  # v0.11.7：release 档需要 perf-probe 特性——`ipc.rs::test_hook_enabled` 在
  # `cfg!(debug_assertions) || cfg!(feature = "perf-probe")` 时才放行。默认 release
  # 构建仍然零钩子（「release 不写盘」的不变量不变）。
  # 注意 `tauri build` 缺省就是 release（`--debug` 才是 debug），没有 `--release` flag。
  APP="$ROOT/target/release/iris-app"
  BUILD_ARGS="--no-bundle --features perf-probe"
else
  APP="$ROOT/target/debug/iris-app"
  BUILD_ARGS="--debug --no-bundle"
fi
WORK="$(mktemp -d)"
COLD="$WORK/cold-vault"
PERF="$WORK/perf-vault"
mkdir -p "$COLD" "$PERF"
# v0.11.7：输入延迟夹具从「1 个文件 / 24k 字符 / 零公式零表格」换成 gen-vault 的
# 真实形状长文——spec §4.1 写的预算口径是「3 万字、含公式表格」，旧夹具把 KaTeX、
# 表格 widget、装饰层三条最贵的路径整个排除在外，测出来的 P95 不对应预算。
node "$ROOT/scripts/gen-vault.mjs" "$PERF" --notes 12 --long 1 --links "$LINKS" >/dev/null
node "$ROOT/scripts/gen-vault.mjs" "$COLD" --links "$LINKS" >/dev/null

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
# PREWARM 已在 arg loop 里解析（v0.11.7 修死代码）；缺省预热索引，与既有证据可比。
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

# ---- 3 万字击键 P95（CM6 keydown→rAF） ----
# 夹具是 gen-vault 的 1 篇 3 万字长文（含公式 / 表格 / mermaid / callout / 脚注 /
# 内联链接），对应 spec §4.1「3 万字、含公式表格」的口径。
EV2="$WORK/perf-evidence"; mkdir -p "$EV2"
IRIS_TEST_HOOK=1 IRIS_TEST_PERF=1 IRIS_TEST_VAULT="$PERF" IRIS_TEST_DOC="长文/note-0000.md" \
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

# 帧预算代理（keydown → double-rAF）：仅作趋势，不是 keydown→paint。
# v0.12.11 / B40：真实 keydown→paint 由页面 Event Timing API（name=keydown 的 event
# entry.duration）另记于 paint_p95_ms；两者都不参与 --strict（spec §4.2 目标线，只
# 记录趋势），也不得互相冒充。
FRAME_LINE="$(python3 - "$EV2/markers.jsonl" <<'PY'
import json,sys
vals=[]
for line in open(sys.argv[1],encoding="utf-8"):
    v=json.loads(line)
    if v.get("step")=="perf_frame" and isinstance(v.get("data"),dict) and "ms" in v["data"]:
        vals.append(float(v["data"]["ms"]))
if vals:
    vals.sort()
    p95=vals[int((len(vals)-1)*0.95)]
    print(f"frame_proxy_p95_ms={p95:.2f} samples={len(vals)} proxy=keydown_double_rAF")
else:
    print("frame_proxy_p95_ms=unavailable samples=0 proxy=keydown_double_rAF")
PY
)" || FRAME_LINE="frame_proxy_p95_ms=unavailable samples=0 proxy=keydown_double_rAF"
echo "$FRAME_LINE"

# B40 · 真实 keydown→paint（Event Timing API；durationThreshold=16ms，仅上报 ≥16ms）。
PAINT_LINE="$(python3 - "$EV2/markers.jsonl" <<'PY'
import json,sys
vals=[]
for line in open(sys.argv[1],encoding="utf-8"):
    v=json.loads(line)
    if v.get("step")=="perf_paint" and isinstance(v.get("data"),dict) and "ms" in v["data"]:
        vals.append(float(v["data"]["ms"]))
if vals:
    vals.sort()
    p95=vals[int((len(vals)-1)*0.95)]
    print(f"paint_p95_ms={p95:.2f} samples={len(vals)} source=event_timing")
else:
    print("paint_p95_ms=unavailable samples=0 source=event_timing")
PY
)" || PAINT_LINE="paint_p95_ms=unavailable samples=0 source=event_timing"
echo "$PAINT_LINE"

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
  echo "cold_start_input_ms=${COLD_MS} memory_rss_kb=${MEM_KB} ${P95_LINE} ${FRAME_LINE} ${OK_LINE}"
  exit 0
fi

mkdir -p "$OUT"
# 注意：本 heredoc **不引号**（要展开 $VAR），所以正文里不能出现反引号——否则会被
# 当成命令替换执行（v0.11.7 第一版在说明里写了 setTimeout 的反引号，实跑报
# "syntax error near unexpected token `...'" 且把 $LINKS 判成 unbound）。
cat >"$OUT/perf-gui.txt" <<EOF
GUI 性能（${PROFILE}，测试钩子）
date=$(date -u +%Y-%m-%dT%H:%M:%SZ)
$(evidence_meta_lines)
$(evidence_loadavg_line)
machine=$(sysctl -n machdep.cpu.brand_string 2>/dev/null || echo unknown) / $(sw_vers -productVersion 2>/dev/null || echo unknown)
profile=$PROFILE
fixture_links=${LINKS}
prewarmed=$([ "$PREWARM" -eq 1 ] && echo yes || echo no)
cold_start_input_ms=$COLD_MS
memory_rss_kb=$MEM_KB
$P95_LINE
$FRAME_LINE
$PAINT_LINE

已知偏差（v0.11.7 记录，勿在比较时忽略）：
  input_inject_delay_ms=50
    cold_start_input_ms 含 src/App.tsx:3093 的 setTimeout(..., 50)——editor_ready 之后
    延后一拍再注入字符（selectDoc 的 navLock 在 onReady 之后才归 idle）。因此该值相对
    「到可输入」的系统性偏高约 50ms；跨版本比较时口径一致，但不要当成绝对值。
  memory_sampling=启动后 0.2s 的进程树 RSS
    不是稳态值——此刻缓存尚冷。600MB 预算（spec §4.1）在此口径下判定。
  keystroke_p95 = keydown 到 rAF（输入延迟，spec §4.1 硬门槛 <50ms）
    **不是** spec §4.2 的 16ms 帧预算（keydown 到 paint）；两者按 spec §4.2 禁止互相替代。
  frame_proxy_p95_ms = keydown 到 double-rAF（帧预算趋势代理；不是 paint，不能拿来判 16ms）
  paint_p95_ms = keydown 到下一次绘制（Event Timing API，B40；source=event_timing）
    durationThreshold=16ms（规范最小值）：只上报 duration ≥16ms 的 keydown，故它是有
    下限的趋势值，不是全量分布；§4.2 目标线只记录趋势、不阻断（--strict 不判它）。
    WebKit 不支持 Event Timing 时会输出 unavailable samples=0，不得用 frame_proxy 冒充。
  冷启动 vault 为 gen-vault.mjs 生成的 2k 真实形状语料（links=${LINKS}）；
  输入延迟 vault 为其中 1 篇 3 万字长文（含公式 / 表格 / mermaid / callout / 脚注）。

说明：默认只记录观察值；--strict 按 spec §4.1 断言。release 档需 perf-probe 特性构建；
不依赖钩子的外部 AX/CGEvent 口径见 scripts/perf-release-blackbox.sh。
$OK_LINE
EOF
echo "证据：${OUT}/perf-gui.txt"

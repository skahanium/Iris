#!/usr/bin/env bash
# E1 真实应用崩溃证据（macOS）：自动打开 vault/doc，编辑→⌘S→再编辑→kill -9。
# 依赖：IRIS_TEST_HOOK/IRIS_TEST_VAULT/IRIS_TEST_DOC 测试钩子；辅助功能发送按键。
# 用法：bash scripts/crash-app-e1.sh [--out <目录>] [--force] [--help]
#   v0.5.0 起不再缺省写 docs/m1a/evidence/v0.2.3/：那是已提交的 M1a 历史证据，
#   每次手动触发都会覆盖它（docs/README 维护规则 8）。缺省写入 ${TMPDIR} 下的临时目录。
set -eu

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
APP="$ROOT/target/debug/iris-app"
ROUNDS="${ROUNDS:-10}"

usage() {
  cat <<'EOF'
用法：bash scripts/crash-app-e1.sh [--out <目录>] [--force] [--help]
  --out <目录>  证据输出目录（等价环境变量 IRIS_EVIDENCE_OUT）；
                缺省写入 ${TMPDIR} 下的临时目录并打印路径，不碰任何已入库证据
  --force       允许 --out 指向已入库证据目录（会覆盖历史证据，docs/README 维护规则 8）
  --help        显示本帮助
环境变量：ROUNDS=<轮数>（缺省 10）
EOF
}

FORCE=0
OUT="${IRIS_EVIDENCE_OUT:-}"
while [ $# -gt 0 ]; do
  case "$1" in
    --out)
      OUT="${2:-}"
      [ -n "$OUT" ] || {
        echo "--out 需要目录参数" >&2
        exit 2
      }
      shift
      ;;
    --force) FORCE=1 ;;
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

# 归一化为绝对路径（目录可能尚不存在）；脚本后续会 cd 到别处，必须用绝对路径。
resolve_out() {
  local p="$1" dir base
  base="$(basename "$p")"
  dir="$(cd "$(dirname "$p")" 2>/dev/null && pwd -P || true)"
  if [ -n "$dir" ]; then
    printf '%s\n' "${dir%/}/${base}"
  else
    case "$p" in
      /*) printf '%s\n' "$p" ;;
      *) printf '%s\n' "${PWD}/${p}" ;;
    esac
  fi
}

OUT_DEFAULT=0
if [ -n "$OUT" ]; then
  OUT="$(resolve_out "$OUT")"
  if [ "$FORCE" != "1" ]; then
    TRACKED_COUNT="$(git -C "$ROOT" ls-files -- "$OUT" 2>/dev/null | wc -l | tr -d ' ' || true)"
    REASON=""
    if [ "${TRACKED_COUNT:-0}" -gt 0 ]; then
      REASON="目录内已有 ${TRACKED_COUNT} 个 git 已跟踪文件"
    fi
    case "$OUT" in
      *docs/m1a/evidence* | *docs/m1b/evidence* | *docs/m2/evidence*)
        if [ -n "$REASON" ]; then
          REASON="${REASON}；命中历史里程碑证据目录"
        else
          REASON="命中历史里程碑证据目录"
        fi
        ;;
    esac
    if [ -n "$REASON" ]; then
      {
        echo "拒绝执行：--out 指向历史或已入库证据目录，不覆盖历史证据（docs/README 维护规则 8）"
        echo "  目录：${OUT}"
        echo "  判定：${REASON}"
        echo "可执行做法："
        echo "  1) 不传 --out：证据写入 \${TMPDIR} 下的临时目录并打印路径（缺省行为）"
        echo "  2) 写到别处：bash scripts/crash-app-e1.sh --out \"\${TMPDIR:-/tmp}/iris-crash-e1\""
        echo "  3) 确需重写该目录：追加 --force（会覆盖已提交证据，须在版本分支上并同步更新文档）"
      } >&2
      exit 2
    fi
  fi
else
  TMP_BASE="${TMPDIR:-/tmp}"
  OUT="$(mktemp -d "${TMP_BASE%/}/iris-crash-e1.XXXXXX")"
  OUT_DEFAULT=1
  echo "证据输出目录（缺省临时目录，未写入任何已入库证据目录）：$OUT"
fi
mkdir -p "$OUT"

WORK="$(mktemp -d)"
VAULT="$WORK/vault"
# 测试隔离：同名进程（例如手工验收实例）会让 System Events 把按键发给错误窗口。
pkill -9 -x iris-app 2>/dev/null || true
mkdir -p "$VAULT"
printf '# A\n\nBASE\n' >"$VAULT/A.md"

echo "构建应用与 write_loop…"
(cd "$ROOT" && pnpm tauri build --debug --no-bundle >/dev/null)
cargo build -q -p iris-core --example write_loop --manifest-path "$ROOT/Cargo.toml"

for i in $(seq 1 "$ROUNDS"); do
  AUDIT="$WORK/audit-$i"
  EVIDENCE="$WORK/evidence-$i"
  mkdir -p "$AUDIT" "$EVIDENCE"
  OLD="$WORK/old-$i"
  SEED="$WORK/seed-$i"
  NEW="$WORK/new-$i"
  cp "$VAULT/A.md" "$OLD"
  printf '# A\n\nE1-%s-SEED\n' "$i" >"$SEED"
  printf '# A\n\nE1-%s\n' "$i" >"$NEW"

  IRIS_TEST_HOOK=1 \
  IRIS_TEST_VAULT="$VAULT" \
  IRIS_TEST_DOC=A.md \
  IRIS_EVIDENCE_DIR="$EVIDENCE" \
  IRIS_AUDIT_DIR="$AUDIT" \
    "$APP" >"$WORK/app-$i.log" 2>&1 &
  PID=$!

  # 等待测试钩子完成自动打开和编辑器挂载
  ready=0
  for _ in $(seq 1 80); do
    if grep -q '"step":"editor_ready"' "$EVIDENCE/markers.jsonl" 2>/dev/null; then
      ready=1
      break
    fi
    sleep 0.1
  done
  if [ "$ready" -ne 1 ]; then
    echo "第 $i 轮失败：应用未在 8s 内完成自动打开" >&2
    kill -9 "$PID" 2>/dev/null || true
    exit 1
  fi
  sleep 0.2

  OLD_CLIP=$(pbpaste 2>/dev/null || true)
  pbcopy <"$SEED"
  osascript -e 'tell application "System Events" to tell process "iris-app" to set frontmost to true' \
    -e 'delay 0.2' \
    -e 'tell application "System Events" to keystroke "a" using command down' \
    -e 'delay 0.1' \
    -e 'tell application "System Events" to keystroke "v" using command down' \
    -e 'delay 0.1' \
    -e 'tell application "System Events" to keystroke "s" using command down'
  sleep 0.8
  if ! cmp -s "$VAULT/A.md" "$SEED"; then
    echo "第 $i 轮失败：⌘S 后文件不是 seed（应用编辑/保存未生效）" >&2
    kill -9 "$PID" 2>/dev/null || true
    printf '%s' "$OLD_CLIP" | pbcopy
    exit 1
  fi

  # 第二次编辑后随机 kill；文件只允许完整旧内容或完整新内容
  pbcopy <"$NEW"
  osascript -e 'tell application "System Events" to tell process "iris-app" to set frontmost to true' \
    -e 'delay 0.1' \
    -e 'tell application "System Events" to keystroke "a" using command down' \
    -e 'delay 0.1' \
    -e 'tell application "System Events" to keystroke "v" using command down'
  DELAY=$(awk 'BEGIN { srand(); printf "%.3f", 0.1 + rand() * 0.8 }')
  sleep "$DELAY"
  kill -9 "$PID" 2>/dev/null || true
  wait "$PID" 2>/dev/null || true
  printf '%s' "$OLD_CLIP" | pbcopy

  if ! cmp -s "$VAULT/A.md" "$SEED" && ! cmp -s "$VAULT/A.md" "$NEW"; then
    echo "第 $i 轮失败：文件既不是完整旧内容也不是完整新内容" >&2
    exit 1
  fi
  iconv -f utf-8 -t utf-8 "$VAULT/A.md" >/dev/null
  grep -q '"step":"input_accepted"' "$EVIDENCE/markers.jsonl"

  # 审计：至少一条 begin；commit 的 hash 必须与某次落盘内容一致
  SEED_HASH=$("$ROOT/target/debug/examples/write_loop" --hash "$SEED")
  NEW_HASH=$("$ROOT/target/debug/examples/write_loop" --hash "$NEW")
  python3 - "$AUDIT" "$SEED_HASH" "$NEW_HASH" "$PID" <<'PY'
import glob, json, os, sys
audit_dir, seed_hash, new_hash, pid = sys.argv[1:5]
lines = []
for f in glob.glob(os.path.join(audit_dir, "audit.jsonl*")):
    with open(f, encoding="utf-8", errors="strict") as fh:
        for line in fh:
            line = line.strip()
            if line:
                lines.append(json.loads(line))
assert lines, "审计目录为空"
assert any(x.get("fields", {}).get("op") == "begin" for x in lines), "缺 begin"
assert any(x.get("fields", {}).get("pid") == int(pid) for x in lines), "pid 不属于本轮应用"
assert any(x.get("fields", {}).get("actor") for x in lines), "缺 actor"
commit_hashes = {
    x.get("fields", {}).get("hash")
    for x in lines
    if x.get("fields", {}).get("op") == "commit"
}
assert commit_hashes, "缺 commit"
assert commit_hashes <= {seed_hash, new_hash}, f"commit hash 不属于 seed/new：{commit_hashes}"
PY
  if find "$VAULT" -type f -name 'audit*' | grep -q .; then
    echo "第 $i 轮失败：vault 内出现审计文件" >&2
    exit 1
  fi

  "$ROOT/target/debug/examples/write_loop" --verify-index "$VAULT" >/dev/null
  printf '.'
done
echo
echo "E1 应用级崩溃 $ROUNDS 轮通过：自动打开、编辑、⌘S、再编辑、kill -9、审计/索引校验"
echo "证据目录：$WORK"

: >"$OUT/m1a-crash-markers.jsonl"
for f in "$WORK"/evidence-*/markers.jsonl; do cat "$f" >>"$OUT/m1a-crash-markers.jsonl"; done
: >"$OUT/m1a-crash-audit.jsonl"
for f in "$WORK"/audit-*/audit.jsonl*; do cat "$f" >>"$OUT/m1a-crash-audit.jsonl"; done
cat >"$OUT/m1a-crash.txt" <<EOF
E1 应用级崩溃（debug 构建，真实文件 + kill -9）
rounds=$ROUNDS
markers=$(wc -l <"$OUT/m1a-crash-markers.jsonl" | tr -d ' ')
audit_records=$(wc -l <"$OUT/m1a-crash-audit.jsonl" | tr -d ' ')
每轮：文件只允许完整旧内容或完整新内容；UTF-8 可解码；审计含 begin/commit 且 hash 属于 seed/new；vault 内无审计文件；索引校验通过。
ok=true
EOF
echo "归档：$OUT/m1a-crash-markers.jsonl / m1a-crash-audit.jsonl / m1a-crash.txt"
if [ "$OUT_DEFAULT" = "1" ]; then
  echo "（缺省临时目录，未写入任何已入库证据目录；要归档请显式给 --out）"
fi

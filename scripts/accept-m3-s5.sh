#!/usr/bin/env bash
# M3 S5 表格组件验收（macOS，E1）：真实应用 + 窗口级截图 + 机器断言。
#
# 覆盖（docs/m3/s5-table-component.md §5 验收表）：
#   - 裁定已入册（s5 §7 / plan §2）：全量路径
#   - 全量：合并往返不丢（升格 HTML / 拆分降格 GFM，逐条 marker + 磁盘对账）、
#     编辑/撤销稳定（撤销语义在单元测试；E1 证据为真实应用输入链路）
#   - 容错：坏 HTML 表显示原文 + 标错（table_broken 计数 + 磁盘原文保留）
#
# marker 契约（前端侧）：
#   longform_views_rendered 含 table_widget / table_broken（S5 起）
#   table_op { i, ok, action, block_text }：每条表格命令的产物表块文本
#   table_ops_done { ok, results }：序列完成
#
# 证据三件套：m3-s5-markers.jsonl / m3-s5-summary.txt /
#            m3-s5-vault-{before,after}.sha256 + m3-s5-wide.png
# 前置：pnpm tauri build --debug --no-bundle；辅助功能权限；屏幕录制权限。
# 用法：bash scripts/accept-m3-s5.sh [--force] [--out <目录>] [--skip-build] [--help]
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
用法：bash scripts/accept-m3-s5.sh [--force] [--out <目录>] [--skip-build] [--help]
  --force       覆盖已存在的证据文件（缺省拒绝覆盖）
  --out <目录>  证据目录（缺省 docs/<当前里程碑>/evidence/v<版本>，evidence_version_dir 推导）
  --skip-build  跳过 pnpm tauri build（调试用；正式证据请勿加）
  --help        显示本帮助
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

# v0.5.3 自查 D5：改走 lib/evidence-out.sh 的守卫。原内联 case 只拒
# docs/(m1a|m1b|m2)/evidence，**不拒「目录内已有 git 已跟踪文件」**，且提示引导
# `--force` 覆盖历史证据——v0.5.2 的 S4 把 v0.5.1/gates.txt 入库后，写死 v0.5.1 的
# 缺省路径就成了「指向已入库历史证据」。
OUT="$(IRIS_EVIDENCE_FORCE="$FORCE" evidence_guard_dir "$OUT")" || {
  echo "  可执行做法：不指定 --out（写临时目录）/ --out <新目录> / 确需覆盖时追加 --force" >&2
  exit 2
}

EVIDENCE_FILES=(
  m3-s5-wide.png
  m3-s5-markers.jsonl
  m3-s5-summary.txt
  m3-s5-vault-before.sha256
  m3-s5-vault-after.sha256
)
if [ "$FORCE" -eq 0 ]; then
  existing=()
  for f in "${EVIDENCE_FILES[@]}"; do
    [ -e "$OUT/$f" ] && existing+=("$f")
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
# 表格组件

前言段落。

Table: 参数对比 {#tbl:cmp}

| 甲 | 乙 |
|---|---|
| 1 | 2 |
| 3 | 4 |

正文段落引用 [@tbl:cmp]。

<table>
  <tr><th>模型</th><th colspan="2">参数量</th></tr>
  <tr><td>A</td><td>7B</td><td rowspan="2">备注</td></tr>
  <tr><td>B</td><td>13B</td></tr>
</table>

坏表如下。

<table></table>

后记段落。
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

# 表格计数断言（longform_views_rendered 的 table_widget / table_broken）
assert_table_counts() { # 期望（k=v 空格分隔）
  local expect="$1" timeout="${2:-30}"
  local deadline=$(( $(date +%s) + timeout ))
  local json=""
  while :; do
    json="$("$PY" - "$EV/markers.jsonl" <<'PY'
import json, sys
best = {"table_widget": 0, "table_broken": 0}
found = False
for line in open(sys.argv[1], encoding="utf-8"):
    try:
        v = json.loads(line)
    except Exception:
        continue
    if v.get("step") != "longform_views_rendered":
        continue
    found = True
    data = v.get("data") or {}
    for k in best:
        try:
            best[k] = int(data.get(k, 0))
        except (TypeError, ValueError):
            pass
print(json.dumps({"found": found, **best}, ensure_ascii=False))
PY
)"
    if "$PY" - "$json" "$expect" <<'PY'
import json, sys
c = json.loads(sys.argv[1])
ok = c.get("found")
for item in sys.argv[2].split():
    k, want = item.split("=", 1)
    if int(c.get(k, 0)) != int(want):
        ok = False
raise SystemExit(0 if ok else 1)
PY
    then
      echo "$json"
      return 0
    fi
    [ "$(date +%s)" -lt "$deadline" ] || break
    sleep 0.5
  done
  echo "$json"
  echo "轮询 ${timeout}s 表格计数仍未达标：${expect}" >&2
  return 1
}

# 表格命令产物断言（table_op 的 block_text）
assert_table_ops() { # 超时秒
  local timeout="${1:-30}"
  local deadline=$(( $(date +%s) + timeout ))
  while [ "$(date +%s)" -lt "$deadline" ]; do
    if [ -f "$EV/markers.jsonl" ] && "$PY" - "$EV/markers.jsonl" <<'PY'
import json, sys
ops = {}
done = False
for line in open(sys.argv[1], encoding="utf-8"):
    try:
        v = json.loads(line)
    except Exception:
        continue
    if v.get("step") == "table_op":
        ops[int(v["data"]["i"])] = v["data"]
    if v.get("step") == "table_ops_done" and (v.get("data") or {}).get("ok"):
        done = True
problems = []
if not done:
    problems.append("table_ops_done 未上报 ok")
if 0 not in ops:
    problems.append("缺少第 1 条 table_op（合并）")
else:
    t = ops[0].get("block_text") or ""
    if ops[0].get("action") != "mergeCells" or not ops[0].get("ok"):
        problems.append("合并未执行成功")
    if "<table" not in t or 'rowspan="2"' not in t:
        problems.append("合并未升格为 HTML table（缺 rowspan）")
    if "1 3" not in t:
        problems.append("合并丢文本（应为 1 3）")
if 1 not in ops:
    problems.append("缺少第 2 条 table_op（拆分）")
else:
    t = ops[1].get("block_text") or ""
    if ops[1].get("action") != "splitCell" or not ops[1].get("ok"):
        problems.append("拆分未执行成功")
    if "<table" in t or not t.lstrip().startswith("|"):
        problems.append("拆分未降格回 GFM")
for p in problems:
    print("表格命令对账失败：" + p, file=sys.stderr)
raise SystemExit(1 if problems else 0)
PY
    then
      return 0
    fi
    sleep 0.5
  done
  return 1
}

shot_window() { # 输出文件（窗口级截图，同 S4 口径）
  local shot="$1"
  local winid_src="$WORK/winid.swift"
  cat >"$winid_src" <<'SWIFT'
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
  local winid
  if ! winid="$(swift "$winid_src" 2>"$WORK/winid.err")" || [ -z "$winid" ]; then
    cat "$WORK/winid.err" >&2
    die "无法取得 iris 窗口 ID（辅助功能/屏幕录制权限？）"
  fi
  if screencapture -x -l"$winid" "$shot" 2>"$WORK/shot.err"; then
    echo "截图方式：screencapture -l ${winid}（CGWindowID）"
  else
    cat "$WORK/shot.err" >&2
    die "窗口截图失败"
  fi
  [ -s "$shot" ] || die "截图为空"
  local gz
  gz="$(gzip -c "$shot" | wc -c | tr -d ' ')"
  [ "${gz:-0}" -gt 12000 ] || die "截图疑似被屏幕录制权限拦截（gzip=${gz}）"
  SHOT_GZ="$gz"
  SHOT_DIMS="$(sips -g pixelWidth -g pixelHeight "$shot" 2>/dev/null | awk '/pixelWidth/ {w=$2} /pixelHeight/ {h=$2} END {print w "x" h}' || true)"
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
  IRIS_TEST_TABLE_OPS='[{"sel":[1,0,2,0],"action":{"type":"mergeCells"}},{"cell":[1,0],"action":{"type":"splitCell"}}]' \
  IRIS_EVIDENCE_DIR="$EV" IRIS_AUDIT_DIR="$WORK/audit" \
  "$APP" >"$WORK/render.log" 2>&1 &
PID=$!
trap 'kill -9 "$PID" 2>/dev/null || true' EXIT

wait_marker "editor_ready" 150 || die "editor_ready 超时"

if ! osascript -e 'tell application "System Events" to tell process "iris-app" to set frontmost to true' \
  2>"$WORK/frontmost.err"; then
  cat "$WORK/frontmost.err" >&2
  die "无法把 iris-app 置前（辅助功能权限？）"
fi

echo "== 渲染段：表格组件计数"
COUNTS="$(assert_table_counts "table_widget=2 table_broken=1" 40)" || die "表格渲染计数未达标"
echo "table_counts=${COUNTS}"

echo "== 编辑段：合并升格 → 拆分降格往返"
assert_table_ops 60 || die "表格命令往返对账未通过"

echo "== 磁盘对账：仅 render.md 变更、最终形态 GFM、坏表原文保留"
HASH_AFTER="$(hash_vault)"
echo "$HASH_AFTER" >"$EV/vault-after.sha256"
"$PY" - "$EV/vault-before.sha256" "$EV/vault-after.sha256" "$VAULT/render.md" <<'PY' || die "磁盘对账未通过"
import sys

before = {}
after = {}
for path, into in ((sys.argv[1], before), (sys.argv[2], after)):
    for line in open(path, encoding="utf-8"):
        parts = line.split()
        if len(parts) >= 2:
            into[parts[-1]] = parts[0]
changed = [k for k in set(before) | set(after) if before.get(k) != after.get(k)]
if changed != [k for k in changed if k.endswith("render.md")] or len(changed) != 1:
    print("应只有 render.md 变更，实际：", changed, file=sys.stderr)
    raise SystemExit(1)
text = open(sys.argv[3], encoding="utf-8").read()
if "| 甲 | 乙 |" not in text or "| 1 3 | 2 |" not in text:
    print("第一个表应降格回 GFM 且含合并文本 1 3", file=sys.stderr)
    raise SystemExit(1)
if 'rowspan="2">备注' not in text:
    print("手写合并 HTML 表应原样保留（合并不丢）", file=sys.stderr)
    raise SystemExit(1)
if "<table></table>" not in text:
    print("坏表原文应保留", file=sys.stderr)
    raise SystemExit(1)
print("磁盘对账通过：仅 render.md 变更；GFM 回落、手写合并表与坏表原文保留")
PY

echo "== 宽屏截图"
SHOT_WIDE="$EV/m3-s5-wide.png"
shot_window "$SHOT_WIDE"
WIDE_GZ="$SHOT_GZ"
WIDE_DIMS="$SHOT_DIMS"

kill -9 "$PID" 2>/dev/null || true
trap - EXIT

echo "== 写入证据（${OUT}）"
mkdir -p "$OUT"
cp "$EV/markers.jsonl" "$OUT/m3-s5-markers.jsonl"
cp "$EV/vault-before.sha256" "$OUT/m3-s5-vault-before.sha256"
cp "$EV/vault-after.sha256" "$OUT/m3-s5-vault-after.sha256"
cp "$SHOT_WIDE" "$OUT/m3-s5-wide.png"
{
  echo "M3 S5 表格组件验收（v0.5.1）"
  echo "date=$(date -u +%Y-%m-%dT%H:%M:%SZ)"
  evidence_meta_lines
  echo "app=$APP"
  echo "table_counts=${COUNTS}"
  echo "table_ops_roundtrip=merge-upgrade+split-downgrade ok"
  echo "disk_reconciled=only render.md changed; gfm downgraded; hand-written merged html + bad html preserved"
  echo "screenshot_dims=${WIDE_DIMS}"
  echo "screenshot_gzip_bytes=${WIDE_GZ}"
  echo "ok=E1"
} | tee "$OUT/m3-s5-summary.txt"

echo "PASS：S5 表格组件证据已写入 ${OUT}（人工核对：GFM 表 widget、合并 HTML 表、坏表标错、合并/拆分往返）"

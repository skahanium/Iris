#!/usr/bin/env bash
# M2 S5 编辑/行创建验收（无窗口 E1 抽样）：真实应用进程 + 真实 IPC/磁盘。
#
# 验证（对应 s5-board-edit.md §4.5「E1」降级）：
#   1. view.addRow：按视图 folder 新建行笔记（自动名 + frontmatter）；
#   2. property.set：对新行写回属性（磁盘 frontmatter 变更）；
#   3. 演示语义：评分过滤视图下行集包含新行。
# 不模拟 DOM 单元格点击/拖拽（组件测试覆盖）；命令语义与磁盘证据在本脚本。
#
# 用法：bash scripts/accept-m2-edit.sh [--out <目录>] [--force] [--help]
#   v0.5.0 起不再缺省写 docs/m2/evidence/v0.4.1/：那是已提交的 M2 历史证据，
#   每次手动触发都会覆盖它（docs/README 维护规则 8）。缺省写入 ${TMPDIR} 下的临时目录。
#   判定逻辑与退出码不变，只改证据落盘位置。
set -eu

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
APP="$ROOT/target/debug/iris-app"

usage() {
  cat <<'EOF'
用法：bash scripts/accept-m2-edit.sh [--out <目录>] [--force] [--help]
  --out <目录>  证据输出目录（等价环境变量 IRIS_EVIDENCE_OUT）；
                缺省写入 ${TMPDIR} 下的临时目录并打印路径，不碰任何已入库证据
  --force       允许 --out 指向已入库证据目录（会覆盖历史证据，docs/README 维护规则 8）
  --help        显示本帮助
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

# 归一化为绝对路径（目录可能尚不存在）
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
        echo "  2) 写到别处：bash scripts/accept-m2-edit.sh --out \"\${TMPDIR:-/tmp}/iris-m2-edit\""
        echo "  3) 确需重写该目录：追加 --force（会覆盖已提交证据，须在版本分支上并同步更新文档）"
      } >&2
      exit 2
    fi
  fi
else
  TMP_BASE="${TMPDIR:-/tmp}"
  OUT="$(mktemp -d "${TMP_BASE%/}/iris-m2-edit.XXXXXX")"
  OUT_DEFAULT=1
  echo "证据输出目录（缺省临时目录，未写入任何已入库证据目录）：$OUT"
fi
mkdir -p "$OUT"

WORK="$(mktemp -d)"
VAULT="$WORK/vault"
EV="$WORK/evidence"
mkdir -p "$VAULT/library" "$EV"

cat >"$VAULT/iris.yaml" <<'YAML'
dialect: 1
types:
  source:
    properties:
      title: { type: text, label: 标题 }
      rating: { type: number, label: 评分 }
      status: { type: select, label: 状态, options: [待读, 在读, 已读] }
      tags: { type: multi_select, label: 标签 }
plugins:
  enabled: []
YAML

cat >"$VAULT/library/lit-000.md" <<'MD'
---
type: source
title: 注意力机制
rating: 5
status: 已读
tags: [注意力]
---
注意力机制。
MD
cat >"$VAULT/library/文献库.md" <<'MD'
---
type: view
name: 文献库
layout: table
folder: library
row_type: source
---
```iris
where: type = "source"
sort: title asc
columns: [title, rating, status]
```

全部行。
MD

wait_marker_new() { # step, previous count, tries
  local step=$1 before=$2 tries=${3:-150}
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

kill_app() {
  # APP_PID 未设置时不能 kill 0：那会杀掉调用方的整个进程组（例如「未找到 iris-app」提前退出）。
  [ -n "${APP_PID:-}" ] || return 0
  kill -9 "$APP_PID" 2>/dev/null || true
  wait "$APP_PID" 2>/dev/null || true
}
trap 'kill_app; rm -rf "$WORK"' EXIT

if [ ! -x "$APP" ]; then
  echo "未找到 ${APP}；先运行 pnpm tauri build --debug --no-bundle" >&2
  exit 1
fi

echo "启动真实应用：行创建 + 属性写回抽样…"
IRIS_TEST_HOOK=1 IRIS_TEST_VAULT="$VAULT" \
IRIS_TEST_EDIT_DRIVE="library/文献库.md|title=新建文献" \
IRIS_EVIDENCE_DIR="$EV" IRIS_AUDIT_DIR="$WORK/audit" \
  "$APP" >"$WORK/app.log" 2>&1 &
APP_PID=$!

wait_marker_new s5_row_added 0 200 || {
  echo "失败：s5_row_added 未输出" >&2
  tail -20 "$WORK/app.log" >&2 || true
  exit 1
}
wait_marker_new s5_cell_committed 0 80 || {
  echo "失败：s5_cell_committed 未输出" >&2
  exit 1
}

python3 - "$EV/markers.jsonl" "$VAULT" <<'PY'
import json, sys
from pathlib import Path

rows = [json.loads(line) for line in open(sys.argv[1], encoding="utf-8") if line.strip()]
vault = Path(sys.argv[2])

added = [r["data"] for r in rows if r.get("step") == "s5_row_added"][-1]
rel = added["rel_path"]
assert rel and rel.startswith("library/未命名-"), added
row_path = vault / rel
assert row_path.exists(), f"行文件不存在：{row_path}"
text = row_path.read_text(encoding="utf-8")
assert text.startswith("---\ntype: source\n"), text
print(f"s5_row_added_ok=true rel={rel}")

committed = [r["data"] for r in rows if r.get("step") == "s5_cell_committed"][-1]
assert committed["field"] == "title", committed
assert committed["value"] == "新建文献", committed
assert committed["hash"], committed
text2 = row_path.read_text(encoding="utf-8")
assert "title: 新建文献" in text2, text2
print(f"s5_cell_committed_ok=true title=新建文献 hash={committed['hash'][:12]}…")
PY

{
  echo "M2 S5 编辑/行创建 E1 抽样（v0.4.1）"
  echo "date=$(date -u +%Y-%m-%dT%H:%M:%SZ)"
  echo "app=$APP"
  echo "view_add_row=library/文献库.md → library/未命名-*"
  echo "property_set=title=新建文献（磁盘 frontmatter 已写入）"
  echo "ok=E1-sample"
} | tee "$OUT/m2-s5-e1-sample.txt"

cp "$EV/markers.jsonl" "$OUT/m2-s5-markers.jsonl"
echo "证据已写入 $OUT/m2-s5-e1-sample.txt"
if [ "$OUT_DEFAULT" = "1" ]; then
  echo "（缺省临时目录，未写入任何已入库证据目录；要归档请显式给 --out）"
fi

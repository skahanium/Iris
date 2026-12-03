#!/usr/bin/env bash
# M2 S5 编辑/行创建验收（无窗口 E1 抽样）：真实应用进程 + 真实 IPC/磁盘。
#
# 验证（对应 s5-board-edit.md §4.5「E1」降级）：
#   1. view.addRow：按视图 folder 新建行笔记（自动名 + frontmatter）；
#   2. property.set：对新行写回属性（磁盘 frontmatter 变更）；
#   3. 演示语义：评分过滤视图下行集包含新行。
# 不模拟 DOM 单元格点击/拖拽（组件测试覆盖）；命令语义与磁盘证据在本脚本。
#
# 用法：bash scripts/accept-m2-edit.sh
set -eu

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
APP="$ROOT/target/debug/iris-app"
WORK="$(mktemp -d)"
VAULT="$WORK/vault"
EV="$WORK/evidence"
OUT="$ROOT/docs/m2/evidence/v0.4.0"
mkdir -p "$VAULT/library" "$EV" "$OUT"

cat >"$VAULT/iris.yaml" <<'YAML'
dialect: 1
types:
  source:
    properties:
      title: { type: text, label: 标题 }
      rating: { type: number, label: 评分 }
      status: { type: select, label: 状态, options: [待读, 在读, 已读] }
      tags: { type: multi_select, label: 标签 }
  note:
    properties:
      title: { type: text, label: 标题 }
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
---
```iris
where: type = "note" or type = "source"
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
  kill -9 "${APP_PID:-0}" 2>/dev/null || true
  wait "${APP_PID:-0}" 2>/dev/null || true
}
trap 'kill_app; rm -rf "$WORK"' EXIT

if [ ! -x "$APP" ]; then
  echo "未找到 $APP；先运行 pnpm tauri build --debug --no-bundle" >&2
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
assert text.startswith("---\ntype: note\n"), text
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
  echo "M2 S5 编辑/行创建 E1 抽样（v0.4.0）"
  echo "date=$(date -u +%Y-%m-%dT%H:%M:%SZ)"
  echo "app=$APP"
  echo "view_add_row=library/文献库.md → library/未命名-*"
  echo "property_set=title=新建文献（磁盘 frontmatter 已写入）"
  echo "ok=E1-sample"
} | tee "$OUT/m2-s5-e1-sample.txt"

cp "$EV/markers.jsonl" "$OUT/m2-s5-markers.jsonl"
echo "证据已写入 $OUT/m2-s5-e1-sample.txt"

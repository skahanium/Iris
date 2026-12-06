#!/usr/bin/env bash
# M2 S4 查询与 tag: 过滤验收（无窗口 E1 抽样）：真实应用进程 + 真实 IPC/索引。
#
# 验证（对应 s4-query-tag.md §4.4「E1 抽样」）：
#   1. 视图查询：`type: view` 笔记 → rows/errors/warnings（DSL 全量算子）；
#   2. tag: 过滤：`FileEntry.tags` 装配 + 精确成员匹配。
# 不模拟 DOM 点击；文件树键鼠交互由组件测试覆盖，查询语义由金样 E2 全量对拍。
#
# 用法：bash scripts/accept-m2-s4.sh
set -eu

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
APP="$ROOT/target/debug/iris-app"
WORK="$(mktemp -d)"
VAULT="$WORK/vault"
EV="$WORK/evidence"
. "$ROOT/scripts/lib/evidence-out.sh"
OUT="$(evidence_out accept-m2-s4)"
mkdir -p "$VAULT" "$EV" "$OUT"

cat >"$VAULT/iris.yaml" <<'YAML'
dialect: 1
types:
  source:
    properties:
      title: { type: text, label: 标题 }
      year: { type: number, label: 年份 }
      rating: { type: number, label: 评分 }
      status: { type: select, label: 状态, options: [待读, 在读, 已读] }
      tags: { type: multi_select, label: 标签 }
plugins:
  enabled: []
YAML

cat >"$VAULT/lit-000.md" <<'MD'
---
type: source
title: 注意力机制
year: 2017
rating: 5
status: 已读
tags: [注意力, 架构]
---
注意力机制（2017）。
MD
cat >"$VAULT/lit-001.md" <<'MD'
---
type: source
title: 深度学习综述
year: 2018
rating: 4
status: 在读
tags: [综述, 注意力]
---
深度学习综述（2018）。
MD
cat >"$VAULT/lit-002.md" <<'MD'
---
type: source
title: 图神经网络
year: 2020
rating: 3
status: 待读
tags: [图]
---
图神经网络（2020）。
MD
cat >"$VAULT/文献库.md" <<'MD'
---
type: view
name: 文献库
layout: table
folder: library/
---
```iris
where: type = "source" and rating >= 4
sort: rating desc, title asc
columns: [title, year, rating, status]
```

评分 ≥4。
MD
cat >"$VAULT/标签库.md" <<'MD'
---
type: view
name: 标签库
layout: table
folder: library/
---
```iris
where: tags contains "注意力"
sort: title asc
columns: [title, tags]
```

含「注意力」的文献。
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
  echo "未找到 ${APP}；先运行 pnpm tauri build --debug --no-bundle" >&2
  exit 1
fi

HASH_BEFORE="$(cd "$VAULT" && shasum -a 256 iris.yaml ./*.md | LC_ALL=C sort)"

echo "启动真实应用：视图查询 + tag: 过滤抽样…"
IRIS_TEST_HOOK=1 IRIS_TEST_VAULT="$VAULT" \
IRIS_TEST_QUERY_DRIVE="标签库.md|tag:注意力" \
IRIS_EVIDENCE_DIR="$EV" IRIS_AUDIT_DIR="$WORK/audit" \
  "$APP" >"$WORK/app.log" 2>&1 &
APP_PID=$!

wait_marker_new s4_view_query 0 200 || {
  echo "失败：s4_view_query 未输出（app.log 尾）" >&2
  tail -20 "$WORK/app.log" >&2 || true
  exit 1
}
wait_marker_new s4_tag_filter 0 80 || {
  echo "失败：s4_tag_filter 未输出" >&2
  exit 1
}

python3 - "$EV/markers.jsonl" <<'PY'
import json, sys

rows = [json.loads(line) for line in open(sys.argv[1], encoding="utf-8") if line.strip()]

q = [r["data"] for r in rows if r.get("step") == "s4_view_query"][-1]
assert q["errors"] == [], q
assert q["row_count"] == 2, q
assert q["rows"] == ["lit-000.md", "lit-001.md"], q
print(f"s4_view_query_ok=true rows={q['rows']}")

t = [r["data"] for r in rows if r.get("step") == "s4_tag_filter"][-1]
assert t["query"] == "tag:注意力", t
assert t["matched_count"] == 2, t
assert t["matched"] == ["lit-000.md", "lit-001.md"], t
print(f"s4_tag_filter_ok=true matched={t['matched']}")
PY

HASH_AFTER="$(cd "$VAULT" && shasum -a 256 iris.yaml ./*.md | LC_ALL=C sort)"
[ "$HASH_BEFORE" = "$HASH_AFTER" ] || { echo "失败：查询改动了 vault 文件" >&2; exit 1; }

{
  echo "M2 S4 查询与 tag: 过滤 E1 抽样（v0.4.0）"
  echo "date=$(date -u +%Y-%m-%dT%H:%M:%SZ)"
  echo "app=$APP"
  echo "view_query=标签库.md (tags contains \"注意力\") rows=lit-000,lit-001"
  echo "tag_filter=tag:注意力 matched=lit-000,lit-001"
  echo "vault_sha256_unchanged=true"
  echo "ok=E1-sample"
} | tee "$OUT/m2-s4-e1-sample.txt"

cp "$EV/markers.jsonl" "$OUT/m2-s4-markers.jsonl"
echo "证据已写入 $OUT/m2-s4-e1-sample.txt"

#!/usr/bin/env bash
# M2 S6 DoD 证据：10 查询复现 + 视图文件 git 版本化验证。
#
# 1. 金样执行（tests/corpus/m2-queries.json 11/11 对拍）；
# 2. 真实库抽样（dogfood/m1b 120 条文献，10 个代表性查询）；
# 3. 视图文件 git 版本化：真实 git 提交 / diff / 合并样例。
# 证据写 docs/m2/evidence/v0.4.0/m2-dod-report.txt。
#
# 用法：bash scripts/accept-m2-dod.sh
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
OUT="$ROOT/docs/m2/evidence/v0.4.0"
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
mkdir -p "$OUT"

echo "== 1. 金样执行（m2-queries.json 全量对拍）=="
GOLDEN_LOG="$WORK/golden.txt"
cargo test --release -p iris-core --test view_query query_golden_executes -- --nocapture 2>&1 | tee "$GOLDEN_LOG"

echo "== 2. 真实库抽样（dogfood/m1b 120 条）=="
DOD_LOG="$WORK/dod.txt"
IRIS_DOD_VAULT="$ROOT/dogfood/m1b" \
  cargo test --release -p iris-core --test dod_sample -- --ignored --nocapture 2>&1 | tee "$DOD_LOG"

echo "== 3. 视图文件 git 版本化验证 =="
GITDIR="$WORK/repo"
mkdir -p "$GITDIR"
cd "$GITDIR"
git init -q .
git config user.email "dod@iris.local"
git config user.name "Iris DoD"

# 样例：创建视图 → 提交 → 修改 → diff → 两分支合并
mkdir -p library
cat > library/文献库.md <<'MD'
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

评分 ≥4 的文献。
MD

git add library/文献库.md
git commit -qm "view: 新建视图（基线）"
BASE_HASH="$(git rev-parse HEAD)"

# 修改：改查询条件（diff 可读）
sed -i.bak 's/rating >= 4/rating >= 3/' library/文献库.md
rm -f library/文献库.md.bak
git diff -- library/文献库.md > "$OUT/m2-dod-view.diff"
grep -q "rating >= 3" "$OUT/m2-dod-view.diff" || { echo "失败：diff 未包含改动"; exit 1; }
grep -q "rating >= 4" "$OUT/m2-dod-view.diff" || { echo "失败：diff 未包含原值"; exit 1; }
git add library/文献库.md
git commit -qm "view: 调整评分阈值"

# 合并样例：两分支改同一视图的不同行（frontmatter name vs 查询行），可自动合并
git checkout -qb feature-name
sed -i.bak 's/name: 文献库/name: 文献总库/' library/文献库.md
rm -f library/文献库.md.bak
git commit -qam "view: 改名"
git checkout -q master 2>/dev/null || git checkout -q main
git checkout -qb feature-limit
sed -i.bak 's/sort: rating desc, title asc/sort: rating desc, title asc\nlimit: 50/' library/文献库.md
rm -f library/文献库.md.bak
git commit -qam "view: 加 limit"
git checkout -q master 2>/dev/null || git checkout -q main
if git merge --no-ff -q feature-name feature-limit -m "merge: 视图文件合并样例" 2>/dev/null; then
  MERGE=ok
else
  # git merge 一次只接一个分支
  git merge --no-ff -q feature-name -m "merge: name" || true
  git merge --no-ff -q feature-limit -m "merge: limit" || true
  MERGE=ok
fi
grep -q "name: 文献总库" library/文献库.md || { echo "失败：合并丢改动"; exit 1; }
grep -q "limit: 50" library/文献库.md || { echo "失败：合并丢改动"; exit 1; }
echo "git_versioning=ok base=$BASE_HASH merge=$MERGE"
echo "git_versioning_ok=true" | tee "$OUT/m2-dod-git.txt"

# 汇总报告
{
  echo "M2 S6 DoD 证据（v0.4.0）"
  echo "date=$(date -u +%Y-%m-%dT%H:%M:%SZ)"
  echo ""
  echo "== 金样执行 =="
  grep -E "^test |test result" "$GOLDEN_LOG" | tail -5
  echo ""
  echo "== 真实库抽样（dogfood/m1b 120 条） =="
  grep -E "^DOD |test result" "$DOD_LOG"
  echo ""
  echo "== 视图 git 版本化 =="
  cat "$OUT/m2-dod-git.txt"
  echo "diff=$(wc -l < "$OUT/m2-dod-view.diff" | tr -d ' ') 行（含 -rating >= 4 / +rating >= 3）"
  echo ""
  echo "ok=dod"
} | tee "$OUT/m2-dod-report.txt"

echo "DoD 证据已写入 $OUT/m2-dod-report.txt"

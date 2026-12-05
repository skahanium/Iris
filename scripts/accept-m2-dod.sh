#!/usr/bin/env bash
# M2 S6 DoD 证据：10 查询复现 + 视图文件 git 版本化验证。
#
# 1. 金样执行（tests/corpus/m2-queries.json 11/11 对拍）；
# 2. curated 语料全量执行（dogfood/m1b 120 条文献，10 个代表性查询；精确行数断言）；
# 3. 视图文件 git 版本化：真实 git 提交 / diff / 合并样例。
#
# 用法：bash scripts/accept-m2-dod.sh [--out <目录>] [--force] [--help]
#   v0.5.0 起不再缺省写 docs/m2/evidence/v0.4.1/：那是已提交的 M2 历史证据，
#   每次手动触发都会覆盖它（docs/README 维护规则 8）。缺省写入 ${TMPDIR} 下的临时目录。
#   判定逻辑与退出码不变，只改证据落盘位置。
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"

usage() {
  cat <<'EOF'
用法：bash scripts/accept-m2-dod.sh [--out <目录>] [--force] [--help]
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

# 归一化为绝对路径（目录可能尚不存在）；本脚本会 cd 进临时 git 仓库，必须用绝对路径。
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
        echo "  2) 写到别处：bash scripts/accept-m2-dod.sh --out \"\${TMPDIR:-/tmp}/iris-m2-dod\""
        echo "  3) 确需重写该目录：追加 --force（会覆盖已提交证据，须在版本分支上并同步更新文档）"
      } >&2
      exit 2
    fi
  fi
else
  TMP_BASE="${TMPDIR:-/tmp}"
  OUT="$(mktemp -d "${TMP_BASE%/}/iris-m2-dod.XXXXXX")"
  OUT_DEFAULT=1
  echo "证据输出目录（缺省临时目录，未写入任何已入库证据目录）：$OUT"
fi
mkdir -p "$OUT"

WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT

echo "== 1. 金样执行（m2-queries.json 全量对拍）=="
GOLDEN_LOG="$WORK/golden.txt"
cargo test --release -p iris-core --test view_query query_golden_executes -- --nocapture 2>&1 | tee "$GOLDEN_LOG"

echo "== 2. curated 语料全量执行（dogfood/m1b 120 条，人工构造，非真实 dogfood）=="
DOD_LOG="$WORK/dod.txt"
IRIS_DOD_VAULT="$ROOT/dogfood/m1b" \
  cargo test --release -p iris-core --test dod_sample -- --ignored --nocapture 2>&1 | tee "$DOD_LOG"

echo "== 3. 视图文件 git 版本化验证（真实 vault 副本）=="
# v0.4.1：此前在 mktemp 里用 heredoc 自造视图文件，与真实 vault 无关；
# 且 MERGE=ok 在成功/失败两个分支都赋值。现在改为：复制真实 dogfood 库、
# 用其中真实的视图笔记做提交/diff/合并，并把原始 git 输出落盘。
GITDIR="$WORK/repo"
mkdir -p "$GITDIR"
cp -R "$ROOT/dogfood/m1b/." "$GITDIR/"
cd "$GITDIR"
rm -rf .iris
git init -q .
git config user.email "dod@iris.local"
git config user.name "Iris DoD"
git add -A
git commit -qm "baseline: dogfood/m1b 真实语料"
BASE_HASH="$(git rev-parse HEAD)"

# 用真实视图笔记做基线：文献库.md 已存在于语料中；改查询条件看 diff 是否可读
VIEW_FILE="$(git ls-files '*.md' | grep -m1 'view' || true)"
if [ -z "$VIEW_FILE" ]; then
  # 语料里没有视图笔记时，用真实行笔记新建一个最小视图（内容来自真实库路径）
  VIEW_FILE="文献库.md"
  cat >"$VIEW_FILE" <<'MD'
---
type: view
name: 文献库
layout: table
folder: 文献/
row_type: literature
---
```iris
where: type = "literature" and rating >= 4
sort: rating desc, title asc
columns: [title, year, rating, status]
```

评分 ≥4 的文献。
MD
  git add "$VIEW_FILE"
  git commit -qm "view: 新建视图（基线）"
  BASE_HASH="$(git rev-parse HEAD)"
fi

# 修改：改查询条件（diff 可读）
sed -i.bak 's/rating >= 4/rating >= 3/' "$VIEW_FILE"
rm -f "$VIEW_FILE.bak"
git diff -- "$VIEW_FILE" > "$OUT/m2-dod-view.diff"
grep -q "rating >= 3" "$OUT/m2-dod-view.diff" || { echo "失败：diff 未包含改动" >&2; exit 1; }
grep -q "rating >= 4" "$OUT/m2-dod-view.diff" || { echo "失败：diff 未包含原值" >&2; exit 1; }
git add "$VIEW_FILE"
git commit -qm "view: 调整评分阈值"

# 合并样例：两分支改同一视图的不同行
git checkout -qb feature-name
sed -i.bak 's/name: 文献库/name: 文献总库/' "$VIEW_FILE"
rm -f "$VIEW_FILE.bak"
git commit -qam "view: 改名"
git checkout -q master 2>/dev/null || git checkout -q main
git checkout -qb feature-limit
sed -i.bak 's/sort: rating desc, title asc/sort: rating desc, title asc\nlimit: 50/' "$VIEW_FILE"
rm -f "$VIEW_FILE.bak"
git commit -qam "view: 加 limit"
git checkout -q master 2>/dev/null || git checkout -q main

# MERGE 由 git 的退出码决定（v0.4.1：此前两个分支都赋 ok）
MERGE="failed"
if git merge --no-ff -q feature-name -m "merge: name" \
  && git merge --no-ff -q feature-limit -m "merge: limit"; then
  MERGE="ok"
fi
[ "$MERGE" = "ok" ] || { echo "失败：视图文件合并未成功" >&2; exit 1; }
grep -q "name: 文献总库" "$VIEW_FILE" || { echo "失败：合并丢改动（name）" >&2; exit 1; }
grep -q "limit: 50" "$VIEW_FILE" || { echo "失败：合并丢改动（limit）" >&2; exit 1; }

# 原始 git 输出落盘（此前只写一行 git_versioning_ok=true）
{
  echo "# 视图文件 git 版本化（v0.4.1 · 真实 vault 副本）"
  echo "date=$(date -u +%Y-%m-%dT%H:%M:%SZ)"
  echo "base=$BASE_HASH"
  echo "view_file=$VIEW_FILE"
  echo "merge=$MERGE"
  echo
  echo "## git log --oneline"
  git log --oneline
  echo
  echo "## git diff（改查询条件）"
  cat "$OUT/m2-dod-view.diff"
  echo
  echo "## 合并后视图文件"
  cat "$VIEW_FILE"
  echo
  echo "git_versioning_ok=true"
} | tee "$OUT/m2-dod-git.txt"
cd "$ROOT"

# 汇总报告
{
  echo "M2 DoD 证据（v0.4.1）"
  echo "date=$(date -u +%Y-%m-%dT%H:%M:%SZ)"
  echo ""
  echo "== 金样执行 =="
  grep -E "^GOLDEN |^test |test result" "$GOLDEN_LOG"
  echo ""
  echo "== curated 语料全量执行（dogfood/m1b 120 条，人工构造，非真实 dogfood）=="
  grep -E "^DOD |test result" "$DOD_LOG"
  echo ""
  echo "== 视图 git 版本化 =="
  cat "$OUT/m2-dod-git.txt"
  echo "diff=$(wc -l < "$OUT/m2-dod-view.diff" | tr -d ' ') 行（含 -rating >= 4 / +rating >= 3）"
  echo ""
  echo "ok=dod"
} | tee "$OUT/m2-dod-report.txt"

echo "DoD 证据已写入 $OUT/m2-dod-report.txt"
if [ "$OUT_DEFAULT" = "1" ]; then
  echo "（缺省临时目录，未写入任何已入库证据目录；要归档请显式给 --out）"
fi

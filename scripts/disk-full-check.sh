#!/usr/bin/env bash
# 磁盘满（模拟小卷）一次性检查（S5 §4.3 行 2）。
# 8MB HFS+ 小卷：先写小文件成功，再写 16MB → 必须失败、原文件不变、临时文件清理。
# 受限环境 hdiutil 挂载可能失败——失败时如实记录跳过原因。
# 用法：bash scripts/disk-full-check.sh [--require-disk-full] [--out <目录>] [--force] [--help]
#   v0.5.0 起不再缺省写 docs/m1a/evidence/v0.2.3/：那是已提交的 M1a 历史证据，
#   每次手动触发都会覆盖它（docs/README 维护规则 8）。缺省写入 ${TMPDIR} 下的临时目录。
#   判定与退出码不变：SKIP 仍 exit 77（--require-disk-full 时 exit 1）。
set -eu

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
BIN="$ROOT/target/debug/examples/write_loop"

usage() {
  cat <<'EOF'
用法：bash scripts/disk-full-check.sh [--require-disk-full] [--out <目录>] [--force] [--help]
  --require-disk-full  环境不支持 hdiutil 时视为失败（exit 1）；缺省 SKIP 并 exit 77
  --out <目录>         证据输出目录（等价环境变量 IRIS_EVIDENCE_OUT）；
                       缺省写入 ${TMPDIR} 下的临时目录并打印路径，不碰任何已入库证据
  --force              允许 --out 指向已入库证据目录（会覆盖历史证据，docs/README 维护规则 8）
  --help               显示本帮助
退出码：0 通过；非 0 为内层检查失败；77 = SKIP（环境不支持 hdiutil）
EOF
}

REQUIRE=0
FORCE=0
OUT="${IRIS_EVIDENCE_OUT:-}"
while [ $# -gt 0 ]; do
  case "$1" in
    --require-disk-full) REQUIRE=1 ;;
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
        echo "  2) 写到别处：bash scripts/disk-full-check.sh --out \"\${TMPDIR:-/tmp}/iris-disk-full\""
        echo "  3) 确需重写该目录：追加 --force（会覆盖已提交证据，须在版本分支上并同步更新文档）"
      } >&2
      exit 2
    fi
  fi
else
  TMP_BASE="${TMPDIR:-/tmp}"
  OUT="$(mktemp -d "${TMP_BASE%/}/iris-disk-full.XXXXXX")"
  OUT_DEFAULT=1
  echo "证据输出目录（缺省临时目录，未写入任何已入库证据目录）：$OUT"
fi
mkdir -p "$OUT"

[ -x "$BIN" ] || cargo build -q -p iris-core --example write_loop --manifest-path "$ROOT/Cargo.toml"

skip() {
  echo "SKIP：$1" >&2
  printf 'S5 磁盘满检查\nstatus=SKIP\nreason=%s\ndate=%s\n' "$1" "$(date -u +%Y-%m-%dT%H:%M:%SZ)" \
    >"$OUT/m1a-disk-full.txt"
  echo "证据：${OUT}/m1a-disk-full.txt"
  if [ "$OUT_DEFAULT" = "1" ]; then
    echo "（缺省临时目录，未写入任何已入库证据目录；要归档请显式给 --out）"
  fi
  if [ "$REQUIRE" = "1" ]; then
    exit 1
  fi
  exit 77
}

TMP="$(mktemp -d)"
trap 'hdiutil detach "$TMP/vol" 2>/dev/null || true; rm -rf "$TMP"' EXIT
mkdir -p "$TMP/vol"

echo "创建 8MB 小卷…"
if ! hdiutil create -size 8m -fs HFS+ -volname irissmall "$TMP/small.dmg" >/dev/null 2>&1; then
  skip "hdiutil 创建被环境禁止；发布门要求可挂载小卷的 macOS VM"
fi
echo "挂载…"
if ! hdiutil attach -nobrowse -mountpoint "$TMP/vol" "$TMP/small.dmg" >/dev/null 2>&1; then
  skip "hdiutil 挂载失败（环境受限）"
fi

set +e
# v0.11.4：inner 脚本在 v0.11.0 的 C24 归档中移入 scripts/archive/，而这里仍指向
# scripts/ —— nightly.yml 以 --require-disk-full 调用本脚本，RC=127 → 写 status=FAIL
# → 每晚必红（这道是 S0 数据真相级别的检查）。scripts/archive/README.md 声称归档的是
# 「无自动化调用方」的脚本，disk-full-inner.sh 有调用方。
"$ROOT/scripts/archive/disk-full-inner.sh" "$TMP/vol"
RC=$?
set -e
hdiutil detach "$TMP/vol" >/dev/null 2>&1 || true
if [ "$RC" = "0" ]; then
  cat >"$OUT/m1a-disk-full.txt" <<EOF
S5 磁盘满检查（8MB HFS+ 小卷）
status=PASS
小写入成功 → 16MB 写入失败 → 原文件 hash 不变 → 临时文件清理
date=$(date -u +%Y-%m-%dT%H:%M:%SZ)
ok=true
EOF
else
  printf 'S5 磁盘满检查\nstatus=FAIL\nrc=%s\ndate=%s\nok=false\n' "$RC" \
    "$(date -u +%Y-%m-%dT%H:%M:%SZ)" >"$OUT/m1a-disk-full.txt"
fi
echo "证据：${OUT}/m1a-disk-full.txt"
if [ "$OUT_DEFAULT" = "1" ]; then
  echo "（缺省临时目录，未写入任何已入库证据目录；要归档请显式给 --out）"
fi
exit $RC

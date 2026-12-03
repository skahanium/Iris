#!/usr/bin/env bash
# 文档相对链接门禁（v0.4.1）。
#
# v0.4.0 的 docs/m2/archive/*.md 是 git mv 裸搬（零内容改动），头部 18 处相对链接
# 全部断裂（../spec.md 实际指向 docs/m2/），而验收矩阵 S6-5「文档同步 … 归档」标 PASS。
# 本脚本扫 docs/**/*.md 与根 README/AGENTS 的相对链接，断链即失败。
#
# 排除：
# - 围栏代码块与行内代码内的链接（那是语法示例，不是导航）
# - docs/*/evidence/** 与 dogfood/**（证据快照里是 vault 笔记原文，不是文档导航）
# - 外部 URL、纯锚点、<...> 占位
#
# 用法：bash scripts/check-doc-links.sh [--self-test]
set -eu

ROOT="$(cd "$(dirname "$0")/.." && pwd)"

check_dir() {
  local dir="$1"
  local violations=0
  while IFS= read -r f; do
    [ -z "$f" ] && continue
    local hits
    hits="$(python3 - "$f" <<'PY'
import re, sys, pathlib

path = pathlib.Path(sys.argv[1])
fence = re.compile(r"^```")
inline = re.compile(r"`[^`]*`")
link = re.compile(r"\]\(([^)#][^)]*)\)")

inside = False
bad = []
for i, line in enumerate(path.read_text(encoding="utf-8").split("\n"), 1):
    if fence.match(line.strip()):
        inside = not inside
        continue
    if inside:
        continue
    stripped = inline.sub("", line)
    for target in link.findall(stripped):
        if target.startswith(("http://", "https://", "mailto:", "#", "<")):
            continue
        t = target.split("#")[0]
        if not t:
            continue
        if not (path.parent / t).exists():
            bad.append(f"{i}: {target}")
for b in bad:
    print(b)
PY
)"
    if [ -n "$hits" ]; then
      echo "断链：$f"
      echo "$hits" | sed 's/^/    /'
      violations=$((violations + 1))
    fi
  done < <(
    find "$dir" -type f -name '*.md' \
      ! -path '*/evidence/*' \
      ! -path '*/dogfood/*' \
      | sort
  )
  if [ "$violations" -gt 0 ]; then
    echo "文档链接检查失败：${violations} 个文件有断链（${dir}）" >&2
    return 1
  fi
  echo "文档链接检查通过（${dir}）"
}

self_test() {
  local tmp
  tmp="$(mktemp -d)"
  trap 'rm -rf "$tmp"' EXIT
  mkdir -p "$tmp/ok" "$tmp/bad"
  printf '# t\n\n[ok](ok.md)\n' >"$tmp/ok/a.md"
  printf '# t\n' >"$tmp/ok/ok.md"
  if check_dir "$tmp/ok" >/dev/null 2>&1; then
    echo "自检通过：有效链接放行"
  else
    echo "自检失败：有效链接被拦截" >&2
    exit 1
  fi

  printf '# t\n\n[bad](missing.md)\n' >"$tmp/bad/a.md"
  if check_dir "$tmp/bad" >/dev/null 2>&1; then
    echo "自检失败：断链被放行" >&2
    exit 1
  else
    echo "自检通过：断链被拦截"
  fi

  # 代码围栏与行内代码里的链接示例不应被当作断链
  mkdir -p "$tmp/code"
  printf '# t\n\n```md\n[x](不存在.md)\n```\n\n`[y](也不存在.md)`\n' >"$tmp/code/a.md"
  if check_dir "$tmp/code" >/dev/null 2>&1; then
    echo "自检通过：代码内链接示例放行"
  else
    echo "自检失败：代码内链接示例被误判为断链" >&2
    exit 1
  fi
  trap - EXIT
  echo "文档链接脚本自检全部通过"
}

if [ "${1:-}" = "--self-test" ]; then
  self_test
else
  check_dir "$ROOT/docs"
  # 根级入口文档
  for f in "$ROOT/README.md" "$ROOT/AGENTS.md"; do
    [ -f "$f" ] || continue
    hits="$(python3 - "$f" <<'PY'
import re, sys, pathlib
path = pathlib.Path(sys.argv[1])
fence = re.compile(r"^```")
inline = re.compile(r"`[^`]*`")
link = re.compile(r"\]\(([^)#][^)]*)\)")
inside = False
for i, line in enumerate(path.read_text(encoding="utf-8").split("\n"), 1):
    if fence.match(line.strip()):
        inside = not inside
        continue
    if inside:
        continue
    for target in link.findall(inline.sub("", line)):
        if target.startswith(("http://", "https://", "mailto:", "#", "<")):
            continue
        t = target.split("#")[0]
        if t and not (path.parent / t).exists():
            print(f"{i}: {target}")
PY
)"
    if [ -n "$hits" ]; then
      echo "断链：$f"
      echo "$hits" | sed 's/^/    /'
      exit 1
    fi
  done
  echo "根级文档链接检查通过"
fi

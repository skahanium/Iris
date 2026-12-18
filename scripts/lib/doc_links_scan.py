#!/usr/bin/env python3
"""文档相对链接扫描的 Python 实现（v0.12.20 / WP1）。

从 scripts/check-doc-links.sh 的两个 `PY` heredoc 逐字抽出：它们原先位于
`hits="$(python3 - "$f" <<'PY' … PY)"` 的命令替换内——这是 macOS 系统 bash 3.2
的同一个词法地雷（命令替换内嵌 quoted heredoc）。改为独立文件 + 两个子命令：

    scan-doc    检查 docs/** 下单个文档（check_dir 的逐文件调用）
    scan-entry  检查根入口文档（README.md / AGENTS.md）

契约不变：stdout 逐行输出 `行号: 目标`，无输出表示通过；`sys.argv` 仍为
`[__file__, <待检查文件>]`，所以原扫描逻辑里的 `sys.argv[1]` 照常工作。
"""
from __future__ import annotations

import sys


def scan_doc() -> None:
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


def scan_entry() -> None:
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


SCAN = {
    "scan-doc": scan_doc,
    "scan-entry": scan_entry,
}


def main(argv: list[str]) -> int:
    if not argv or argv[0] not in SCAN:
        names = " | ".join(SCAN)
        print(f"用法：doc_links_scan.py <{names}> <文件>", file=sys.stderr)
        return 2
    scan = SCAN[argv[0]]
    sys.argv = [__file__] + argv[1:]
    scan()
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))

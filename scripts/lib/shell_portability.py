#!/usr/bin/env python3
"""脚本可移植性预检（v0.12.20 / WP1）。

背景：`scripts/check-doc-sync.sh`（自 c698dd8）与 `scripts/check-boundaries.sh`
（自 cc61967）在 macOS 系统 bash 3.2.57 下 `bash -n` 即失败——根因是 **命令替换
`$( … )` 内嵌 quoted heredoc**，heredoc 体里出现字面反引号 / 混合引号时 bash 3.2
的词法器失配（bash 4/5 正常，所以 Windows Git Bash 上跑得过去、入库证据显示「通过」，
而 macOS 基线机与 macos-latest CI 全红）。

本脚本做两件事，任何一件不过即 exit 1：

1. `bash -n` 解析 `scripts/**/*.sh`（用当前 PATH 的 bash；基线机与 CI 都是 3.2）。
2. 词法扫描：**禁止命令替换内出现 heredoc**（`$( … <<'X' … X … )`）。
   这是与 bash 版本无关的静态判据——只靠 `bash -n` 的话，在 bash 5 环境里这条
   回归永远抓不到，而基线机是唯一会跑发布门的机器。

用法：python3 scripts/lib/shell_portability.py [仓库根]
输出：逐条问题行（stdout）+ 汇总行；全绿 exit 0。

判据分两级：
  · `bash -n` 失败 —— **任何**脚本都算失败（这正是本轮回归在基线机上的表现）。
  · 命令替换内 heredoc —— **门禁路径**（`scripts/check-*.sh`、`scripts/gates.sh`、
    `scripts/lib/*.sh`）算失败；其余脚本（accept-* / perf-* / archive/*）只提示，
    因为它们不在 gates 里，而真正的破坏已由 `bash -n` 覆盖。
"""

from __future__ import annotations

import pathlib
import re
import subprocess
import sys

GATE_GLOBS = ("scripts/check-*.sh", "scripts/gates.sh", "scripts/lib/*.sh")

HEREDOC_RE = re.compile(r"<<-?\s*(['\"]?)([A-Za-z_][A-Za-z0-9_]*)\1")
WORD_START = set(" \t\n;|&()")


class Scanner:
    """够用的 shell 词法扫描器：跟踪引号 / 命令替换 / heredoc 区域。

    只求判定「heredoc 开启处是否位于未闭合的命令替换内」，不求完整 POSIX 语义；
    宁可多报（保守）不可漏报——多报时把该处改成独立 .py 文件即可。
    """

    def __init__(self, text: str) -> None:
        self.text = text
        self.i = 0
        self.line = 1
        self.n = len(text)
        # 栈元素：("shell",) / ("dq",) / ("sq",) / ("cmdsub",) / ("bt",)
        self.stack: list[tuple[str, ...]] = [("shell",)]
        self.pending: list[tuple[str, bool, bool, int]] = []  # delim, quoted, strip, line
        self.in_heredoc: tuple[str, bool, bool, int] | None = None
        self.findings: list[tuple[int, str, str]] = []

    # —— 工具 ——
    def top(self) -> str:
        return self.stack[-1][0]

    def in_cmdsub(self) -> bool:
        return any(kind in ("cmdsub", "bt") for kind, *_ in self.stack)

    def advance(self, k: int = 1) -> None:
        for _ in range(k):
            if self.i < self.n and self.text[self.i] == "\n":
                self.line += 1
            self.i += 1

    # —— 主循环 ——
    def run(self) -> list[tuple[int, str, str]]:
        while self.i < self.n:
            c = self.text[self.i]

            if self.in_heredoc is not None:
                delim, _quoted, strip, _open_line = self.in_heredoc
                j = self.text.find("\n", self.i)
                j = self.n if j == -1 else j
                body = self.text[self.i : j]
                if (body.lstrip("\t") if strip else body) == delim:
                    self.in_heredoc = None
                # 空行（i 正指向 \n）时 j == i，必须至少前进 1，否则死循环。
                self.advance(max(1, j - self.i))
                continue

            if c == "\n":
                self.advance()
                if self.pending:
                    self.in_heredoc = self.pending.pop(0)
                continue

            kind = self.top()

            if kind == "sq":
                if c == "'":
                    self.stack.pop()
                self.advance()
                continue

            if kind == "bt":
                if c == "\\":
                    self.advance(2)
                    continue
                if c == "`":
                    self.stack.pop()
                self.advance()
                continue

            if kind == "dq":
                if c == "\\":
                    self.advance(2)
                    continue
                if c == '"':
                    self.stack.pop()
                    self.advance()
                    continue
                if self.text.startswith("$(", self.i):
                    self.stack.append(("cmdsub",))
                    self.advance(2)
                    continue
                if c == "`":
                    self.stack.append(("bt",))
                    self.advance()
                    continue
                self.advance()
                continue

            # kind in ("shell", "cmdsub")
            if c == "#":
                prev = self.text[self.i - 1] if self.i else "\n"
                if prev in WORD_START:
                    j = self.text.find("\n", self.i)
                    self.advance((self.n if j == -1 else j) - self.i)
                    continue
            if c == "\\":
                self.advance(2)
                continue
            if c == "'":
                self.stack.append(("sq",))
                self.advance()
                continue
            if c == '"':
                self.stack.append(("dq",))
                self.advance()
                continue
            if c == "`":
                self.stack.append(("bt",))
                self.advance()
                continue
            if self.text.startswith("$(", self.i):
                self.stack.append(("cmdsub",))
                self.advance(2)
                continue
            if c == ")" and kind == "cmdsub":
                self.stack.pop()
                self.advance()
                continue
            if self.text.startswith("<<<", self.i):
                self.advance(3)
                continue
            if self.text.startswith("<<", self.i):
                m = HEREDOC_RE.match(self.text, self.i)
                if m:
                    delim, quote, strip = m.group(2), bool(m.group(1)), self.text.startswith("<<-", self.i)
                    if self.in_cmdsub():
                        self.findings.append(
                            (self.line, delim, self.text[max(0, self.i - 40) : m.end()].replace("\n", "⏎"))
                        )
                    self.pending.append((delim, quote, strip, self.line))
                    self.advance(m.end() - self.i)
                    continue
            self.advance()
        return self.findings


def main(argv: list[str]) -> int:
    root = pathlib.Path(argv[1] if len(argv) > 1 else ".").resolve()
    scripts = sorted(root.glob("scripts/**/*.sh"))
    gate_paths = {p for pattern in GATE_GLOBS for p in root.glob(pattern)}
    problems: list[str] = []
    warnings: list[str] = []

    for path in scripts:
        rel = path.relative_to(root).as_posix()
        is_gate = path in gate_paths
        r = subprocess.run(["bash", "-n", str(path)], capture_output=True, text=True)
        if r.returncode != 0:
            first = (r.stderr.strip().splitlines() or ["（无 stderr）"])[0]
            problems.append(f"{rel}: bash -n 解析失败 → {first}")

        try:
            text = path.read_text(encoding="utf-8")
        except UnicodeDecodeError:
            problems.append(f"{rel}: 非 UTF-8，无法扫描")
            continue
        for line, delim, ctx in Scanner(text).run():
            msg = f"{rel}:{line}: 命令替换内出现 heredoc（delim={delim}）→ …{ctx}"
            (problems if is_gate else warnings).append(msg)

    for p in problems:
        print(p)
    for w in warnings:
        print(f"提示：{w}")
    print(
        f"脚本可移植性：{len(scripts)} 个脚本；门禁路径问题 {len(problems)} 处"
        f"（含 bash -n）；非门禁路径提示 {len(warnings)} 处"
    )
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))

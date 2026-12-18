#!/usr/bin/env python3
"""R9 `.iris/` 写入面词法扫描器。

从 `scripts/check-boundaries.sh` 原先内嵌的 `PYG6` heredoc 抽出（行为保持不变），
避免 macOS 系统 bash 3.2 在命令替换里内嵌 quoted heredoc 的词法失配。

用法：python3 scripts/lib/iris_writes_scan.py <仓库根>
输出：每行 `相对路径\t行号\t字面量`；注释与测试代码已剔除。
v0.12.20：判据从「字面量附近有 join/写提示」收紧为**生产代码中任何 `.iris` 路径
字面量都报告**（扫描面含 `crates/*/build.rs` 与 `.mjs`），白名单判断留在 shell。
"""
import os
import re
import sys

try:
    sys.stdout.reconfigure(encoding="utf-8")
except Exception:
    pass

root = sys.argv[1]
PATH_CHARS = re.compile(r"^[A-Za-z0-9_./\\{}$\-]+$")
SKIP_DIRS = {"target", "node_modules", ".git", "dist", "gen"}


def components(text):
    return re.split(r"[/\\]+", text)


def is_iris_path(text):
    return bool(PATH_CHARS.match(text)) and any(part == ".iris" for part in components(text))


def tokenize_rust(text):
    toks = []
    i, n, line = 0, len(text), 1
    while i < n:
        c = text[i]
        if c == "/" and i + 1 < n and text[i + 1] == "/":
            j = text.find("\n", i)
            if j == -1:
                break
            line += 1
            i = j + 1
            continue
        if c == "/" and i + 1 < n and text[i + 1] == "*":
            depth = 1
            i += 2
            while i < n and depth > 0:
                if text[i] == "/" and i + 1 < n and text[i + 1] == "*":
                    depth += 1
                    i += 2
                elif text[i] == "*" and i + 1 < n and text[i + 1] == "/":
                    depth -= 1
                    i += 2
                else:
                    if text[i] == "\n":
                        line += 1
                    i += 1
            continue
        raw = re.match(r'(?:br|cr|r)(#*)"', text[i:])
        if raw:
            hashes, start_line = raw.group(1), line
            i += len(raw.group(0))
            close = '"' + hashes
            j = text.find(close, i)
            if j == -1:
                j = n
            val = text[i:j]
            line += val.count("\n")
            toks.append(("str", val, start_line))
            i = j + len(close)
            continue
        if c == '"':
            start_line = line
            i += 1
            buf = []
            while i < n:
                ch = text[i]
                if ch == "\\" and i + 1 < n:
                    nxt = text[i + 1]
                    buf.append({"n": "\n", "t": "\t", "r": "\r", "0": "\0"}.get(nxt, nxt))
                    i += 2
                    continue
                if ch == '"':
                    i += 1
                    break
                if ch == "\n":
                    line += 1
                buf.append(ch)
                i += 1
            toks.append(("str", "".join(buf), start_line))
            continue
        if c == "'":
            char_lit = re.match(r"'(?:\\.|[^\\'])'", text[i:])
            if char_lit:
                toks.append(("str", char_lit.group(0)[1:-1], line))
                i += len(char_lit.group(0))
                continue
            toks.append(("code", "'", line))
            i += 1
            continue
        if c.isalnum() or c == "_":
            j = i
            while j < n and (text[j].isalnum() or text[j] == "_"):
                j += 1
            toks.append(("code", text[i:j], line))
            i = j
            continue
        if c == "\n":
            line += 1
            i += 1
            continue
        if c.isspace():
            i += 1
            continue
        toks.append(("code", c, line))
        i += 1
    return toks


def tokenize_ts(text):
    toks = []
    i, n, line = 0, len(text), 1
    while i < n:
        c = text[i]
        if c == "/" and i + 1 < n and text[i + 1] == "/":
            j = text.find("\n", i)
            if j == -1:
                break
            line += 1
            i = j + 1
            continue
        if c == "/" and i + 1 < n and text[i + 1] == "*":
            j = text.find("*/", i + 2)
            if j == -1:
                line += text[i:].count("\n")
                break
            line += text[i:j + 2].count("\n")
            i = j + 2
            continue
        if c in ('"', "'", "`"):
            quote, start_line = c, line
            i += 1
            buf = []
            while i < n:
                ch = text[i]
                if ch == "\\" and i + 1 < n:
                    buf.append(text[i + 1])
                    i += 2
                    continue
                if ch == quote:
                    i += 1
                    break
                if ch == "\n":
                    line += 1
                buf.append(ch)
                i += 1
            toks.append(("str", "".join(buf), start_line, quote))
            continue
        if c.isalnum() or c in ("_", "$"):
            j = i
            while j < n and (text[j].isalnum() or text[j] in ("_", "$")):
                j += 1
            toks.append(("code", text[i:j], line))
            i = j
            continue
        if c == "\n":
            line += 1
            i += 1
            continue
        if c.isspace():
            i += 1
            continue
        toks.append(("code", c, line))
        i += 1
    return toks


def strip_rust_test_items(toks):
    """移除 `#[cfg(test)]` 标注的测试项（含文件末尾 `mod tests { … }`）。"""
    out = []
    i, n = 0, len(toks)
    while i < n:
        if (
            i + 6 < n
            and toks[i][0] == "code"
            and [toks[j][1] for j in range(i, i + 7)] == ["#", "[", "cfg", "(", "test", ")", "]"]
        ):
            i += 7
            while i + 1 < n and toks[i][1] == "#" and toks[i + 1][1] == "[":
                depth = 0
                while i < n:
                    if toks[i][1] == "[":
                        depth += 1
                    elif toks[i][1] == "]":
                        depth -= 1
                        if depth == 0:
                            i += 1
                            break
                    i += 1
            dp = db = dc = 0
            started = False
            while i < n:
                if toks[i][0] == "str":
                    i += 1
                    continue
                t = toks[i][1]
                if t == "(":
                    dp += 1
                elif t == ")":
                    dp -= 1
                elif t == "[":
                    db += 1
                elif t == "]":
                    db -= 1
                elif t == "{":
                    dc += 1
                    started = True
                elif t == "}":
                    dc -= 1
                    if dc == 0 and dp == 0 and db == 0 and started:
                        i += 1
                        if i < n and toks[i][0] == "code" and toks[i][1] == ";":
                            i += 1
                        break
                elif t == ";" and dc == 0 and dp == 0 and db == 0:
                    i += 1
                    break
                i += 1
            continue
        out.append(toks[i])
        i += 1
    return out


def find_hits(toks):
    """v0.12.20：生产代码中任何 `.iris` 路径字面量都报告。

    不再依赖「5 个 token 内有 join/from」或写提示——`let dir = ".iris";` 这种
    分离赋值同样构成写入面入口，必须交 shell 白名单判定。
    """
    hits = []
    for tok in toks:
        if tok[0] != "str":
            continue
        val, line = tok[1], tok[2]
        if is_iris_path(val):
            hits.append((line, val))
    return hits


for base in (os.path.join(root, "src"), os.path.join(root, "crates"), os.path.join(root, "src-tauri")):
    if not os.path.isdir(base):
        continue
    for dirpath, dirnames, filenames in os.walk(base):
        dirnames[:] = sorted(d for d in dirnames if d not in SKIP_DIRS)
        for fn in sorted(filenames):
            p = os.path.join(dirpath, fn)
            rel = os.path.relpath(p, root).replace("\\", "/")
            if rel.startswith("src/"):
                if not fn.endswith((".ts", ".tsx", ".mts", ".cts", ".js", ".jsx", ".mjs", ".cjs")):
                    continue
                if (
                    "/__tests__/" in rel
                    or re.search(
                        r"\.(test|spec)\.(ts|tsx|mts|cts|js|jsx|mjs|cjs)$", fn
                    )
                    or fn.startswith("testSetup.")
                ):
                    continue
                is_rust = False
            elif rel.startswith("src-tauri/"):
                if rel.endswith(".rs"):
                    is_rust = True
                elif fn.endswith((".ts", ".tsx", ".mts", ".cts", ".js", ".jsx", ".mjs", ".cjs")):
                    if "/__tests__/" in rel or re.search(
                        r"\.(test|spec)\.(ts|tsx|mts|cts|js|jsx|mjs|cjs)$", fn
                    ) or fn.startswith("testSetup."):
                        continue
                    is_rust = False
                else:
                    continue
            else:
                if not re.match(r"crates/[^/]+/(?:src/.+\.rs|build\.rs)$", rel):
                    continue
                is_rust = True
            try:
                text = open(p, encoding="utf-8").read()
            except OSError:
                continue
            if is_rust:
                toks = strip_rust_test_items(tokenize_rust(text))
            else:
                toks = tokenize_ts(text)
            for line, val in find_hits(toks):
                print(f"{rel}\t{line}\t{val}")

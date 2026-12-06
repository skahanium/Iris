# M3 证据目录（v0.5.3）

> v0.5.2 收口后按要求做的一轮自查（分支 `v0.5.3`，自 `main` 的 `e235671` 新建）。
> 自查发现 5 处缺陷：D1 `design/README.md:96` 自相矛盾、D2 `accept-visual-baseline.sh`
> 注释仍写 29/39、D3 两份证据缺 pypdf 复现说明、D4 新增 3 个视觉状态只有 headless 覆盖、
> **D5 8 个脚本把缺省证据路径写死成 `docs/m3/evidence/v0.5.1`**（v0.5.2 的 S4 把
> `v0.5.1/gates.txt` 入库后激活了碰撞，而 `check-evidence-writes.sh` 只拒
> `docs/(m1a|m1b|m2)/evidence`，抓不到）。详见 [acceptance.md](../../acceptance.md) §8。

## 产出

| 产出 | 脚本 | 等级 | 说明 |
|---|---|---|---|
| `gates.txt` | `bash scripts/gates.sh --version 0.5.3` | 门禁 | 28 步原始 stdout/stderr；`failed=0 skipped=0 ok=gates` |

## 复现条件

`failed=0 skipped=0` **需要 pypdf**：黄金样例对拍（`accept-m3-export.sh`）在 pypdf 缺失时
以 77 退出，计为 SKIP，`gates.sh` 因此返回 3（`ok=gates-with-skips`）而不是 0：

```bash
python3 -m venv /tmp/iris-gates-venv
/tmp/iris-gates-venv/bin/pip install pypdf==7.2.0
MIMO_PYTHON=/tmp/iris-gates-venv/bin/python bash scripts/gates.sh --version 0.5.3
```

`deps/`（Pandoc + OFL 字体，247M，gitignore）需先就位：`bash scripts/fetch-export-deps.sh`。

**重跑会被守卫拒**：本目录已有 git 已跟踪文件，`scripts/lib/evidence-out.sh` 的
`evidence_guard_dir` 会拒绝写入。要重跑请用 `--out <新目录>`，或 `IRIS_EVIDENCE_FORCE=1`
明确接受覆盖。

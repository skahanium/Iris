# M3 证据目录（v0.5.1）

> v0.5.2 的 S4 补录：v0.5.1 收口时门禁跑的是 `--out /tmp/...`，**原始输出从未入库**，
> 而 `docs/m3/archive/v0.5.1-closure.md` 声称了具体数字（且 `head=94019b4` 是中间提交、
> 不是发布树）。本目录的 `gates.txt` 是在 tag `v0.5.1` 的独立 git worktree
> （detached @ `643b31f`）上重跑的全量门禁原始输出。

## 产出

| 产出 | 脚本 | 等级 | 说明 |
|---|---|---|---|
| `gates.txt` | `bash scripts/gates.sh --version 0.5.1` | 门禁 | 28 步原始 stdout/stderr；`head=643b31f tree=260a617 dirty=no` · `failed=0 skipped=0 ok=gates` |

## 复现条件（v0.5.3 自查 D3 补）

`failed=0 skipped=0` **需要 pypdf**：黄金样例对拍（`accept-m3-export.sh`）在 pypdf 缺失时
以 77 退出，计为 SKIP，`gates.sh` 因此返回 3（`ok=gates-with-skips`）而不是 0。
本机无系统级 pypdf，产出本文件时用的是仓库外的独立 venv：

```bash
python3 -m venv /tmp/iris-gates-venv
/tmp/iris-gates-venv/bin/pip install pypdf==7.2.0
MIMO_PYTHON=/tmp/iris-gates-venv/bin/python bash scripts/gates.sh --version 0.5.1
```

（与 `docs/m3/evidence/v0.5.0/README.md` 记的 pypdf 复跑方式同口径。）

`deps/`（Pandoc + OFL 字体，247M，gitignore）需先就位：`bash scripts/fetch-export-deps.sh`。

## 与归档声称的差异

`docs/m3/archive/v0.5.1-closure.md` 的「门禁实测」节原写 `head=94019b4 tree=19b704f`。
`94019b4` 是 S8-version-lock 中间提交，**不是 v0.5.1 的发布树**（发布树 = 合并提交
`643b31f` / `tree=260a617`）。本文件的证据绑定发布树；归档按纪律不改写历史，
已在其原段落追加「v0.5.2 订正」。结论一致（28 步全 PASS），但证据对象不同。

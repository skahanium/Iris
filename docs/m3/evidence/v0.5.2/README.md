# M3 证据目录（v0.5.2）

## 产出

| 产出 | 脚本 | 等级 | 说明 |
|---|---|---|---|
| `gates.txt` | `bash scripts/gates.sh --version 0.5.2` | 门禁 | 28 步原始 stdout/stderr；`head=20c2fe5 tree=b742220 dirty=no` · `failed=0 skipped=0 ok=gates` |

## 为什么跑三轮（v0.5.3 自查 D3 补记）

`check-doc-links.sh` 要求 markdown 链接的目标存在，而 `gates.txt` 由门禁自身产出——
两者互为前提。v0.5.0 的解法是证据先入库、链接后加；本版本为了让**最终证据绑定发布树**
（否则证据绑定的是「缺链接的中间树」，与 S4 修的 `head=` 指向被测代码入库之前同类），
每改一次文档就重跑一轮：

| 轮 | 树 | 说明 |
|---|---|---|
| 1 | `tree=7ee5bc7` | 无链接态，跑出证据文件 |
| 2 | `tree=ff7d0c3` | 补回 markdown 链接后覆盖 |
| 3 | `tree=b742220` | 补 `results.md §3` 残余表后覆盖；**本文件即第 3 轮** |

第 3 轮之后只提交了证据文件本身——被测树与最终发布树的差异仅此一项
（证据文件无法包含自身哈希，这是不可约的最小差异）。

## 复现条件

`failed=0 skipped=0` **需要 pypdf**：黄金样例对拍（`accept-m3-export.sh`）在 pypdf 缺失时
以 77 退出，计为 SKIP，`gates.sh` 因此返回 3（`ok=gates-with-skips`）而不是 0：

```bash
python3 -m venv /tmp/iris-gates-venv
/tmp/iris-gates-venv/bin/pip install pypdf==7.2.0
MIMO_PYTHON=/tmp/iris-gates-venv/bin/python bash scripts/gates.sh --version 0.5.2
```

`deps/`（Pandoc + OFL 字体，247M，gitignore）需先就位：`bash scripts/fetch-export-deps.sh`。

**重跑会被守卫拒**：本目录已有 git 已跟踪文件，`scripts/lib/evidence-out.sh` 的
`evidence_guard_dir` 会拒绝写入（v0.5.3 的 S1 起 8 个 E1/E3 脚本的缺省输出目录也改为
按版本推导，不再写死 `v0.5.1`）。要重跑请用 `--out <新目录>`，或
`IRIS_EVIDENCE_FORCE=1` 明确接受覆盖。第 3 轮用的就是后者。

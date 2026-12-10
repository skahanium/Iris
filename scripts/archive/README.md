# 脚本归档

> C24 归档（v0.11.0/M4）：此处存放**无自动化调用方**的历史脚本——
> 不被 `gates.sh`、CI workflow 或其它在用脚本调用。保留供人工查阅/复用，不再随门禁执行。
>
> **归档前必须 grep 调用方**（v0.11.4 补）：`grep -rn "scripts/<文件名>" scripts/ .github/ docs/ src/ crates/ src-tauri/`
> 命中即**不得归档**，或必须同步改调用方。v0.11.0 归档时漏了 `disk-full-inner.sh`
> （`scripts/disk-full-check.sh` 仍调用它，而 `nightly.yml` 以 `--require-disk-full` 调
> `disk-full-check.sh`）——那道 S0 数据真相级别的检查自此每晚必红，且 CI 的 commit /
> behavior 两层都发现不了（两者在 `changed-tier.sh` 下都判 `behavior=false`）。

## 归档清单（32 个）

### 验收脚本（accept-*）
- `accept-chrome-geometry.sh` — Chrome 几何验收
- `accept-m1a-s3.sh` — M1a S3 验收
- `accept-m1b-*.sh` — M1b 各阶段验收（dod/properties/rename/search）
- `accept-m2-*.sh` — M2 各阶段验收（s4/settings/table）
- `accept-phase-*.sh` — 阶段验收（a/bc）
- `accept-s*.sh` — S 系列验收（s0/s1/s2/s4/s5/s6）
- `accept-shell-*.sh` — Shell 验收（tabs/tree）

### 性能脚本（perf-*）
- `perf-export.sh` — 导出性能基准
- `perf-longform-input.sh` — 长文输入延迟
- `perf-properties.sh` — 属性面板性能
- `perf-release-blackbox.sh` — 发布黑盒性能
- `perf-search.sh` — 搜索性能

### 工具脚本
- `crash-app.sh` — 崩溃注入
- `disk-full-inner.sh` — 磁盘满测试（**v0.11.4 订正：本条曾被误归为「无调用方」，实际被
  `scripts/disk-full-check.sh` 调用**，调用方已改为指向本目录）
- `manual-acceptance-v0.10.2.mjs` — v0.10.2 手工验收
- `measure-chrome.mjs` — Chrome 测量

> **v0.11.7 移出**：`gen-vault.mjs` 曾列在此处，但 `scripts/perf-gui.sh`（nightly
> `nightly.yml:152` 调用）与 `perf-release-blackbox.sh` 都仍在调它——与本文件开头
> 警告的 `disk-full-inner.sh` 同型回归。已移回 `scripts/gen-vault.mjs` 并重写为真实
> 形状夹具（见该文件头注释）。

## 复用

如需恢复某个脚本，移回 `scripts/` 并在 `gates.sh` 或 CI 中调用即可。

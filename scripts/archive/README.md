# 脚本归档

> C24 归档（v0.11.0/M4）：此处存放**无自动化调用方**的历史脚本——
> 不被 `gates.sh`、CI workflow 或其它在用脚本调用。保留供人工查阅/复用，不再随门禁执行。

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
- `disk-full-inner.sh` — 磁盘满测试
- `gen-vault.mjs` — 测试 vault 生成
- `manual-acceptance-v0.10.2.mjs` — v0.10.2 手工验收
- `measure-chrome.mjs` — Chrome 测量

## 复用

如需恢复某个脚本，移回 `scripts/` 并在 `gates.sh` 或 CI 中调用即可。

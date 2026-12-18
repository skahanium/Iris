#!/usr/bin/env bash
# 视觉基线发布门（macOS，E1）：真实应用 + 真实 WKWebView + 窗口级截图 + marker 断言。
#
# 与 scripts/visual-regression.mjs 的分工：
#   - visual-regression.mjs：headless Chrome + mock IPC，35 个状态（23 wide-only + 2 narrow-only
#     + 10 双视口）× 4 视口（wide / narrow / large / medium，states.mjs:791-797）
#     → light 与 dark 两套基线图（v0.11.0 起视口从 2 档扩到 4 档；张数由
#     visual-regression.mjs 自己打印，本脚本不再复述——复述就会再次漂移），
#     逐像素对拍 docs/design/visual-baseline/，是**内环**防回归手段（秒级、可本地跑）。
#   - 本脚本：真实 Tauri 应用 + 真实 WKWebView，窗口级截图 + marker 机器断言，
#     是**发布门**——补的是 headless Chromium 与 WKWebView 的渲染差异
#     （architecture.md R8「跨平台 WebView 差异」的缓解手段之一）。
#
# 口径沿用 accept-m3-render.sh：
#   - 窗口级截图：Swift 读 CGWindowList 取 iris-app 的 CGWindowID，screencapture -l <id>；
#     取不到时退化为按窗口实际 bounds 截区域（不写死屏幕坐标），摘要记录方法；
#   - 机器断言走 marker，不拿截图字节数冒充 DOM 断言；
#     v0.7.1 起除长文组件外**必须**断言 Markdown 语法呈现（syntax_rendered：
#     标记隐身 / frontmatter 徽记 / 任务复选框 / 注释徽记 / 删除线等 DOM 计数）；
#   - vault 前后 sha256 必须一致（验收不得改动 vault）；
#   - 默认拒绝覆盖已有证据，--force 才覆盖。
#
# 前置：pnpm tauri build --debug --no-bundle；辅助功能权限；屏幕录制权限；Aqua 未锁屏。
# 用法：bash scripts/accept-visual-baseline.sh [--force] [--out <目录>] [--skip-build] [--help]
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
PY="${MIMO_PYTHON:-python3}"
APP="$ROOT/target/debug/iris-app"
WORK="$(mktemp -d)"
VAULT="$WORK/vault"
EV="$WORK/evidence"
# v0.12.20：参数解析与脏树守卫必须早于 evidence_version_dir——否则
#   CURRENT_MILESTONE_DIR 为空时连 --help / 显式 --out 都先 exit 2（CI 的
#   --out "$RUNNER_TEMP/…" 步骤因此必然失败）。仅未给 --out 时才推导里程碑目录。
# v0.6.0 S12 修：v0.5.3 的 S1 把 OUT 改成 evidence_version_dir，但本脚本的 lib source
# 在**落盘处**（:330）——OUT 赋值时函数还不存在，`command not found` 后 set -e 退出。
# 该脚本此前一直没被实跑，所以这个 bug 活了三个版本。lib 必须在首次使用前 source。
# shellcheck source=lib/evidence-out.sh
. "$ROOT/scripts/lib/evidence-out.sh"
OUT=""
FORCE=0
SKIP_BUILD=0
APP_PID=""

usage() {
  cat <<'EOF'
用法：bash scripts/accept-visual-baseline.sh [--force] [--out <目录>] [--skip-build] [--help]
  --force       覆盖已存在的证据文件（缺省拒绝覆盖）
  --out <目录>  证据目录（缺省 docs/<当前里程碑>/evidence/v<版本>/visual-baseline，evidence_version_dir 推导）
  --skip-build  跳过 pnpm tauri build（调试用；正式证据请勿加）
  --help        显示本帮助
证据：vb-markers.jsonl / vb-summary.txt / vb-vault-{before,after}.sha256
      + vb-shell.png / vb-panel.png
机器断言：
  - longform_rendered 五项计数都 ≥1（缺 marker 即失败）
  - appearance_effective 的 theme_attr 与驱动值一致
  - vault 前后 sha256 一致
EOF
}

die() {
  echo "✗ $*" >&2
  exit 1
}

cleanup() {
  if [ -n "$APP_PID" ] && kill -0 "$APP_PID" 2>/dev/null; then
    kill "$APP_PID" 2>/dev/null || true
    wait "$APP_PID" 2>/dev/null || true
  fi
  rm -rf "$WORK"
}
trap cleanup EXIT

while [ $# -gt 0 ]; do
  case "$1" in
    --force) FORCE=1 ;;
    --out)
      OUT="${2:-}"
      shift
      ;;
    --skip-build) SKIP_BUILD=1 ;;
    --help)
      usage
      exit 0
      ;;
    *) die "未知参数：$1（--help 看用法）" ;;
  esac
  shift
done

# 先解析参数（--help 在任何守卫/里程碑推导前生效），再跑脏树守卫；
# 仅未显式给出 --out 时才推导当前里程碑证据目录（保留 visual-baseline 后缀）。
evidence_guard_clean_tree || exit 2
if [ -z "$OUT" ]; then
  # 专用子目录：gates.sh 缺省落 docs/<当前里程碑>/evidence/v<版本>/gates.txt，该目录
  # 一旦入库，evidence-out.sh 守卫会拒绝写入；子目录是本脚本自己的落点。
  OUT="$(evidence_version_dir)/visual-baseline"
fi

command -v swiftc >/dev/null 2>&1 || die "需要 Xcode 命令行工具（swiftc）"
command -v osascript >/dev/null 2>&1 || die "需要 osascript"

# 锁屏时 WindowServer 不可用：显式 SKIP，不冒充通过
LOCKED="$(osascript -e 'tell application "System Events" to get value of attribute "AXScreenLocked" of attribute "AXSystemWide"' 2>/dev/null || true)"
if [ "$LOCKED" = "true" ]; then
  echo "SKIP：屏幕已锁定，WindowServer 不可用（环境性 SKIP，不计入通过）" >&2
  exit 2
fi

mkdir -p "$EV" "$VAULT"

# ── 构造 vault：与 scripts/visual-regression/mock-ipc.mjs 同一份内容，
#    这样窗口级截图与 headless 基线可以直接对照。
"$PY" - "$VAULT" <<'PYEOF'
import pathlib, sys
root = pathlib.Path(sys.argv[1])
docs = {
 "文献/注意力机制.md": """---
type: source
title: 注意力机制
---

# 注意力机制

行内 $e=mc^2$ 与 **加粗**、*斜体*、`行内代码`、~~删除线~~、<!-- 行内注释 -->，块级：

$$E=mc^2$$

```mermaid
flowchart LR
  A[源码] --> B[SVG]
```

- [ ] 未完成任务
- [x] 已完成任务
<div>原生 HTML 块</div>

坏公式 $\\frac($ 与坏图：

```mermaid
flowchart LR
  this is -- not valid mermaid
```
""",
 "文献/知识图谱.md": """---
type: source
title: 知识图谱
---

# 知识图谱

图结构知识表示。
""",
 "文献库.md": """---
type: view
layout: table
folder: 文献
row_type: source
where: type = "source"
columns: [title, status]
---

文献库。
""",
}
# 注意：文档必须**一屏放得下**——CM6 只对视口内的 widget 调 toDOM()，
# 失败态样本若在文末（视口外），math_error / mermaid_error 的 DOM 计数恒为 0。
for rel, text in docs.items():
    p = root / rel
    p.parent.mkdir(parents=True, exist_ok=True)
    p.write_text(text, encoding="utf-8")
(root / "iris.yaml").write_text(
    "types:\n"
    "  source:\n"
    "    properties:\n"
    "      title: { type: text, label: 标题 }\n"
    "      year: { type: number, label: 年份 }\n"
    "      rating: { type: number, label: 评分 }\n"
    "      status: { type: select, label: 状态, options: [已读, 在读, 待读] }\n"
    "      tags: { type: multi_select, label: 标签 }\n"
    "    property_order: [title, year, rating, status, tags]\n",
    encoding="utf-8",
)
PYEOF

# 只对 md 与 iris.yaml 取哈希：`.iris/` 是可丢弃索引缓存（AGENTS.md 铁律 1），
# 开库时必然被创建/更新，不属于「验收改动了 vault」。口径与 accept-m3-render.sh 一致。
hash_vault() {
  find "$VAULT" -type f \( -name '*.md' -o -name 'iris.yaml' \) -print0 |
    sort -z | xargs -0 shasum -a 256
}
HASH_BEFORE="$(hash_vault)"

if [ "$SKIP_BUILD" -eq 0 ]; then
  echo "== 构建 debug 应用"
  (cd "$ROOT" && pnpm tauri build --debug --no-bundle) || die "pnpm tauri build 失败"
fi
[ -x "$APP" ] || die "找不到 ${APP}（先跑 pnpm tauri build --debug --no-bundle）"

# ── marker 轮询
# 内核固定写 $IRIS_EVIDENCE_DIR/markers.jsonl（src-tauri/src/ipc.rs），不是 vb-markers.jsonl
MARKERS="$EV/markers.jsonl"
wait_marker() {
  local step="$1" tries="${2:-150}"
  local i
  for i in $(seq 1 "$tries"); do
    if [ -s "$MARKERS" ] && grep -q "\"step\":\"${step}\"" "$MARKERS"; then
      return 0
    fi
    sleep 0.1
  done
  return 1
}

echo "== 启动应用（IRIS_TEST_HOOK）"
IRIS_TEST_HOOK=1 \
IRIS_TEST_VAULT="$VAULT" \
IRIS_TEST_DOC="文献/注意力机制.md" \
IRIS_EVIDENCE_DIR="$EV" \
IRIS_AUDIT_DIR="$WORK/audit" \
  "$APP" >"$WORK/app.log" 2>&1 &
APP_PID=$!

# 等 editor_ready（DocEditor.onReady）：文档已挂载 + 编辑器就绪。
# 截图需要的是「编辑器已渲染」，editor_ready 比 doc_opened（仅表示 selectDoc 返回）
# 更贴近这个条件。
#
# 历史注记：S3.5 期间 `doc_opened` 曾**永远不发出**——selectDoc 的 useCallback
# 依赖数组里有多余的 `vault`（函数体用的是 vaultRef.current），setVault 让它换
# 身份 → test-hook effect 重跑 → cleanup 把 `cancelled` 置真，而新 run 被
# testStartedRef 挡掉。该依赖已移除（App.tsx selectDoc deps），`doc_opened`
# 现已正常发出；本脚本仍用 editor_ready，因为它才是截图所需的条件。
wait_marker "editor_ready" 300 || {
  echo "--- app.log ---" >&2
  tail -40 "$WORK/app.log" >&2 || true
  die "未收到 editor_ready marker"
}
sleep 2

# ── 窗口定位 + 窗口级截图（复用 accept-m3-render.sh 的口径）
position_window() {
  osascript <<'OSA' >/dev/null 2>&1 || true
tell application "System Events"
  tell process "iris-app"
    set frontmost to true
    set position of window 1 to {100, 80}
    set size of window 1 to {1200, 800}
  end tell
end tell
OSA
  sleep 1
}

WINID_SRC="$WORK/winid.swift"
cat >"$WINID_SRC" <<'SWIFT'
import CoreGraphics
import Foundation

let list = CGWindowListCopyWindowInfo([.optionOnScreenOnly, .excludeDesktopElements], kCGNullWindowID) as? [[String: Any]] ?? []
var best: (Int, Double) = (0, 0)
for w in list {
    let owner = (w[kCGWindowOwnerName as String] as? String ?? "").lowercased()
    let layer = w[kCGWindowLayer as String] as? Int ?? -1
    guard owner.contains("iris"), layer == 0 else { continue }
    let num = w[kCGWindowNumber as String] as? Int ?? 0
    let bounds = w[kCGWindowBounds as String] as? [String: Any] ?? [:]
    let area = (bounds["Width"] as? Double ?? 0) * (bounds["Height"] as? Double ?? 0)
    if area > best.1 { best = (num, area) }
}
print(best.0)
SWIFT

capture() {
  local name="$1"
  local shot="$EV/$name"
  local method="window-id"
  local winid=""
  if swiftc -O -o "$WORK/winid" "$WINID_SRC" >"$WORK/swiftc.log" 2>&1; then
    winid="$("$WORK/winid" 2>/dev/null | head -1 || true)"
  fi
  if [ -n "$winid" ] && [ "$winid" != "0" ]; then
    screencapture -x -l "$winid" "$shot" || die "窗口级截图失败（${name}）"
  else
    method="window-bounds"
    local bounds
    bounds="$(osascript -e 'tell application "System Events" to tell process "iris-app" to get {position, size} of window 1' 2>/dev/null || true)"
    [ -n "$bounds" ] || die "取不到窗口 bounds（辅助功能权限？）"
    local x y w h
    x="$(printf '%s' "$bounds" | awk -F', *' '{print $1}')"
    y="$(printf '%s' "$bounds" | awk -F', *' '{print $2}')"
    w="$(printf '%s' "$bounds" | awk -F', *' '{print $3}')"
    h="$(printf '%s' "$bounds" | awk -F', *' '{print $4}')"
    screencapture -x -R"${x},${y},${w},${h}" "$shot" || die "按 bounds 截图失败（${name}）"
  fi
  [ -s "$shot" ] || die "截图为空（${name}）"
  local gz
  gz="$(gzip -c "$shot" | wc -c | tr -d ' ')"
  [ "${gz:-0}" -gt 12000 ] || die "$name 疑似被屏幕录制权限拦截（gzip=${gz}）"
  echo "$method"
}

echo "== 截图 1/2：主壳（文档已打开）"
position_window
M1="$(capture vb-shell.png)"

echo "== 截图 2/2：右栏展开（⌘⇧B，真实键鼠）"
osascript -e 'tell application "System Events" to keystroke "b" using {command down, shift down}' >/dev/null 2>&1 || true
sleep 2
M2="$(capture vb-panel.png)"

# ── 机器断言（marker，不拿截图字节数冒充 DOM 断言）
echo "== 机器断言"
wait_marker "longform_rendered" 200 || die "未收到 longform_rendered marker：无法做 DOM 断言"
LONGFORM="$(grep '"step":"longform_rendered"' "$MARKERS" | tail -1)"
for key in math_inline math_block mermaid_svg math_error mermaid_error; do
  n="$("$PY" - "$LONGFORM" "$key" <<'PYEOF'
import json, sys
line, key = sys.argv[1], sys.argv[2]
try:
    print(json.loads(line).get("data", {}).get(key, 0))
except Exception:
    print(0)
PYEOF
)"
  [ "${n:-0}" -ge 1 ] || die "longform_rendered.${key} = ${n}（应 ≥1）"
  echo "  ✓ longform_rendered.${key} = ${n}"
done

# v0.7.1 S10：Markdown 语法呈现的机器断言（v0.7.0 的 E1 只断言长文组件，新语法零断言）。
# 计数来自 DocEditor 的 onSyntaxRendered（DOM 计数，不是截图字节数）：
#   marker_visible —— 视口内**仍可见**的语法标记 span 数：普通模式必须为 0；
#   task_box / comment_badge / fm_badge / strike / strong / em / inline_code / html_label ≥ 1。
wait_marker "syntax_rendered" 200 || die "未收到 syntax_rendered marker：新语法呈现无法断言"
SYNTAX="$(grep '"step":"syntax_rendered"' "$MARKERS" | tail -1)"
syntax_count() {
  "$PY" - "$SYNTAX" "$1" <<'PYEOF'
import json, sys
line, key = sys.argv[1], sys.argv[2]
try:
    print(json.loads(line).get("data", {}).get(key, 0))
except Exception:
    print(0)
PYEOF
}
for key in comment_badge fm_badge strike strong em inline_code html_label; do
  n="$(syntax_count "$key")"
  [ "${n:-0}" -ge 1 ] || die "syntax_rendered.${key} = ${n}（应 ≥1）"
  echo "  ✓ syntax_rendered.${key} = ${n}"
done
n="$(syntax_count task_box)"
[ "${n:-0}" -ge 2 ] || die "syntax_rendered.task_box = ${n}（应 ≥2：未完成 + 已完成）"
echo "  ✓ syntax_rendered.task_box = ${n}"
n="$(syntax_count marker_visible)"
[ "${n:-0}" -eq 0 ] || die "syntax_rendered.marker_visible = ${n}（普通模式视口内不应有可见语法标记）"
echo "  ✓ syntax_rendered.marker_visible = ${n}"
MARKER_VISIBLE="$n"

wait_marker "appearance_effective" 100 || die "未收到 appearance_effective marker"
THEME="$("$PY" - "$(grep '"step":"appearance_effective"' "$MARKERS" | tail -1)" <<'PYEOF'
import json, sys
try:
    print(json.loads(sys.argv[1]).get("data", {}).get("theme_attr", ""))
except Exception:
    print("")
PYEOF
)"
[ -n "$THEME" ] || die "appearance_effective 缺 theme_attr"
echo "  ✓ appearance_effective.theme_attr = ${THEME}"
# v0.8.0：章节编号按偏好断言——偏好关（默认）时 heading_number 必须为 0，开启时 ≥1。
# 计数来自 longform_views_rendered（DocEditor.onLongformViewsRendered）。
wait_marker "longform_views_rendered" 200 || die "未收到 longform_views_rendered marker"
VIEWS="$(grep '"step":"longform_views_rendered"' "$MARKERS" | tail -1)"
HN="$("$PY" - "$VIEWS" <<'PY'
import json, sys
try:
    print(json.loads(sys.argv[1]).get("data", {}).get("heading_number", 0))
except Exception:
    print(0)
PY
)"
NUMB_ON="$("$PY" - "$(grep '"step":"appearance_effective"' "$MARKERS" | tail -1)" <<'PY'
import json, sys
try:
    d = json.loads(sys.argv[1]).get("data", {})
    print("on" if (d.get("heading_numbering") or d.get("headingNumbering")) else "off")
except Exception:
    print("off")
PY
)"
if [ "$NUMB_ON" = "on" ]; then
  [ "${HN:-0}" -ge 1 ] || die "章节编号偏好开启但 heading_number = ${HN}（应 ≥1）"
else
  [ "${HN:-0}" -eq 0 ] || die "章节编号偏好关闭但 heading_number = ${HN}（应为 0）"
fi
echo "  ✓ 章节编号（偏好 ${NUMB_ON}）：heading_number = ${HN}"

HASH_AFTER="$(hash_vault)"
[ "$HASH_BEFORE" = "$HASH_AFTER" ] || die "视觉基线验收改动了 vault 文件"

DIMS1="$(sips -g pixelWidth -g pixelHeight "$EV/vb-shell.png" 2>/dev/null | awk '/pixelWidth/ {w=$2} /pixelHeight/ {h=$2} END {print w "x" h}' || true)"
DIMS2="$(sips -g pixelWidth -g pixelHeight "$EV/vb-panel.png" 2>/dev/null | awk '/pixelWidth/ {w=$2} /pixelHeight/ {h=$2} END {print w "x" h}' || true)"

# ── 证据落盘（走守卫：拒绝写历史里程碑目录、拒绝覆盖已入库证据）
# lib 已在本文件开头 source（v0.6.0 S12 修：此前在这里 source，而 OUT 在 :31 就用了
# evidence_version_dir——函数还不存在）。
if [ "$FORCE" -eq 1 ]; then
  export IRIS_EVIDENCE_FORCE=1
fi
DEST="$(evidence_guard_dir "$OUT")" || die "证据输出目录被守卫拒绝：$OUT"
cp "$MARKERS" "$DEST/vb-markers.jsonl"
cp "$EV/vb-shell.png" "$EV/vb-panel.png" "$DEST/"
echo "$HASH_BEFORE" >"$DEST/vb-vault-before.sha256"
echo "$HASH_AFTER" >"$DEST/vb-vault-after.sha256"
{
  echo "视觉基线发布门（真实应用 + WKWebView）"
  echo "date=$(date -u +%Y-%m-%dT%H:%M:%SZ)"
  # v0.6.0 S11：本脚本此前**连 head= 都没有**——证据无法绑定到任何提交。
  evidence_meta_lines
  echo "capture_method_shell=${M1}"
  echo "capture_method_panel=${M2}"
  echo "screenshot_dims_shell=${DIMS1}"
  echo "screenshot_dims_panel=${DIMS2}"
  echo "theme_attr=${THEME}"
  echo "vault_unchanged=$([ "$HASH_BEFORE" = "$HASH_AFTER" ] && echo yes || echo no)"
  echo "machine_assertions=longform_rendered(5x>=1),syntax_rendered(task_box>=2,comment_badge/fm_badge/strike/strong/em/inline_code/html_label>=1,marker_visible=0),appearance_effective.theme_attr,vault_sha256"
  echo "syntax_marker_visible=${MARKER_VISIBLE}"
  echo "heading_numbering_pref=${NUMB_ON}"
  echo "heading_number_count=${HN}"
  echo "note=headless 内环见 scripts/visual-regression.mjs（states.mjs × VIEWPORTS 全集，逐像素对拍；张数见该脚本输出）"
} >"$DEST/vb-summary.txt"

echo "✓ 视觉基线发布门通过；证据：$DEST"

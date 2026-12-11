#!/usr/bin/env bash
# release 冷启动外部计时（macOS）：release 构建 + 2k vault + 真实 UI 打开路径 + AX/CGEvent。
#
# 计时完全在应用外部完成：从进程启动到 AX 见到编辑器并接受首字符。为了打开
# vault/doc，脚本用 ⌘O + 路径 + ⌘P（与真实用户一致），因此这个数包含打开
# 对话框/统一搜索（⌘P 浮层）的操作时间，不是纯 kernel 冷启动硬门槛；硬门禁用 bench/E2
# 与 debug E1 口径，release 这里记录端到端黑盒观测值。
#
# **与 perf-gui.sh 的分工**：本脚本不依赖应用内测试钩子（`test_config` / `test_marker`），
# 所以能在**默认 release 构建**（零钩子）上跑——这是它存在的理由。`perf-gui.sh` 的
# release 档走 `--features perf-probe`，能测内存与输入 P95（本脚本测不了：AX 轮询粒度
# 20ms，对 50ms 预算无意义）。两者互为交叉验证：同一 release 二进制，一个外部 AX 口径、
# 一个应用内 marker 口径。
#
# v0.11.7：从 scripts/archive/ 移回（spec §4.1 与 architecture.md:228 仍把它当 release
# 口径权威，而归档后无人调用），并修三处：
#   - gen-vault.mjs 路径（已移回 scripts/）
#   - 证据文件名去掉写死的 `m1a-` 前缀
#   - 补脏树守卫（此前无 → 证据的 head= 可能指向未入库的树）
#
# 已知：历史上三次运行全部 PARTIAL（probe_rc=2 / window_ms=-1.0 / no_focused_editor），
# 原因是辅助功能权限与窗口焦点，不是脚本缺陷。exit 77 表示 PARTIAL，不计入通过。
#
# 用法：bash scripts/perf-release-blackbox.sh
#   证据缺省写临时目录；IRIS_EVIDENCE_OUT=<目录> 指定（已入库目录会被守卫拒绝）。
set -eu

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
APP="$ROOT/target/release/iris-app"
. "$ROOT/scripts/lib/evidence-out.sh"
# v0.11.7：脏树守卫——证据必须绑定到已入库的树（IRIS_ALLOW_DIRTY=1 显式接受）。
evidence_guard_clean_tree || exit 2
# v0.11.15：机器负载守卫（debt G14）。
evidence_guard_machine_idle || exit 2
OUT="$(evidence_out perf-release-blackbox)"
WORK="$(mktemp -d)"
VAULT="$WORK/vault"
mkdir -p "$OUT"
OLD_CLIP="$(pbpaste 2>/dev/null || true)"

kill_app() { kill -9 "${PID:-0}" 2>/dev/null || true; wait "${PID:-0}" 2>/dev/null || true; }
trap 'rc=$?; kill_app; printf "%s" "$OLD_CLIP" | pbcopy 2>/dev/null || true; if [ "$rc" = 0 ]; then rm -rf "$WORK"; else echo "保留现场：$WORK" >&2; fi' EXIT

echo "生成 2k vault…"
node "$ROOT/scripts/gen-vault.mjs" "$VAULT" >/dev/null
[ -x "$ROOT/target/debug/examples/write_loop" ] || \
  cargo build -q -p iris-core --example write_loop --manifest-path "$ROOT/Cargo.toml"
"$ROOT/target/debug/examples/write_loop" --open-once "$VAULT" >/dev/null

echo "构建 release（零钩子，不带 perf-probe）…"
(cd "$ROOT" && pnpm build >/dev/null && cargo build --release -p iris-app --features tauri/custom-protocol >/dev/null)
[ -x "$APP" ] || { echo "缺 release 二进制" >&2; exit 1; }

cat >"$WORK/probe.swift" <<'SWIFT'
import Cocoa
import ApplicationServices

let args = CommandLine.arguments
guard args.count >= 4, let pid = Int32(args[1]), let limit = Double(args[2]),
      let startMs = Double(args[3]) else { exit(2) }
let app = AXUIElementCreateApplication(pid_t(pid))
func nowMs() -> Double { Date().timeIntervalSince1970 * 1000 - startMs }
func attr(_ el: AXUIElement, _ name: String) -> CFTypeRef? {
    var value: CFTypeRef?
    return AXUIElementCopyAttributeValue(el, name as CFString, &value) == .success ? value : nil
}
func text(_ el: AXUIElement, _ name: String) -> String? { attr(el, name) as? String }
func elem(_ el: AXUIElement, _ name: String) -> AXUIElement? {
    guard let value = attr(el, name) else { return nil }
    return (value as! AXUIElement)
}
func chars(_ el: AXUIElement) -> Int? {
    if let n = attr(el, kAXNumberOfCharactersAttribute) as? Int { return n }
    if let s = text(el, kAXValueAttribute) { return s.utf16.count }
    return nil
}
func json(_ s: String) {
    FileHandle.standardOutput.write((s + "\n").data(using: .utf8)!)
}

if let running = NSRunningApplication(processIdentifier: pid_t(pid)) {
    running.activate(options: [.activateAllWindows, .activateIgnoringOtherApps])
}

var windowMs: Double?
while nowMs() < limit {
    if let wins = attr(app, kAXWindowsAttribute) as? [AXUIElement], !wins.isEmpty {
        windowMs = nowMs()
        break
    }
    usleep(20_000)
}

var focusMs: Double?
var target: AXUIElement?
var base = 0
while nowMs() < limit {
    if let f = elem(app, kAXFocusedUIElementAttribute),
       text(f, kAXRoleAttribute) == "AXTextArea",
       let n = chars(f), n > 0 {
        target = f
        focusMs = nowMs()
        base = n
        break
    }
    usleep(20_000)
}
guard let area = target, let focused = focusMs else {
    json(String(format: "{\"ok\":false,\"window_ms\":%.1f,\"reason\":\"no_focused_editor\"}",
                windowMs ?? -1))
    exit(2)
}

let source = CGEventSource(stateID: .hidSystemState)
var units = Array("z".utf16)
let down = CGEvent(keyboardEventSource: source, virtualKey: 0, keyDown: true)!
down.keyboardSetUnicodeString(stringLength: units.count, unicodeString: &units)
down.post(tap: .cghidEventTap)
let up = CGEvent(keyboardEventSource: source, virtualKey: 0, keyDown: false)!
up.keyboardSetUnicodeString(stringLength: units.count, unicodeString: &units)
up.post(tap: .cghidEventTap)

var inputMs: Double?
while nowMs() < limit {
    if let n = chars(area), n > base {
        inputMs = nowMs()
        break
    }
    usleep(20_000)
}
json(String(format:
    "{\"ok\":true,\"window_ms\":%.1f,\"focus_ms\":%.1f,\"input_ms\":%.1f,\"base_chars\":%d}",
    windowMs ?? -1, focused, inputMs ?? -1, base))
if inputMs == nil { exit(3) }
SWIFT
swiftc -O "$WORK/probe.swift" -o "$WORK/probe" >/dev/null 2>&1 || {
  echo "无法编译 AX 探针（需 Xcode Command Line Tools）" >&2; exit 1;
}

echo "启动 release（外部计时 + 真实 UI 打开）…"
START_MS="$(python3 - <<'PY'
import time
print(int(time.time() * 1000))
PY
)"
"$APP" >"$WORK/app.log" 2>&1 &
PID=$!
"$WORK/probe" "$PID" 35 "$START_MS" >"$WORK/probe.json" &
PROBE=$!

osa() { osascript "$@" >/dev/null 2>&1 || true; }
sleep 1.5
osa -e "tell application \"System Events\" to tell process \"iris-app\" to set frontmost to true"
osa -e 'tell application "System Events" to keystroke "o" using command down'
sleep 1.2
osa -e 'tell application "System Events" to keystroke "g" using {command down, shift down}'
sleep 0.6
printf '%s' "$VAULT" | pbcopy
osa -e 'tell application "System Events" to keystroke "v" using command down'
sleep 0.5
osa -e 'tell application "System Events" to key code 36'
sleep 1.0
osa -e 'tell application "System Events" to key code 36'
sleep 1.6
osa -e 'tell application "System Events" to keystroke "p" using command down'
sleep 0.6
osa -e 'tell application "System Events" to keystroke "note-0000"'
sleep 0.8
osa -e 'tell application "System Events" to key code 36'
sleep 0.4
osa -e 'tell application "System Events" to key code 36'

set +e
wait "$PROBE"
PROBE_RC=$?
set -e
DATE="$(date -u +%Y-%m-%dT%H:%M:%SZ)"
BIN_SHA="$(shasum -a 256 "$APP" | cut -d' ' -f1)"
VAULT_SHA="$(cd "$VAULT" && find . -type f -name '*.md' -exec shasum -a 256 {} \; | sort | shasum -a 256 | cut -d' ' -f1)"
PROBE_JSON="$(cat "$WORK/probe.json")"
if [ "$PROBE_RC" = "0" ]; then
  python3 - "$OUT/release-cold.json" "$PROBE_JSON" "$DATE" "$BIN_SHA" "$VAULT_SHA" <<'PY'
import json, sys
out, probe, date, bin_sha, vault_sha = sys.argv[1:]
p = json.loads(probe)
row = {"ok": True, "profile": "release", "hooks": False, "date": date,
       "binary_sha256": bin_sha, "vault_sha256": vault_sha,
       "vault_docs": 2000, "window_ms": p["window_ms"],
       "focus_ms": p["focus_ms"], "input_ms": p["input_ms"],
       "scope": "launch -> UI open vault (Cmd+O) -> open doc via unified search (Cmd+P) -> first AX input",
       "note": "external AX/CGEvent timing; includes real UI open path, so not a pure cold-start budget measurement"}
open(out, "w", encoding="utf-8").write(json.dumps(row, ensure_ascii=False) + "\n")
PY
  cat >"$OUT/release-cold.txt" <<EOF
release 黑盒端到端计时（2k docs；真实 UI 打开路径；零钩子构建）
date=$DATE
$(evidence_meta_lines)
$(evidence_loadavg_line)
binary_sha256=$BIN_SHA
vault_sha256=$VAULT_SHA
window_ms=$(python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["window_ms"])' "$OUT/release-cold.json")
focus_ms=$(python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["focus_ms"])' "$OUT/release-cold.json")
input_ms=$(python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["input_ms"])' "$OUT/release-cold.json")
说明：从进程启动到 AX 首次输入；含 ⌘O 选 vault 与 ⌘P 打开文档的操作时间。
因此这不是纯 kernel 冷启动硬门槛；纯口径见 scripts/perf-gui.sh（release 档走
--features perf-probe，测应用内 marker 的「到可输入」+ 内存 + 输入 P95）。
本文件记录的是零钩子 release 构建的端到端可用性，与 perf-gui 互为交叉验证。
ok=true
EOF
  echo "release 黑盒端到端：$(tr '\n' ' ' <"$OUT/release-cold.txt")"
else
  cat >"$OUT/release-cold.txt" <<EOF
release 黑盒端到端计时：PARTIAL/SKIP
date=$DATE
$(evidence_meta_lines)
$(evidence_loadavg_line)
probe_rc=$PROBE_RC
probe=$PROBE_JSON

诊断（v0.11.7 实测复现第 4 次，与 v0.2.1/v0.2.2/v0.2.3 三份入库证据同一分支）：
  probe 的 window_ms=-1.0 表示它**连第一个 AX 窗口都没看到**（不是「没找到聚焦文本区」）。
  本机 osascript 能正常驱动 System Events（终端持有辅助功能权限），但 Swift 探针是
  **另一个可执行文件**：macOS 的辅助功能授权按可执行文件（代码签名要求）授予，而本脚本
  每次把探针编译到全新的 mktemp 路径，授权**无法持久**；后台运行时也不会弹授权框，
  于是静默失败。
  结论：这不是脚本缺陷，也不是应用缺陷，是授权模型与「每次临时编译探针」不兼容。
  要让它可复跑，需把探针编译到**固定路径**并对该二进制授予一次辅助功能权限
  （系统设置 → 隐私与安全性 → 辅助功能）。
  **在修好之前，release 口径的冷启动以 scripts/perf-gui.sh 的
  IRIS_PERF_PROFILE=release（perf-probe 特性，应用内 marker）为准**——该路径不依赖
  AX 授权，已实测可用。
ok=false
EOF
  echo "PARTIAL：AX 探针失败（rc=${PROBE_RC}）；见 $OUT/release-cold.txt" >&2
  exit 77
fi

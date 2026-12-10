#!/usr/bin/env bash
# release 冷启动外部计时（macOS）：release 构建 + 2k vault + 真实 UI 打开路径 + AX/CGEvent。
#
# 计时完全在应用外部完成：从进程启动到 AX 见到编辑器并接受首字符。为了打开
# vault/doc，脚本用 ⌘O + 路径 + ⌘P（与真实用户一致），因此这个数包含打开
# 对话框/快速打开的操作时间，不是纯 kernel 冷启动硬门槛；硬门禁用 bench/E2
# 与 debug E1 口径，release 这里记录端到端黑盒观测值。
#
# 输出：docs/m1a/evidence/v0.2.3/m1a-release-cold.json / .txt
# 用法：bash scripts/perf-release-blackbox.sh
set -eu

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
APP="$ROOT/target/release/iris-app"
. "$ROOT/scripts/lib/evidence-out.sh"
OUT="$(evidence_out perf-release-blackbox)"
WORK="$(mktemp -d)"
VAULT="$WORK/vault"
mkdir -p "$OUT"
OLD_CLIP="$(pbpaste 2>/dev/null || true)"

kill_app() { kill -9 "${PID:-0}" 2>/dev/null || true; wait "${PID:-0}" 2>/dev/null || true; }
trap 'rc=$?; kill_app; printf "%s" "$OLD_CLIP" | pbcopy 2>/dev/null || true; if [ "$rc" = 0 ]; then rm -rf "$WORK"; else echo "保留现场：$WORK" >&2; fi' EXIT

echo "生成 2k vault…"
node "$ROOT/scripts/archive/gen-vault.mjs" "$VAULT" >/dev/null
[ -x "$ROOT/target/debug/examples/write_loop" ] || \
  cargo build -q -p iris-core --example write_loop --manifest-path "$ROOT/Cargo.toml"
"$ROOT/target/debug/examples/write_loop" --open-once "$VAULT" >/dev/null

echo "构建 release…"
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
  python3 - "$OUT/m1a-release-cold.json" "$PROBE_JSON" "$DATE" "$BIN_SHA" "$VAULT_SHA" <<'PY'
import json, sys
out, probe, date, bin_sha, vault_sha = sys.argv[1:]
p = json.loads(probe)
row = {"ok": True, "profile": "release", "date": date,
       "binary_sha256": bin_sha, "vault_sha256": vault_sha,
       "vault_docs": 2000, "window_ms": p["window_ms"],
       "focus_ms": p["focus_ms"], "input_ms": p["input_ms"],
       "scope": "launch -> UI open vault (Cmd+O) -> QuickOpen doc (Cmd+P) -> first AX input",
       "note": "external AX/CGEvent timing; includes real UI open path, so not a pure cold-start budget measurement"}
open(out, "w", encoding="utf-8").write(json.dumps(row, ensure_ascii=False) + "\n")
PY
  cat >"$OUT/m1a-release-cold.txt" <<EOF
release 黑盒端到端计时（2k docs；真实 UI 打开路径）
date=$DATE
binary_sha256=$BIN_SHA
vault_sha256=$VAULT_SHA
window_ms=$(python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["window_ms"])' "$OUT/m1a-release-cold.json")
focus_ms=$(python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["focus_ms"])' "$OUT/m1a-release-cold.json")
input_ms=$(python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["input_ms"])' "$OUT/m1a-release-cold.json")
说明：从进程启动到 AX 首次输入；含 ⌘O 选 vault 与 ⌘P 打开文档的操作时间。
因此 release 冷启动硬门槛仍以 debug E1 + bench 口径为准；本文件记录 release 端到端可用性。
ok=true
EOF
  echo "release 黑盒端到端：$(tr '\n' ' ' <"$OUT/m1a-release-cold.txt")"
else
  cat >"$OUT/m1a-release-cold.txt" <<EOF
release 黑盒端到端计时：PARTIAL/SKIP
date=$DATE
probe_rc=$PROBE_RC
probe=$PROBE_JSON
原因：AX 未找到已打开文档的聚焦文本区，或 UI 打开路径失败；需检查辅助功能权限与窗口焦点。
ok=false
EOF
  echo "PARTIAL：AX 探针失败（rc=${PROBE_RC}）；见 $OUT/m1a-release-cold.txt" >&2
  exit 77
fi

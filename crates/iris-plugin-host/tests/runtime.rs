//! M6-8C 运行时与异步桥测试（每插件一线程一运行时；宿主 API 全异步带超时）；
//! M6-8D 复核补齐：invoke 期限打断同步死循环、长宿主调用不被外层期限截断、
//! 在途宿主调用上限、结构化拒绝原因、停用取消宿主在途调用、贡献前缀防御。

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use iris_plugin_host::{
    ContributionSet, HostApi, HostCallError, HostRequest, MAX_IN_FLIGHT_HOST_CALLS, PluginHost,
    PluginRuntimeError, PluginSpec,
};
use serde_json::{Value, json};

fn temp_plugin(id: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "iris-plugin-host-test-{id}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn spec_for(root: &Path, id: &str, entry_name: &str, source: &str) -> PluginSpec {
    let entry = root.join(entry_name);
    if let Some(parent) = entry.parent() {
        std::fs::create_dir_all(parent).unwrap();
    }
    std::fs::write(&entry, source).unwrap();
    PluginSpec {
        plugin_id: id.to_string(),
        plugin_root: root.to_path_buf(),
        entry,
        contributions: ContributionSet {
            commands: vec![format!("{id}.ping")],
            ..ContributionSet::default()
        },
    }
}

struct EchoApi;

impl HostApi for EchoApi {
    fn call(&self, request: HostRequest) -> Result<Value, HostCallError> {
        match request.method.as_str() {
            "echo" => Ok(request.params),
            "pluginId" => Ok(json!({
                "pluginId": request.plugin_id,
            })),
            "count" => {
                static N: AtomicUsize = AtomicUsize::new(0);
                Ok(json!(N.fetch_add(1, Ordering::SeqCst) + 1))
            }
            "slow" => {
                std::thread::sleep(Duration::from_millis(300));
                Ok(json!({ "slept": true }))
            }
            _ => Err(HostCallError::not_implemented(&request.method)),
        }
    }
}

fn host() -> PluginHost {
    PluginHost::new(Arc::new(EchoApi))
}

#[test]
fn activates_plugin_and_calls_invoke() {
    let dir = temp_plugin("basic");
    let spec = spec_for(
        &dir,
        "com.example.basic",
        "entry.js",
        r#"
export function invoke(method, params) {
  if (method === "ping") return { pong: params };
  if (method === "add") return params.a + params.b;
  if (method === "missing") return undefined;
  throw new Error("unknown " + method);
}
"#,
    );
    let h = host();
    h.activate(spec).unwrap();
    assert!(h.is_active("com.example.basic"));
    assert_eq!(h.active_plugins(), vec!["com.example.basic".to_string()]);
    assert_eq!(
        h.invoke("com.example.basic", "ping", json!({"x": 1}))
            .unwrap(),
        json!({"pong": {"x": 1}})
    );
    assert_eq!(
        h.invoke("com.example.basic", "add", json!({"a": 2, "b": 3}))
            .unwrap(),
        json!(5)
    );
    assert_eq!(
        h.invoke("com.example.basic", "missing", json!({})).unwrap(),
        Value::Null
    );
    let err = h
        .invoke("com.example.basic", "nope", json!({}))
        .unwrap_err();
    assert!(matches!(err, PluginRuntimeError::Plugin(_)), "{err:?}");
    h.deactivate("com.example.basic").unwrap();
    assert!(!h.is_active("com.example.basic"));
    assert!(h.active_plugins().is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn one_thread_and_runtime_per_plugin_are_isolated() {
    let dir_a = temp_plugin("iso-a");
    let dir_b = temp_plugin("iso-b");
    let src = r#"
globalThis.__state = (globalThis.__state || 0) + 1;
export function invoke(method, params) {
  if (method === "set") globalThis.__state = params;
  if (method === "get") return globalThis.__state;
  return null;
}
"#;
    let a = spec_for(&dir_a, "com.example.a", "entry.js", src);
    let b = spec_for(&dir_b, "com.example.b", "entry.js", src);
    let h = host();
    h.activate(a).unwrap();
    h.activate(b).unwrap();
    h.invoke("com.example.a", "set", json!(41)).unwrap();
    h.invoke("com.example.b", "set", json!(99)).unwrap();
    assert_eq!(
        h.invoke("com.example.a", "get", json!({})).unwrap(),
        json!(41),
        "两个插件不得共享运行时"
    );
    assert_eq!(
        h.invoke("com.example.b", "get", json!({})).unwrap(),
        json!(99)
    );
    h.deactivate_all();
    let _ = std::fs::remove_dir_all(&dir_a);
    let _ = std::fs::remove_dir_all(&dir_b);
}

#[test]
fn relative_import_within_plugin_is_allowed_and_escape_is_refused() {
    let dir = temp_plugin("imports");
    // 插件目录内：entry.js 导入 ./lib/helper.js
    std::fs::create_dir_all(dir.join("lib")).unwrap();
    std::fs::write(
        dir.join("lib/helper.js"),
        "export function twice(x) { return x * 2; }\n",
    )
    .unwrap();
    let spec = spec_for(
        &dir,
        "com.example.imp",
        "entry.js",
        r#"
import { twice } from "./lib/helper.js";
export function invoke(method, params) { return twice(params); }
"#,
    );
    let h = host();
    h.activate(spec).unwrap();
    assert_eq!(
        h.invoke("com.example.imp", "dbl", json!(21)).unwrap(),
        json!(42)
    );
    h.deactivate("com.example.imp").unwrap();

    // 裸模块名：拒绝（不做 Node 兼容）。
    let bare = spec_for(
        &dir,
        "com.example.bare",
        "bare.js",
        r#"
import fs from "fs";
export function invoke() { return 1; }
"#,
    );
    let err = h.activate(bare).unwrap_err();
    assert!(matches!(err, PluginRuntimeError::Activation(_)), "{err:?}");

    // 逃逸出插件目录的相对导入：拒绝。
    let outside = dir
        .parent()
        .unwrap()
        .join("iris-plugin-host-escape-helper.js");
    std::fs::write(&outside, "export const x = 1;\n").unwrap();
    let escape_src = format!(
        "import {{ x }} from {:?};\nexport function invoke() {{ return x; }}\n",
        outside.to_string_lossy()
    );
    // 绝对路径被解析器拒绝
    let escape = spec_for(&dir, "com.example.escape", "escape.js", &escape_src);
    let err = h.activate(escape).unwrap_err();
    assert!(matches!(err, PluginRuntimeError::Activation(_)), "{err:?}");

    // `../` 逃逸路径
    let up = spec_for(
        &dir,
        "com.example.up",
        "up.js",
        "import { x } from \"../../iris-plugin-host-escape-helper.js\";\nexport function invoke() { return x; }\n",
    );
    let err = h.activate(up).unwrap_err();
    assert!(matches!(err, PluginRuntimeError::Activation(_)), "{err:?}");

    let _ = std::fs::remove_file(&outside);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn activate_hook_runs_and_can_await_host_api() {
    let dir = temp_plugin("activate-hook");
    let spec = spec_for(
        &dir,
        "com.example.hook",
        "entry.js",
        r#"
let ready = false;
export async function activate(iris) {
  const id = await iris.call("pluginId", {});
  ready = id.pluginId === "com.example.hook";
}
export function invoke() { return ready; }
"#,
    );
    let h = host();
    h.activate(spec).unwrap();
    assert_eq!(
        h.invoke("com.example.hook", "ready", json!({})).unwrap(),
        json!(true)
    );
    h.deactivate("com.example.hook").unwrap();
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn host_api_is_async_and_plugin_can_await_it() {
    let dir = temp_plugin("async");
    let spec = spec_for(
        &dir,
        "com.example.async",
        "entry.js",
        r#"
export async function invoke(method, params) {
  const echoed = await iris.call("echo", params);
  const who = await iris.call("pluginId", null);
  const c1 = await iris.call("count", null);
  const c2 = await iris.call("count", null);
  return { echoed, who, c1, c2 };
}
"#,
    );
    let h = host();
    h.activate(spec).unwrap();
    let out = h
        .invoke("com.example.async", "go", json!({"hello": "world"}))
        .unwrap();
    assert_eq!(out["echoed"], json!({"hello": "world"}));
    assert_eq!(out["who"]["pluginId"], json!("com.example.async"));
    assert_eq!(out["c2"], out["c1"].as_u64().unwrap() + 1);
    h.deactivate("com.example.async").unwrap();
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn host_api_error_rejects_the_promise() {
    let dir = temp_plugin("host-error");
    let spec = spec_for(
        &dir,
        "com.example.err",
        "entry.js",
        r#"
export async function invoke() {
  try {
    await iris.call("does.not.exist", null);
    return { ok: true };
  } catch (e) {
    return { ok: false, code: e.code, message: e.message };
  }
}
"#,
    );
    let h = host();
    h.activate(spec).unwrap();
    let out = h.invoke("com.example.err", "go", json!(null)).unwrap();
    assert_eq!(out["ok"], json!(false));
    assert_eq!(out["code"], json!("NOT_IMPLEMENTED"));
    assert!(
        out["message"].as_str().unwrap().contains("does.not.exist"),
        "{out}"
    );
    h.deactivate("com.example.err").unwrap();
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn host_api_timeout_rejects_with_timed_out() {
    let dir = temp_plugin("timeout");
    let spec = spec_for(
        &dir,
        "com.example.timeout",
        "entry.js",
        r#"
export async function invoke() {
  try {
    await iris.call("slow", null);
    return { ok: true };
  } catch (e) {
    return { ok: false, code: e.code };
  }
}
"#,
    );
    let h = host().with_call_timeout(Duration::from_millis(60));
    h.activate(spec).unwrap();
    let out = h.invoke("com.example.timeout", "go", json!(null)).unwrap();
    assert_eq!(out["ok"], json!(false));
    assert_eq!(out["code"], json!("TIMED_OUT"), "{out}");
    h.deactivate("com.example.timeout").unwrap();
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn host_api_call_does_not_block_the_caller_thread() {
    let dir = temp_plugin("nonblock");
    let spec = spec_for(
        &dir,
        "com.example.slow",
        "entry.js",
        r#"
export async function invoke() {
  const r = await iris.call("slow", null);
  return r.slept === true;
}
"#,
    );
    let h = Arc::new(host());
    h.activate(spec).unwrap();
    let h2 = h.clone();
    let joiner =
        std::thread::spawn(move || h2.invoke("com.example.slow", "go", json!(null)).unwrap());
    // 宿主线程（内核 / UI）在插件等待期间仍可立即读取宿主状态、不被阻塞。
    let start = Instant::now();
    for _ in 0..20 {
        assert!(h.is_active("com.example.slow"));
        let _ = h.contributions();
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(
        start.elapsed() < Duration::from_millis(250),
        "宿主侧不应被插件调用拖住：{:?}",
        start.elapsed()
    );
    assert_eq!(joiner.join().unwrap(), json!(true));
    h.deactivate("com.example.slow").unwrap();
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn deactivate_cancels_an_in_flight_invoke_and_interrupts_busy_js() {
    let dir = temp_plugin("cancel");
    let spec = spec_for(
        &dir,
        "com.example.busy",
        "entry.js",
        r#"
export function invoke(method) {
  if (method === "busy") { while (true) {} }
  return 1;
}
"#,
    );
    let h = Arc::new(host());
    h.activate(spec).unwrap();
    let h2 = h.clone();
    let joiner = std::thread::spawn(move || {
        h2.invoke_with_timeout(
            "com.example.busy",
            "busy",
            json!(null),
            Duration::from_secs(30),
        )
    });
    std::thread::sleep(Duration::from_millis(100));
    let start = Instant::now();
    h.deactivate("com.example.busy").unwrap();
    assert!(
        start.elapsed() < Duration::from_secs(3),
        "停用必须能打断死循环并回收线程：{:?}",
        start.elapsed()
    );
    let err = joiner.join().unwrap().unwrap_err();
    assert!(
        matches!(
            err,
            PluginRuntimeError::Cancelled | PluginRuntimeError::Timeout
        ),
        "{err:?}"
    );
    assert!(!h.is_active("com.example.busy"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn deactivate_cancels_pending_host_calls_and_stops_promptly() {
    // 宿主 API 要睡很久；停用不该等它——插件 Promise 以 CANCELLED 拒绝后线程立即退出。
    struct VerySlow;
    impl HostApi for VerySlow {
        fn call(&self, _request: HostRequest) -> Result<Value, HostCallError> {
            std::thread::sleep(Duration::from_secs(30));
            Ok(json!(null))
        }
    }
    let dir = temp_plugin("cancel-host");
    let spec = spec_for(
        &dir,
        "com.example.hang",
        "entry.js",
        r#"
export async function invoke() {
  const r = await iris.call("hang", null);
  return r;
}
"#,
    );
    let h = PluginHost::new(Arc::new(VerySlow)).with_call_timeout(Duration::from_secs(60));
    h.activate(spec).unwrap();
    let h = Arc::new(h);
    let h2 = h.clone();
    let joiner = std::thread::spawn(move || {
        h2.invoke_with_timeout(
            "com.example.hang",
            "go",
            json!(null),
            Duration::from_secs(30),
        )
    });
    std::thread::sleep(Duration::from_millis(100));
    let start = Instant::now();
    h.deactivate("com.example.hang").unwrap();
    assert!(
        start.elapsed() < Duration::from_secs(3),
        "停用不得等宿主调用返回：{:?}",
        start.elapsed()
    );
    let _ = joiner.join().unwrap();
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn contributions_follow_the_instance_lifecycle() {
    let dir = temp_plugin("contrib");
    let spec = spec_for(
        &dir,
        "com.example.contrib",
        "entry.js",
        "export function invoke() { return 1; }",
    );
    let h = host();
    h.activate(spec).unwrap();
    assert_eq!(
        h.contributions_of("com.example.contrib").unwrap().commands,
        vec!["com.example.contrib.ping".to_string()]
    );
    assert_eq!(h.contributions().len(), 1);
    h.deactivate("com.example.contrib").unwrap();
    assert!(h.contributions_of("com.example.contrib").is_none());
    assert!(h.contributions().is_empty(), "停用后贡献必须撤回");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn double_activate_is_rejected_and_unknown_deactivate_is_not_active() {
    let dir = temp_plugin("dup");
    let spec0 = spec_for(
        &dir,
        "com.example.dup",
        "entry.js",
        "export function invoke() { return 1; }",
    );
    let spec1 = spec0.clone();
    let h = host();
    h.activate(spec0).unwrap();
    let err = h.activate(spec1).unwrap_err();
    assert!(
        matches!(err, PluginRuntimeError::AlreadyActive(_)),
        "{err:?}"
    );
    h.deactivate("com.example.dup").unwrap();
    let err = h.deactivate("com.example.dup").unwrap_err();
    assert!(matches!(err, PluginRuntimeError::NotActive(_)), "{err:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn missing_invoke_export_is_reported() {
    let dir = temp_plugin("noinvoke");
    let spec = spec_for(
        &dir,
        "com.example.noinvoke",
        "entry.js",
        "export const x = 1;",
    );
    let h = host();
    h.activate(spec).unwrap();
    let err = h
        .invoke("com.example.noinvoke", "go", json!(null))
        .unwrap_err();
    assert!(
        matches!(err, PluginRuntimeError::InvokeUnavailable(_)),
        "{err:?}"
    );
    h.deactivate("com.example.noinvoke").unwrap();
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn deactivate_export_is_called_on_shutdown() {
    let dir = temp_plugin("deactivate-hook");
    // 停用时钩子会同步忙等 ~80ms，以此观测它确实被调用了（停用期间新起的宿主调用被取消，
    // 所以不能用 host API 做观察点）。
    let spec = spec_for(
        &dir,
        "com.example.bye",
        "entry.js",
        r#"
export function deactivate() {
  const end = Date.now() + 80;
  while (Date.now() < end) {}
}
export function invoke() { return 1; }
"#,
    );
    let h = host();
    h.activate(spec).unwrap();
    let start = Instant::now();
    h.deactivate("com.example.bye").unwrap();
    assert!(
        start.elapsed() >= Duration::from_millis(60),
        "deactivate 导出应在停用时被调用：{:?}",
        start.elapsed()
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn failed_activation_leaves_no_instance_and_can_be_retried() {
    let dir = temp_plugin("badentry");
    // 语法错误 → Activation 失败，不留半激活实例。
    let bad = spec_for(&dir, "com.example.bad", "bad.js", "export function ( {");
    let h = host();
    let err = h.activate(bad).unwrap_err();
    assert!(matches!(err, PluginRuntimeError::Activation(_)), "{err:?}");
    assert!(!h.is_active("com.example.bad"));
    assert!(h.active_plugins().is_empty());
    // 修正后可以重试成功。
    let good = spec_for(
        &dir,
        "com.example.bad",
        "bad.js",
        "export function invoke() { return 7; }",
    );
    h.activate(good).unwrap();
    assert_eq!(
        h.invoke("com.example.bad", "go", json!(null)).unwrap(),
        json!(7)
    );
    h.deactivate("com.example.bad").unwrap();
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn activate_deactivate_cycles_reclaim_threads() {
    let dir = temp_plugin("cycles");
    let h = host();
    for i in 0..8 {
        let spec = spec_for(
            &dir,
            "com.example.cycle",
            "entry.js",
            "export function invoke() { return 1; }",
        );
        h.activate(spec).unwrap();
        assert_eq!(
            h.invoke("com.example.cycle", "go", json!(null)).unwrap(),
            json!(1),
            "cycle {i}"
        );
        h.deactivate("com.example.cycle").unwrap();
        assert!(!h.is_active("com.example.cycle"));
    }
    assert!(h.active_plugins().is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

/// 记录 `cancel_plugin` 调用的宿主 API。
#[derive(Default)]
struct RecordingApi {
    cancelled: Mutex<Vec<String>>,
    in_flight: AtomicUsize,
    max_in_flight: AtomicUsize,
}

impl HostApi for RecordingApi {
    fn call(&self, request: HostRequest) -> Result<Value, HostCallError> {
        let now = self.in_flight.fetch_add(1, Ordering::SeqCst) + 1;
        self.max_in_flight.fetch_max(now, Ordering::SeqCst);
        std::thread::sleep(Duration::from_millis(150));
        self.in_flight.fetch_sub(1, Ordering::SeqCst);
        Ok(json!({ "method": request.method }))
    }

    fn cancel_plugin(&self, plugin_id: &str) {
        self.cancelled.lock().unwrap().push(plugin_id.to_string());
    }
}

/// 同步死循环的 `invoke`：到期限必须被打断并回 `Timeout`，且插件线程之后仍可用
/// （而不是一直空转到被停用）。
#[test]
fn invoke_deadline_interrupts_a_synchronous_busy_loop() {
    let dir = temp_plugin("busy-deadline");
    let spec = spec_for(
        &dir,
        "com.example.busy",
        "entry.js",
        r#"
export function invoke(method) {
  if (method === "spin") { while (true) {} }
  return "alive";
}
"#,
    );
    let h = host();
    h.activate(spec).unwrap();
    let started = Instant::now();
    let err = h
        .invoke_with_timeout(
            "com.example.busy",
            "spin",
            json!({}),
            Duration::from_millis(300),
        )
        .unwrap_err();
    assert_eq!(err, PluginRuntimeError::Timeout, "{err:?}");
    assert!(
        started.elapsed() < Duration::from_secs(5),
        "超时后应尽快返回：{:?}",
        started.elapsed()
    );
    assert!(
        h.invoke("com.example.busy", "ping", json!({})).is_ok(),
        "期限打断后插件线程应仍可服务后续 invoke"
    );
    assert_eq!(
        h.invoke("com.example.busy", "alive", json!({})).unwrap(),
        json!("alive")
    );
    h.deactivate("com.example.busy").unwrap();
    let _ = std::fs::remove_dir_all(&dir);
}

/// 插件 `await` 一个比 invoke 默认期限更长的宿主调用：外层期限不得先到期
/// （否则调用方拿到 TIMED_OUT，宿主侧却还在继续执行并可能落盘）。
#[test]
fn invoke_wait_for_a_host_call_longer_than_the_invoke_deadline() {
    struct SlowApi;
    impl HostApi for SlowApi {
        fn call(&self, _request: HostRequest) -> Result<Value, HostCallError> {
            std::thread::sleep(Duration::from_millis(400));
            Ok(json!({ "done": true }))
        }
        fn timeout_for(&self, _method: &str) -> Option<Duration> {
            Some(Duration::from_secs(5))
        }
    }
    let dir = temp_plugin("long-host-call");
    let spec = spec_for(
        &dir,
        "com.example.long",
        "entry.js",
        r#"
export async function invoke(method, params) {
  if (method === "export") return await iris.call("export.docx", params);
  return null;
}
"#,
    );
    // invoke 默认期限 100ms，宿主调用期限 5s：以宿主调用为准。
    let h = PluginHost::new(Arc::new(SlowApi)).with_call_timeout(Duration::from_millis(100));
    h.activate(spec).unwrap();
    let out = h
        .invoke("com.example.long", "export", json!({ "doc": "a.md" }))
        .unwrap();
    assert_eq!(out, json!({ "done": true }));
    h.deactivate("com.example.long").unwrap();
    let _ = std::fs::remove_dir_all(&dir);
}

/// 不 `await` 的循环不能无限起宿主线程：超过在途上限的调用立即以 `UNAVAILABLE` 拒绝。
#[test]
fn in_flight_host_calls_are_capped_per_plugin() {
    let api = Arc::new(RecordingApi::default());
    let dir = temp_plugin("cap");
    let spec = spec_for(
        &dir,
        "com.example.cap",
        "entry.js",
        r#"
export async function invoke(method, params) {
  if (method !== "flood") return null;
  const calls = [];
  for (let i = 0; i < 64; i++) calls.push(iris.call("slow", { i }));
  const settled = await Promise.allSettled(calls);
  let unavailable = 0, ok = 0;
  for (const r of settled) {
    if (r.status === "fulfilled") ok++;
    else if (r.reason && r.reason.code === "UNAVAILABLE") unavailable++;
  }
  return { ok, unavailable };
}
"#,
    );
    let h = PluginHost::new(api.clone());
    h.activate(spec).unwrap();
    let out = h.invoke("com.example.cap", "flood", json!({})).unwrap();
    assert_eq!(
        out["ok"].as_u64().unwrap() as usize,
        MAX_IN_FLIGHT_HOST_CALLS,
        "恰好放行到上限：{out}"
    );
    assert_eq!(
        out["unavailable"].as_u64().unwrap(),
        64 - MAX_IN_FLIGHT_HOST_CALLS as u64
    );
    assert!(
        api.max_in_flight.load(Ordering::SeqCst) <= MAX_IN_FLIGHT_HOST_CALLS,
        "宿主侧并发不得超过上限：{}",
        api.max_in_flight.load(Ordering::SeqCst)
    );
    h.deactivate("com.example.cap").unwrap();
    let _ = std::fs::remove_dir_all(&dir);
}

/// 拒绝原因是结构化的：插件按 `e.reason`（契约 §2 词表）分支，不解析 message。
#[test]
fn host_denial_exposes_the_structured_reason() {
    struct DenyingApi;
    impl HostApi for DenyingApi {
        fn call(&self, _request: HostRequest) -> Result<Value, HostCallError> {
            Err(HostCallError::denied(
                "capability_not_granted",
                "缺少能力",
                Some(json!({ "capabilities": ["fs-write"] })),
            ))
        }
    }
    let dir = temp_plugin("denied");
    let spec = spec_for(
        &dir,
        "com.example.denied",
        "entry.js",
        r#"
export async function invoke() {
  try { await iris.call("doc.create", {}); return { code: "none" }; }
  catch (e) {
    return { code: e.code, reason: e.reason, capabilities: e.details && e.details.capabilities };
  }
}
"#,
    );
    let h = PluginHost::new(Arc::new(DenyingApi));
    h.activate(spec).unwrap();
    let out = h.invoke("com.example.denied", "x", json!({})).unwrap();
    assert_eq!(out["code"], json!("PLUGIN_ACCESS_DENIED"));
    assert_eq!(out["reason"], json!("capability_not_granted"));
    assert_eq!(out["capabilities"], json!(["fs-write"]));
    h.deactivate("com.example.denied").unwrap();
    let _ = std::fs::remove_dir_all(&dir);
}

/// 停用必须取消宿主侧在途调用（契约 §7「取消在途调用」）。
#[test]
fn deactivate_reaches_the_host_api_cancel_hook() {
    let api = Arc::new(RecordingApi::default());
    let dir = temp_plugin("cancel");
    let spec = spec_for(
        &dir,
        "com.example.cancel",
        "entry.js",
        r#"
export async function invoke(method) {
  if (method === "slow") { await iris.call("slow", {}); return "done"; }
  return "ok";
}
"#,
    );
    let h = PluginHost::new(api.clone());
    h.activate(spec).unwrap();
    h.deactivate("com.example.cancel").unwrap();
    assert_eq!(
        *api.cancelled.lock().unwrap(),
        vec!["com.example.cancel".to_string()]
    );
    assert!(!h.is_active("com.example.cancel"), "deactivate 必须停用");
    let _ = std::fs::remove_dir_all(&dir);
}

/// `activate` 的防御层：命令贡献必须带 `<pluginId>.` 前缀（宿主按贡献认领命令 ID）。
#[test]
fn activate_refuses_command_contributions_without_the_plugin_prefix() {
    let dir = temp_plugin("prefix");
    let mut spec = spec_for(
        &dir,
        "com.example.prefix",
        "entry.js",
        "export function invoke() { return 1; }",
    );
    spec.contributions.commands = vec!["export.docx".to_string()];
    let err = host().activate(spec).unwrap_err();
    assert!(matches!(err, PluginRuntimeError::InvalidSpec(_)), "{err:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// M6-8G：取消在途 invoke（撤权 / 禁用的渲染调用路径）只打断当前这次调用——同步死循环
/// 被中断、调用方拿到 `Cancelled`，不拆运行时，插件随后仍可服务新的 invoke。
#[test]
fn cancel_inflight_invokes_interrupts_busy_js_without_deactivating() {
    let dir = temp_plugin("cancel-invoke-busy");
    let spec = spec_for(
        &dir,
        "com.example.busy",
        "entry.js",
        r#"
export function invoke(method) {
  if (method === "spin") { while (true) {} }
  return "alive";
}
"#,
    );
    let h = Arc::new(host());
    h.activate(spec).unwrap();
    let h2 = h.clone();
    let joiner = std::thread::spawn(move || {
        h2.invoke_with_timeout(
            "com.example.busy",
            "spin",
            json!({}),
            Duration::from_secs(30),
        )
    });
    std::thread::sleep(Duration::from_millis(100));
    let started = Instant::now();
    h.cancel_inflight_invokes("com.example.busy");
    let err = joiner.join().unwrap().unwrap_err();
    assert_eq!(err, PluginRuntimeError::Cancelled, "{err:?}");
    assert!(
        started.elapsed() < Duration::from_secs(3),
        "取消在途 invoke 必须能打断死循环：{:?}",
        started.elapsed()
    );
    assert!(
        h.is_active("com.example.busy"),
        "取消在途 invoke 不得停用插件"
    );
    assert_eq!(
        h.invoke("com.example.busy", "alive", json!({})).unwrap(),
        json!("alive")
    );
    h.deactivate("com.example.busy").unwrap();
    let _ = std::fs::remove_dir_all(&dir);
}

/// M6-8G：取消在途 invoke 时，它尚未落定的宿主调用以 `CANCELLED` 拒绝；插件不停用，
/// 后续 invoke 正常。
#[test]
fn cancel_inflight_invokes_rejects_pending_host_calls_and_plugin_stays_active() {
    struct SlowApi;
    impl HostApi for SlowApi {
        fn call(&self, _request: HostRequest) -> Result<Value, HostCallError> {
            std::thread::sleep(Duration::from_millis(500));
            Ok(json!({ "done": true }))
        }
    }
    let dir = temp_plugin("cancel-invoke-pending");
    let spec = spec_for(
        &dir,
        "com.example.pending",
        "entry.js",
        r#"
export async function invoke(method) {
  if (method === "wait") { return await iris.call("slow", null); }
  return "alive";
}
"#,
    );
    let h = Arc::new(PluginHost::new(Arc::new(SlowApi)).with_call_timeout(Duration::from_secs(30)));
    h.activate(spec).unwrap();
    let h2 = h.clone();
    let joiner = std::thread::spawn(move || {
        h2.invoke_with_timeout(
            "com.example.pending",
            "wait",
            json!({}),
            Duration::from_secs(30),
        )
    });
    std::thread::sleep(Duration::from_millis(100));
    let started = Instant::now();
    h.cancel_inflight_invokes("com.example.pending");
    let err = joiner.join().unwrap().unwrap_err();
    assert_eq!(err, PluginRuntimeError::Cancelled, "{err:?}");
    assert!(
        started.elapsed() < Duration::from_secs(3),
        "取消不得等宿主调用返回：{:?}",
        started.elapsed()
    );
    assert!(
        h.is_active("com.example.pending"),
        "取消在途 invoke 不得停用插件"
    );
    assert_eq!(
        h.invoke("com.example.pending", "alive", json!({})).unwrap(),
        json!("alive")
    );
    h.deactivate("com.example.pending").unwrap();
    let _ = std::fs::remove_dir_all(&dir);
}

// —— M6-8G：事件邮箱 / iris.on / 合并与投递 ——

use iris_plugin_host::EventStats;

fn spec_with_events(root: &Path, id: &str, source: &str, events: &[&str]) -> PluginSpec {
    let entry = root.join("entry.js");
    std::fs::write(&entry, source).unwrap();
    PluginSpec {
        plugin_id: id.to_string(),
        plugin_root: root.to_path_buf(),
        entry,
        contributions: ContributionSet {
            events: events.iter().map(|s| s.to_string()).collect(),
            ..ContributionSet::default()
        },
    }
}

#[test]
fn events_are_delivered_to_declared_subscribers_only() {
    let dir = temp_plugin("events-deliver");
    let dir_b = dir.join("b");
    std::fs::create_dir_all(&dir_b).unwrap();
    let a = spec_with_events(
        &dir,
        "com.example.a",
        r#"
const seen = [];
export function activate() { iris.on("index.progress", (e) => { seen.push(e); }); }
export function invoke(method) { if (method === "seen") return seen; return null; }
"#,
        &["index.progress"],
    );
    let b = spec_with_events(
        &dir_b,
        "com.example.b",
        r#"
const seen = [];
export function activate() { iris.on("doc.changed", (e) => { seen.push(e.name); }); }
export function invoke(method) { if (method === "seen") return seen; return null; }
"#,
        &["doc.changed"],
    );
    let h = host();
    h.activate(a).unwrap();
    h.activate(b).unwrap();
    h.emit_event(
        "index.progress",
        &json!({"done": 1, "total": 3, "runId": "r1"}),
    );
    h.emit_event(
        "doc.changed",
        &json!({"relPath": "a.md", "change": "modified"}),
    );
    // A 只订阅 index.progress（收不到 doc.changed）；B 只订阅 doc.changed。
    let a_seen = h.invoke("com.example.a", "seen", json!({})).unwrap();
    assert_eq!(a_seen.as_array().unwrap().len(), 1, "{a_seen:?}");
    assert_eq!(a_seen[0]["name"], "index.progress");
    assert_eq!(a_seen[0]["payload"]["runId"], "r1");
    assert_eq!(a_seen[0]["coalesced"], 0);
    let b_seen = h.invoke("com.example.b", "seen", json!({})).unwrap();
    assert_eq!(b_seen, json!(["doc.changed"]), "{b_seen:?}");
    h.deactivate_all();
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn event_flood_coalesces_per_name_and_mailbox_is_bounded() {
    let dir = temp_plugin("events-coalesce");
    let spec = spec_with_events(
        &dir,
        "com.example.flood",
        r#"
const seen = [];
let first = true;
export function activate() {
  iris.on("index.progress", (e) => {
    // 首个回调忙等 400ms（< 1s 回调期限），让随后的洪泛确保在邮箱里合并；
    // 不忙等时插件线程可能在 1000 次同步 emit_event 之间反复排空邮箱，
    // 最后一次投递的 coalesced 可能为 0（测试对调度敏感）。
    if (first) {
      first = false;
      const end = Date.now() + 400;
      while (Date.now() < end) {}
    }
    seen.push(e);
  });
}
export function invoke(method) {
  if (method === "seen") return seen;
  return null;
}
"#,
        &["index.progress"],
    );
    let h = host();
    h.activate(spec).unwrap();
    // 先发一条进入首个回调的忙等窗口，再在窗口内洪泛：确定性验证合并。
    h.emit_event(
        "index.progress",
        &json!({"done": 0, "total": 1000, "runId": "r"}),
    );
    std::thread::sleep(std::time::Duration::from_millis(80));
    // 洪泛：同一事件 1000 次（入队不执行插件代码；插件线程只会在 EventPump 时处理）。
    for i in 1..1000u64 {
        h.emit_event(
            "index.progress",
            &json!({"done": i, "total": 1000, "runId": "r"}),
        );
    }
    // 再发一个别的已订阅事件制造两个名字的邮箱。
    // 等一次 invoke 的往返把 EventPump 处理掉。
    let seen = h.invoke("com.example.flood", "seen", json!({})).unwrap();
    let stats = h.event_stats("com.example.flood").unwrap();
    assert!(stats.coalesced > 0, "洪泛必须被合并：{stats:?}");
    let arr = seen.as_array().unwrap();
    assert!(!arr.is_empty(), "应至少投递一次");
    assert_eq!(arr[arr.len() - 1]["payload"]["done"], 999);
    assert!(arr[arr.len() - 1]["coalesced"].as_u64().unwrap() > 0);
    assert_eq!(
        h.invoke("com.example.flood", "seen", json!({}))
            .unwrap()
            .as_array()
            .unwrap()
            .len(),
        arr.len(),
        "邮箱是空的：不应重复投递"
    );
    let again = h.event_stats("com.example.flood").unwrap();
    assert_eq!(again.delivered, stats.delivered);
    h.deactivate("com.example.flood").unwrap();
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn iris_on_rejects_undeclared_event_and_counts_handler_errors() {
    let dir = temp_plugin("events-on");
    let spec = spec_with_events(
        &dir,
        "com.example.on",
        r#"
export function activate() {
  try { iris.on("doc.changed", () => {}); return "no-throw"; }
  catch (e) { globalThis.__err = String(e && e.message || e); }
  iris.on("index.progress", () => { throw new Error("handler boom"); });
  iris.on("index.progress", (e) => { globalThis.__ok = (globalThis.__ok || 0) + 1; });
}
export function invoke(method) {
  if (method === "err") return globalThis.__err || null;
  if (method === "ok") return globalThis.__ok || 0;
  return null;
}
"#,
        &["index.progress"],
    );
    let h = host();
    h.activate(spec).unwrap();
    assert!(
        h.invoke("com.example.on", "err", json!({}))
            .unwrap()
            .as_str()
            .unwrap()
            .contains("未在 manifest.events 声明")
    );
    h.emit_event(
        "index.progress",
        &json!({"done": 1, "total": 2, "runId": "r"}),
    );
    let ok = h.invoke("com.example.on", "ok", json!({})).unwrap();
    assert_eq!(ok, json!(1), "一个 handler 抛错不应影响同一事件的其他订阅");
    let stats: EventStats = h.event_stats("com.example.on").unwrap();
    assert_eq!(stats.handler_errors, 1);
    assert_eq!(stats.delivered, 1);
    assert_eq!(stats.handler_timeouts, 0);
    h.deactivate("com.example.on").unwrap();
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn deactivated_plugin_mailbox_is_cleared_and_receives_no_replay() {
    let dir = temp_plugin("events-clear");
    let spec = spec_with_events(
        &dir,
        "com.example.clear",
        r#"
let n = 0;
export function activate() { iris.on("index.progress", () => { n += 1; }); }
export function invoke(method) { if (method === "n") return n; return null; }
"#,
        &["index.progress"],
    );
    let h = host();
    h.activate(spec).unwrap();
    h.emit_event(
        "index.progress",
        &json!({"done": 1, "total": 1, "runId": "r"}),
    );
    h.invoke("com.example.clear", "n", json!({})).unwrap();
    h.deactivate("com.example.clear").unwrap();
    // 停用后事件不入新实例的邮箱：新实例（同一 plugin id）的计数从 0 起。
    h.activate(spec_with_events(
        &dir,
        "com.example.clear",
        r#"
let n = 0;
export function activate() { iris.on("index.progress", () => { n += 1; }); }
export function invoke(method) { if (method === "n") return n; return null; }
"#,
        &["index.progress"],
    ))
    .unwrap();
    assert_eq!(
        h.invoke("com.example.clear", "n", json!({})).unwrap(),
        json!(0)
    );
    h.emit_event(
        "index.progress",
        &json!({"done": 2, "total": 2, "runId": "r2"}),
    );
    assert_eq!(
        h.invoke("com.example.clear", "n", json!({})).unwrap(),
        json!(1)
    );
    h.deactivate("com.example.clear").unwrap();
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn event_handler_timeout_is_counted_without_blocking_other_subscribers() {
    let dir = temp_plugin("events-timeout");
    let spec = spec_with_events(
        &dir,
        "com.example.slowhandler",
        r#"
let fast = 0;
export function activate() {
  iris.on("index.progress", () => { while (true) {} });
  iris.on("index.progress", () => { fast += 1; });
  iris.on("index.progress", () => { fast += 1; });
}
export function invoke(method) { if (method === "fast") return fast; return null; }
"#,
        &["index.progress"],
    );
    let h = host();
    h.activate(spec).unwrap();
    let started = Instant::now();
    h.emit_event(
        "index.progress",
        &json!({"done": 1, "total": 1, "runId": "r"}),
    );
    let n = h
        .invoke("com.example.slowhandler", "fast", json!({}))
        .unwrap();
    let stats = h.event_stats("com.example.slowhandler").unwrap();
    // 第一个 handler 死循环被 1 s 期限打断；后面的两个 handler 仍执行。
    assert!(
        started.elapsed() < Duration::from_secs(6),
        "1 s 期限应尽快生效：{:?}",
        started.elapsed()
    );
    assert_eq!(stats.handler_timeouts, 1, "{stats:?}");
    assert_eq!(
        stats.delivered, 2,
        "超时后同一事件的其它两个 handler 仍应收到：{stats:?}"
    );
    // 两个没抛错的 handler 各加 1；死循环那个被 1 s 期限打断、没有累加机会（在 while 前没加）。
    assert_eq!(n, json!(2), "超时之后同一事件的其它 handler 仍应收到");
    h.deactivate("com.example.slowhandler").unwrap();
    let _ = std::fs::remove_dir_all(&dir);
}

// —— M6-8G 复核：早退路径上的 Persistent 清理 ——
//
// `iris.on` 登记的回调与未落定的 `iris.call` 都是 Persistent。入口求值 / `activate()` 中途
// 失败时若不清掉，它们会跨过 `JS_FreeRuntime`，QuickJS 断言 `gc_obj_list` 非空而 abort
// 整个进程（不是可捕获的 Rust panic）。

#[test]
fn plugin_that_registers_iris_on_then_throws_during_eval_does_not_abort() {
    let dir = temp_plugin("events-early-eval-error");
    let spec = spec_with_events(
        &dir,
        "com.example.evalboom",
        r#"
iris.on("index.progress", () => {});
throw new Error("eval boom");
export function activate() {}
"#,
        &["index.progress"],
    );
    let h = host();
    let err = h.activate(spec).unwrap_err();
    assert!(matches!(err, PluginRuntimeError::Activation(_)), "{err:?}");
    assert!(!h.is_active("com.example.evalboom"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn plugin_that_registers_iris_on_then_throws_in_activate_does_not_abort() {
    let dir = temp_plugin("events-activate-error");
    let spec = spec_with_events(
        &dir,
        "com.example.actboom",
        r#"
export function activate() {
  iris.on("index.progress", () => {});
  throw new Error("activate boom");
}
"#,
        &["index.progress"],
    );
    let h = host();
    let err = h.activate(spec).unwrap_err();
    assert!(matches!(err, PluginRuntimeError::Activation(_)), "{err:?}");
    assert!(!h.is_active("com.example.actboom"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn pending_host_call_at_activation_failure_does_not_abort_runtime() {
    let dir = temp_plugin("pending-early-error");
    let spec = spec_for(
        &dir,
        "com.example.pendingboom",
        "entry.js",
        r#"
export function activate() {
  iris.call("noop", null);
  throw new Error("pending boom");
}
"#,
    );
    let h = host();
    let err = h.activate(spec).unwrap_err();
    assert!(matches!(err, PluginRuntimeError::Activation(_)), "{err:?}");
    assert!(!h.is_active("com.example.pendingboom"));
    let _ = std::fs::remove_dir_all(&dir);
}

// —— M6-8G 复核：`await` 之后的微任务续体同样受期限约束 ——
//
// `ctx.drain_jobs()` 跑的 `.then` / `await` 续体也在 QuickJS 里执行，但旧实现把
// `invoke_deadline` 清成 0 后再 drain：`async () => { await 0; while (true) {} }`
// 的 handler 会让插件线程永久卡住，之后任何 invoke 都不再返回（3 s 渲染期限也绕过）。

#[test]
fn event_handler_that_spins_in_a_microtask_is_bounded() {
    let dir = temp_plugin("events-async-timeout");
    let spec = spec_with_events(
        &dir,
        "com.example.asyncspin",
        r#"
export function activate() {
  iris.on("index.progress", async () => { await 0; while (true) {} });
}
export function invoke(method) { if (method === "ok") return true; return null; }
"#,
        &["index.progress"],
    );
    let h = host();
    h.activate(spec).unwrap();
    let started = Instant::now();
    h.emit_event(
        "index.progress",
        &json!({"done": 1, "total": 1, "runId": "r"}),
    );
    let ok = h.invoke("com.example.asyncspin", "ok", json!({}));
    assert!(
        started.elapsed() < Duration::from_secs(6),
        "async handler 的微任务续体必须在期限内被打断：{:?}",
        started.elapsed()
    );
    assert_eq!(ok.unwrap(), json!(true));
    let stats = h.event_stats("com.example.asyncspin").unwrap();
    assert!(
        stats.handler_timeouts >= 1,
        "微任务续体到期应计入 handler_timeouts：{stats:?}"
    );
    h.deactivate("com.example.asyncspin").unwrap();
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn microtask_left_by_invoke_is_bounded_and_later_invokes_still_work() {
    let dir = temp_plugin("invoke-async-timeout");
    let spec = spec_for(
        &dir,
        "com.example.thenspin",
        "entry.js",
        r#"
export function invoke(method) {
  if (method === "spin") {
    Promise.resolve().then(() => { while (true) {} });
    return "queued";
  }
  return "ok";
}
"#,
    );
    let h = host();
    h.activate(spec).unwrap();
    let started = Instant::now();
    let first = h.invoke("com.example.thenspin", "spin", json!({}));
    assert!(
        first.is_ok(),
        "同步部分已返回，微任务续体属于后续推进：{first:?}"
    );
    let second = h.invoke("com.example.thenspin", "ping", json!({}));
    assert!(
        started.elapsed() < Duration::from_secs(5),
        "遗留的微任务死循环必须在期限内被打断：{:?}",
        started.elapsed()
    );
    assert_eq!(
        second.unwrap(),
        json!("ok"),
        "打断后续体后线程仍应服务 invoke"
    );
    h.deactivate("com.example.thenspin").unwrap();
    let _ = std::fs::remove_dir_all(&dir);
}

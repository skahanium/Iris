//! M6-8C 运行时与异步桥测试（每插件一线程一运行时；宿主 API 全异步带超时）。

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use iris_plugin_host::{
    ContributionSet, HostApi, HostCallError, HostRequest, PluginHost, PluginRuntimeError,
    PluginSpec,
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

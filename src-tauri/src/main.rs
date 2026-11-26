//! Iris 外壳入口（Tauri 2）。所有写操作经内核命令；本进程不直接触碰 vault（S1 起）。

mod ipc;

fn main() {
    let _ = tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("iris_core=info")),
        )
        .with_target(false)
        .try_init();

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(ipc::AppState::new())
        .invoke_handler(tauri::generate_handler![
            ipc::command_execute,
            ipc::command_list,
            ipc::doc_read
        ])
        .run(tauri::generate_context!())
        .expect("error while running Iris");
}

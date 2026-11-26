//! Iris 外壳入口（Tauri 2）。所有写操作经内核命令；本进程不直接触碰 vault（S1 起）。

mod ipc;

fn main() {
    let _ = tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("iris_core=warn")),
        )
        .with_target(false)
        .try_init();

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(ipc::AppState::new())
        .setup(|app| {
            use tauri::Manager;
            let state = app.state::<ipc::AppState>();
            ipc::attach_event_bridge(app.handle().clone(), &state);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            ipc::command_execute,
            ipc::command_list,
            ipc::doc_read,
            ipc::index_status,
            ipc::doc_list,
            ipc::index_errors
        ])
        .run(tauri::generate_context!())
        .expect("error while running Iris");
}

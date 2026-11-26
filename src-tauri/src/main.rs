//! Iris 外壳入口（Tauri 2）。所有写操作经内核命令；本进程不直接触碰 vault（S1 起）。

mod audit;
mod ipc;

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(ipc::AppState::new())
        .setup(|app| {
            use tauri::Manager;
            // 审计落盘（S5 §4.7）：write 事件 JSONL 进应用日志目录，绝不进 vault
            let log_dir = app
                .path()
                .app_log_dir()
                .unwrap_or_else(|_| std::path::PathBuf::from("."));
            std::fs::create_dir_all(&log_dir).ok();
            if let Some(guard) = audit::init_tracing(&log_dir) {
                app.manage(guard);
            }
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

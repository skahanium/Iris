//! Iris 外壳入口（Tauri 2）。所有写操作经内核命令；本进程不直接触碰 vault（S1 起）。

mod audit;
mod ipc;
mod safe_mode;
mod secrets;

fn main() {
    if std::env::var("IRIS_SAFE_MODE").is_ok_and(|v| v == "1")
        || std::env::args().any(|a| a == "--safe-mode")
    {
        eprintln!("安全模式：本次启动不激活任何插件（--safe-mode / IRIS_SAFE_MODE=1）");
    }
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(ipc::AppState::new())
        .setup(|app| {
            use tauri::Manager;
            // 审计落盘（S5 §4.7）：write 事件 JSONL 进应用日志目录，绝不进 vault
            let configured_log_dir = std::env::var_os("IRIS_AUDIT_DIR")
                .map(std::path::PathBuf::from)
                .filter(|p| p.is_absolute());
            let log_dir = match configured_log_dir {
                Some(dir) => Ok(dir),
                None => app.path().app_log_dir(),
            };
            // 插件授权存宿主 app data（M6-8B）：绝不进 vault、不进 .iris。
            if let Ok(dir) = app.path().app_data_dir()
                && let Err(e) = iris_core::plugin::grants::init_app_data_dir(dir)
            {
                eprintln!("插件授权目录初始化失败：{e}");
            }
            // M6-8H：「下次以安全模式启动」标记在启动时一次性消费（须在 app data 就绪之后）。
            if let Some(dir) = iris_core::plugin::grants::app_data_dir()
                && safe_mode::consume(dir)
            {
                app.state::<ipc::AppState>().enter_safe_mode();
                eprintln!("安全模式：本次启动不激活任何插件（「下次以安全模式启动」标记已消费）");
            }
            match log_dir {
                Ok(log_dir) => {
                    if std::fs::create_dir_all(&log_dir).is_ok()
                        && let Some(guard) = audit::init_tracing(&log_dir)
                    {
                        app.manage(guard);
                    }
                }
                Err(e) => {
                    // 绝不回退到当前目录：从 vault 启动时会把审计写进 vault。
                    eprintln!("审计日志目录不可用：{e}");
                }
            }
            let state = app.state::<ipc::AppState>();
            ipc::attach_event_bridge(app.handle().clone(), &state);
            // 验收专用：显式打开 Web Inspector（仅 debug 构建；release 走录像降级口径）。
            #[cfg(debug_assertions)]
            if std::env::var("IRIS_OPEN_DEVTOOLS").ok().as_deref() == Some("1")
                && let Some(window) = app.get_webview_window("main")
            {
                window.open_devtools();
            }
            // Windows 自绘标题栏（ADR-0026）：确保不挂原生菜单栏——muda 与 decorations 无耦合，
            // 只要设了应用菜单就会画出来；前端在 Windows 上不调用 setAsAppMenu，此处再兜底一次。
            #[cfg(windows)]
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.remove_menu();
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            ipc::command_execute,
            ipc::command_cancel,
            ipc::command_list,
            ipc::doc_read,
            ipc::export_assets_get,
            ipc::asset_url,
            ipc::block_get,
            ipc::block_get_by_id,
            ipc::block_at,
            ipc::outline,
            ipc::missing_assets,
            ipc::invalid_links,
            ipc::file_list,
            ipc::link_candidates,
            ipc::links_for_source,
            ipc::backlinks_for,
            ipc::properties_get,
            ipc::types_get,
            ipc::plugin_admission,
            ipc::plugin_render,
            ipc::plugin_slot_activate,
            ipc::plugin_safe_mode,
            ipc::plugin_safe_mode_apply,
            ipc::views_list,
            ipc::view_query,
            ipc::view_note_model,
            ipc::view_state_get,
            ipc::search_full_text,
            ipc::index_status,
            ipc::doc_list,
            ipc::index_errors,
            ipc::test_config,
            ipc::test_marker
        ])
        .build(tauri::generate_context!())
        .expect("error while building Iris")
        .run(|app, event| {
            // 退出时显式停用全部插件——取消插件侧在途调用与宿主侧在途长任务
            // （`HostApi::cancel_plugin`）、join 线程、回收运行时。
            if let tauri::RunEvent::Exit = event {
                use tauri::Manager;
                let state = app.state::<ipc::AppState>();
                state.plugin_host().deactivate_all();
            }
        });
}

//! Iris 外壳入口（Tauri 2）。所有写操作经内核命令；本进程不直接触碰 vault（S1 起）。

mod ipc;

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            ipc::command_execute,
            ipc::command_list,
            ipc::doc_read
        ])
        .run(tauri::generate_context!())
        .expect("error while running Iris");
}

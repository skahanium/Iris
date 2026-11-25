//! Iris 外壳入口（Tauri 2）。所有写操作经内核命令；本进程不直接触碰 vault（S1 起）。

mod ipc;

fn main() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            ipc::command_execute,
            ipc::command_list
        ])
        .run(tauri::generate_context!())
        .expect("error while running Iris");
}

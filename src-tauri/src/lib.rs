pub mod application;
pub mod domain;
pub mod infrastructure;
pub mod interfaces;

use crate::infrastructure::config::LocalConfig;
use crate::interfaces::commands::AppState;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let config = LocalConfig::load_or_default();
    let state =
        AppState::from_config(&config).expect("failed to initialize Kleiber local SQLite database");

    tauri::Builder::default()
        .manage(state)
        .invoke_handler(tauri::generate_handler![
            interfaces::commands::get_health,
            interfaces::commands::recommend_routing,
            interfaces::commands::cmd_list_projects,
            interfaces::commands::cmd_register_project,
            interfaces::commands::cmd_change_project_phase,
            interfaces::commands::cmd_list_tasks,
            interfaces::commands::cmd_create_task,
            interfaces::commands::cmd_move_task,
            interfaces::commands::cmd_block_task,
            interfaces::commands::cmd_unblock_task,
            interfaces::commands::cmd_import_tasks,
            interfaces::commands::cmd_read_memory,
            interfaces::commands::cmd_save_memory,
            interfaces::commands::cmd_export_kanban,
            interfaces::commands::cmd_prepare_task_launch,
            interfaces::commands::cmd_launch_task_session,
            interfaces::commands::cmd_list_sessions,
            interfaces::commands::cmd_read_session_logs,
            interfaces::commands::cmd_tmux_capture_pane,
            interfaces::commands::cmd_tmux_send_keys,
        ])
        .run(tauri::generate_context!())
        .expect("failed to launch Kleiber");
}

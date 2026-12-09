pub mod application;
pub mod domain;
pub mod infrastructure;
pub mod interfaces;

use std::thread;
use std::time::Duration;

use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{Emitter, Manager};
use tauri_plugin_notification::NotificationExt;

use crate::application::sessions::{DetachedSessionEvent, DetachedSessionTracker};
use crate::infrastructure::agents::pty::{PtyExitEvent, PtyNeedsInputEvent};
use crate::infrastructure::config::LocalConfig;
use crate::infrastructure::shell_env;
use crate::interfaces::commands::AppState;

fn focus_main_window(app: &tauri::AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

/// Makes agent CLIs resolvable when launched from Finder; must run before any thread spawns.
fn restore_search_path() {
    let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/zsh".to_string());
    let login = shell_env::read_login_path(&shell, std::time::Duration::from_secs(3));
    let current = std::env::var("PATH").unwrap_or_default();
    let home = dirs::home_dir();
    std::env::set_var(
        "PATH",
        shell_env::merge_search_path(login.as_deref(), &current, home.as_deref()),
    );
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    restore_search_path();
    let config = LocalConfig::load_or_default();
    let state =
        AppState::from_config(&config).expect("failed to initialize Kleiber local SQLite database");

    tauri::Builder::default()
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(state)
        .setup(|app| {
            let show_item = MenuItem::with_id(app, "show", "Show Kleiber", true, None::<&str>)?;
            let quit_item = MenuItem::with_id(app, "quit", "Quit Kleiber", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&show_item, &quit_item])?;

            let mut builder = TrayIconBuilder::new()
                .menu(&menu)
                .tooltip("Kleiber — Multi-Agent Orchestrator")
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "show" => focus_main_window(app),
                    "quit" => app.exit(0),
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        focus_main_window(tray.app_handle());
                    }
                });

            if let Some(icon) = app.default_window_icon().cloned() {
                builder = builder.icon(icon);
            }
            let _ = builder.build(app)?;

            let app_handle = app.handle().clone();
            thread::spawn(move || {
                let mut tracker = DetachedSessionTracker::default();
                loop {
                    thread::sleep(Duration::from_secs(2));
                    let state = app_handle.state::<AppState>();
                    if let Ok(events) = state.poll_detached_events(&mut tracker) {
                        for event in events {
                            match event {
                                DetachedSessionEvent::NeedsInput {
                                    tmux_session,
                                    reason,
                                } => {
                                    let _ = app_handle.emit(
                                        "pty-needs-input",
                                        PtyNeedsInputEvent {
                                            session: tmux_session,
                                            reason: reason.clone(),
                                        },
                                    );
                                    let _ = app_handle
                                        .notification()
                                        .builder()
                                        .title("Kleiber")
                                        .body(&reason)
                                        .show();
                                }
                                DetachedSessionEvent::Exited { tmux_session } => {
                                    let _ = app_handle.emit(
                                        "pty-exit",
                                        PtyExitEvent {
                                            session: tmux_session,
                                        },
                                    );
                                }
                            }
                        }
                    }
                }
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            interfaces::commands::get_health,
            interfaces::commands::recommend_routing,
            interfaces::commands::cmd_list_projects,
            interfaces::commands::cmd_register_project,
            interfaces::commands::cmd_onboard_workspace,
            interfaces::commands::cmd_pick_workspace_directory,
            interfaces::commands::cmd_change_project_phase,
            interfaces::commands::cmd_list_tasks,
            interfaces::commands::cmd_create_task,
            interfaces::commands::cmd_triage_task_turn,
            interfaces::commands::cmd_move_task,
            interfaces::commands::cmd_block_task,
            interfaces::commands::cmd_unblock_task,
            interfaces::commands::cmd_import_tasks,
            interfaces::commands::cmd_read_memory,
            interfaces::commands::cmd_bootstrap_memory,
            interfaces::commands::cmd_save_memory,
            interfaces::commands::cmd_export_kanban,
            interfaces::commands::cmd_prepare_task_launch,
            interfaces::commands::cmd_launch_task_session,
            interfaces::commands::cmd_list_sessions,
            interfaces::commands::cmd_read_session_logs,
            interfaces::commands::cmd_tmux_capture_pane,
            interfaces::commands::cmd_tmux_send_keys,
            interfaces::commands::cmd_tmux_send_literal,
            interfaces::commands::cmd_tmux_send_special_key,
            interfaces::commands::cmd_tmux_resize,
            interfaces::commands::cmd_pty_attach,
            interfaces::commands::cmd_pty_write,
            interfaces::commands::cmd_pty_resize,
            interfaces::commands::cmd_pty_detach,
            interfaces::commands::cmd_check_providers_readiness,
            interfaces::commands::cmd_pty_attach_signin,
            interfaces::commands::cmd_open_external_url,
            interfaces::commands::cmd_check_update,
            interfaces::commands::cmd_install_update,
            interfaces::commands::cmd_tmux_open_in_terminal,
            interfaces::commands::cmd_get_settings,
            interfaces::commands::cmd_save_settings,
            interfaces::commands::cmd_get_appearance,
            interfaces::commands::cmd_save_appearance,
            interfaces::commands::cmd_list_system_fonts,
            interfaces::commands::cmd_list_quotas,
            interfaces::commands::cmd_sync_live_quotas,
            interfaces::commands::cmd_set_provider_quota,
            interfaces::commands::cmd_failover_session,
            interfaces::commands::cmd_verify_session_gate,
            interfaces::commands::cmd_run_autonomous_batch,
            interfaces::commands::cmd_get_telemetry_overview,
            interfaces::commands::cmd_evaluate_proposals,
            interfaces::commands::cmd_decide_proposal,
            interfaces::commands::cmd_sync_project_skills,
        ])
        .run(tauri::generate_context!())
        .expect("failed to launch Kleiber");
}

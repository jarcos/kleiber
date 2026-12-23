pub mod application;
pub mod domain;
pub mod infrastructure;
pub mod interfaces;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use tauri::menu::{Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{Emitter, Manager};
use tauri_plugin_notification::NotificationExt;

use crate::application::sessions::{DetachedSessionEvent, DetachedSessionTracker};
use crate::infrastructure::agents::pty::{PtyExitEvent, PtyNeedsInputEvent};
use crate::infrastructure::config::LocalConfig;
use crate::infrastructure::notifications::fanout::CallbackNotifier;
use crate::infrastructure::shell_env;
use crate::interfaces::commands::{AppState, GOD_MODE_CHANGED_EVENT};

fn focus_main_window(app: &tauri::AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

/// The default macOS menu minus "Close Window": ⌘W belongs to the webview's tabs.
fn app_menu(app: &tauri::AppHandle) -> tauri::Result<Menu<tauri::Wry>> {
    let separator = PredefinedMenuItem::separator(app)?;
    let application = Submenu::with_items(
        app,
        "Kleiber",
        true,
        &[
            &PredefinedMenuItem::about(app, None, None)?,
            &separator,
            &PredefinedMenuItem::services(app, None)?,
            &separator,
            &PredefinedMenuItem::hide(app, None)?,
            &PredefinedMenuItem::hide_others(app, None)?,
            &PredefinedMenuItem::show_all(app, None)?,
            &separator,
            &PredefinedMenuItem::quit(app, None)?,
        ],
    )?;
    let edit = Submenu::with_items(
        app,
        "Edit",
        true,
        &[
            &PredefinedMenuItem::undo(app, None)?,
            &PredefinedMenuItem::redo(app, None)?,
            &separator,
            &PredefinedMenuItem::cut(app, None)?,
            &PredefinedMenuItem::copy(app, None)?,
            &PredefinedMenuItem::paste(app, None)?,
            &PredefinedMenuItem::select_all(app, None)?,
        ],
    )?;
    let view = Submenu::with_items(
        app,
        "View",
        true,
        &[&PredefinedMenuItem::fullscreen(app, None)?],
    )?;
    let window = Submenu::with_items(
        app,
        "Window",
        true,
        &[
            &PredefinedMenuItem::minimize(app, None)?,
            &PredefinedMenuItem::maximize(app, None)?,
        ],
    )?;
    Menu::with_items(app, &[&application, &edit, &view, &window])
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

/// Gives every child process (Orchestrator runs, a new tmux server) a UTF-8 character locale;
/// must run before any thread spawns.
fn restore_utf8_locale() {
    if shell_env::process_needs_utf8_ctype() {
        std::env::remove_var("LC_ALL");
        std::env::set_var("LC_CTYPE", shell_env::FALLBACK_CTYPE);
    }
}

/// God Mode runtime: ticks the scheduler, runs each dispatched task on its own worker thread,
/// and mirrors the status in the tray menu, tooltip, and a `god-mode-changed` UI event.
fn spawn_god_mode_scheduler(
    app_handle: tauri::AppHandle,
    status_item: MenuItem<tauri::Wry>,
    tray: tauri::tray::TrayIcon,
) {
    thread::spawn(move || {
        let mut last_headline = String::new();
        let supervising_manual = Arc::new(AtomicBool::new(false));
        loop {
            thread::sleep(Duration::from_secs(3));
            let state = app_handle.state::<AppState>();
            if state.god_mode_is_enabled() {
                if let Ok(launches) = state.god_mode_tick() {
                    for launch in launches {
                        let worker_handle = app_handle.clone();
                        thread::spawn(move || {
                            let worker_state = worker_handle.state::<AppState>();
                            let _ = worker_state.god_mode_run(&launch);
                            if let Ok(snapshot) = worker_state.god_mode_snapshot() {
                                let _ = worker_handle.emit(GOD_MODE_CHANGED_EVENT, &snapshot);
                            }
                        });
                    }
                }
                if supervising_manual
                    .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
                    .is_ok()
                {
                    let sup_handle = app_handle.clone();
                    let sup_flag = supervising_manual.clone();
                    thread::spawn(move || {
                        let sup_state = sup_handle.state::<AppState>();
                        let changed = sup_state
                            .god_mode_supervise_manual()
                            .map(|actions| !actions.is_empty())
                            .unwrap_or(false);
                        sup_flag.store(false, Ordering::SeqCst);
                        if changed {
                            if let Ok(snapshot) = sup_state.god_mode_snapshot() {
                                let _ = sup_handle.emit(GOD_MODE_CHANGED_EVENT, &snapshot);
                            }
                        }
                    });
                }
            }
            if let Ok(snapshot) = state.god_mode_snapshot() {
                let headline = snapshot.headline();
                if headline != last_headline {
                    let _ = status_item.set_text(&headline);
                    let _ = tray.set_tooltip(Some(format!("Kleiber — {headline}")));
                    let _ = app_handle.emit(GOD_MODE_CHANGED_EVENT, &snapshot);
                    last_headline = headline;
                }
            }
        }
    });
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    restore_search_path();
    restore_utf8_locale();
    let config = LocalConfig::load_or_default();
    let state =
        AppState::from_config(&config).expect("failed to initialize Kleiber local SQLite database");
    // Autonomous sessions cannot survive a restart; God Mode itself always starts off.
    let _ = state.reconcile_on_startup();

    tauri::Builder::default()
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(state)
        .menu(app_menu)
        .setup(|app| {
            let show_item = MenuItem::with_id(app, "show", "Show Kleiber", true, None::<&str>)?;
            let quit_item = MenuItem::with_id(app, "quit", "Quit Kleiber", true, None::<&str>)?;
            let god_mode_item =
                MenuItem::with_id(app, "god_mode_toggle", "God Mode: Off", true, None::<&str>)?;
            let stop_all_item = MenuItem::with_id(
                app,
                "god_mode_stop_all",
                "Stop All God Mode Sessions",
                true,
                None::<&str>,
            )?;
            let menu = Menu::with_items(
                app,
                &[&show_item, &god_mode_item, &stop_all_item, &quit_item],
            )?;

            let mut builder = TrayIconBuilder::new()
                .menu(&menu)
                .tooltip("Kleiber — Multi-Agent Orchestrator")
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "show" => focus_main_window(app),
                    "quit" => app.exit(0),
                    "god_mode_toggle" => {
                        let state = app.state::<AppState>();
                        let next = !state.god_mode_is_enabled();
                        if let Ok(snapshot) = state.set_god_mode_enabled(next) {
                            let _ = app.emit(GOD_MODE_CHANGED_EVENT, &snapshot);
                        }
                    }
                    "god_mode_stop_all" => {
                        let state = app.state::<AppState>();
                        let _ = state.god_mode_stop_all();
                        if let Ok(snapshot) = state.god_mode_snapshot() {
                            let _ = app.emit(GOD_MODE_CHANGED_EVENT, &snapshot);
                        }
                    }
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
            let tray = builder.build(app)?;

            let notify_handle = app.handle().clone();
            app.state::<AppState>()
                .attach_desktop_notifier(Arc::new(CallbackNotifier::new(Box::new(
                    move |title, body| {
                        let _ = notify_handle
                            .notification()
                            .builder()
                            .title(title)
                            .body(body)
                            .show();
                    },
                ))));

            spawn_god_mode_scheduler(app.handle().clone(), god_mode_item, tray);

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
            interfaces::commands::cmd_preview_conventions,
            interfaces::commands::cmd_refresh_conventions,
            interfaces::commands::cmd_register_project,
            interfaces::commands::cmd_onboard_workspace,
            interfaces::commands::cmd_pick_workspace_directory,
            interfaces::commands::cmd_change_project_phase,
            interfaces::commands::cmd_list_tasks,
            interfaces::commands::cmd_create_task,
            interfaces::commands::cmd_delete_task,
            interfaces::commands::cmd_reorder_tasks,
            interfaces::commands::cmd_remove_task_attachment,
            interfaces::commands::cmd_preview_image_sources,
            interfaces::commands::cmd_task_attachment_preview,
            interfaces::commands::cmd_pick_image_files,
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
            interfaces::commands::cmd_write_clipboard_text,
            interfaces::commands::cmd_check_update,
            interfaces::commands::cmd_install_update,
            interfaces::commands::cmd_tmux_open_in_terminal,
            interfaces::commands::cmd_get_settings,
            interfaces::commands::cmd_save_settings,
            interfaces::commands::cmd_get_mcp_catalog,
            interfaces::commands::cmd_register_mcp_server,
            interfaces::commands::cmd_remove_mcp_server,
            interfaces::commands::cmd_save_mcp_catalog,
            interfaces::commands::cmd_get_appearance,
            interfaces::commands::cmd_save_appearance,
            interfaces::commands::cmd_get_layout,
            interfaces::commands::cmd_save_layout,
            interfaces::commands::cmd_list_system_fonts,
            interfaces::commands::cmd_list_quotas,
            interfaces::commands::cmd_sync_live_quotas,
            interfaces::commands::cmd_set_provider_quota,
            interfaces::commands::cmd_failover_session,
            interfaces::commands::cmd_verify_session_gate,
            interfaces::commands::cmd_run_autonomous_batch,
            interfaces::commands::cmd_god_mode_overview,
            interfaces::commands::cmd_set_god_mode_enabled,
            interfaces::commands::cmd_set_god_mode_limit,
            interfaces::commands::cmd_god_mode_stop_all,
            interfaces::commands::cmd_god_mode_suspend_session,
            interfaces::commands::cmd_answer_input_request,
            interfaces::commands::cmd_set_project_god_mode_excluded,
            interfaces::commands::cmd_read_lead_thread,
            interfaces::commands::cmd_save_lead_thread,
            interfaces::commands::cmd_send_lead_message,
            interfaces::commands::cmd_failover_lead,
            interfaces::commands::cmd_report_subagent_to_lead,
            interfaces::commands::cmd_get_telemetry_overview,
            interfaces::commands::cmd_evaluate_proposals,
            interfaces::commands::cmd_decide_proposal,
            interfaces::commands::cmd_sync_project_skills,
            interfaces::commands::cmd_migrate_project_handoffs,
        ])
        .run(tauri::generate_context!())
        .expect("failed to launch Kleiber");
}

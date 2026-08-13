mod admin;
mod autostart;
mod commands;
mod monitor;
mod probe;
mod process;
mod state;
mod tg;
mod update;
mod zapret_settings;

use state::{load_config, request_probe_cancel, SharedState};
use std::sync::Mutex;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{Manager, RunEvent, WindowEvent};

fn cleanup_children(app: &tauri::AppHandle) {
    let cfg = load_config();
    if let Some(state) = app.try_state::<SharedState>() {
        if let Ok(mut guard) = state.lock() {
            request_probe_cancel(&mut guard);
            guard.want_bypass = false;
            guard.want_tg = false;
            let bypass_child = if cfg.stop_bypass_on_exit {
                process::take_child(&mut guard.child)
            } else {
                None
            };
            let tg_child = if cfg.stop_tg_on_exit {
                guard.tg_child.take()
            } else {
                None
            };
            drop(guard);
            if let Some(c) = bypass_child {
                process::reap_child(c);
            }
            if cfg.stop_bypass_on_exit {
                process::kill_winws();
            }
            if let Some(mut c) = tg_child {
                let _ = c.kill();
                let _ = c.wait();
            }
            if cfg.stop_tg_on_exit {
                tg::kill_tg();
            }
            return;
        }
    }
    if cfg.stop_bypass_on_exit {
        process::kill_winws();
    }
    if cfg.stop_tg_on_exit {
        tg::kill_tg();
    }
}

fn show_main_window(app: &tauri::AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_notification::init())
        .manage(Mutex::new(state::AppState::default()) as SharedState)
        .invoke_handler(tauri::generate_handler![
            commands::get_status,
            commands::list_strategies,
            commands::get_preferred_strategy,
            commands::start_bypass,
            commands::stop_bypass,
            commands::check_updates,
            commands::apply_update,
            commands::start_probe,
            commands::is_admin,
            commands::relaunch_as_admin,
            commands::tg_get_status,
            commands::tg_start,
            commands::tg_stop,
            commands::tg_ensure,
            commands::bootstrap_on_start,
            commands::get_settings,
            commands::set_panel_settings,
            commands::set_tg_settings,
            commands::set_game_filter,
            commands::set_ipset_filter,
            commands::update_ipset_list,
            commands::get_app_version,
            commands::get_last_probe,
        ])
        .setup(|app| {
            if cfg!(debug_assertions) {
                app.handle().plugin(
                    tauri_plugin_log::Builder::default()
                        .level(log::LevelFilter::Info)
                        .build(),
                )?;
            }

            let show_i = MenuItem::with_id(app, "show", "Показать", true, None::<&str>)?;
            let quit_i = MenuItem::with_id(app, "quit", "Выход", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&show_i, &quit_i])?;

            let _tray = TrayIconBuilder::with_id("main")
                .icon(app.default_window_icon().unwrap().clone())
                .tooltip("Zapret Panel")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "show" => show_main_window(app),
                    "quit" => {
                        cleanup_children(app);
                        app.exit(0);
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
                        show_main_window(tray.app_handle());
                    }
                })
                .build(app)?;

            let cfg = load_config();
            if let Err(e) = autostart::sync_from_config(cfg.windows_autostart) {
                log::warn!("autostart sync: {e}");
            }
            monitor::start(app.handle().clone());

            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                if load_config().minimize_to_tray {
                    let _ = window.hide();
                    api.prevent_close();
                }
            }
        })
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|app, event| {
            if let RunEvent::Exit = event {
                cleanup_children(app);
            }
        });
}

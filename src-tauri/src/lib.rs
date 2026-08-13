mod admin;
mod commands;
mod probe;
mod process;
mod state;
mod tg;
mod update;
mod zapret_settings;

use state::{load_config, request_probe_cancel, SharedState};
use std::sync::Mutex;
use tauri::{Manager, RunEvent};

fn cleanup_children(app: &tauri::AppHandle) {
    let cfg = load_config();
    if let Some(state) = app.try_state::<SharedState>() {
        if let Ok(mut guard) = state.lock() {
            request_probe_cancel(&mut guard);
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

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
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
        ])
        .setup(|app| {
            if cfg!(debug_assertions) {
                app.handle().plugin(
                    tauri_plugin_log::Builder::default()
                        .level(log::LevelFilter::Info)
                        .build(),
                )?;
            }
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|app, event| {
            if let RunEvent::Exit = event {
                cleanup_children(app);
            }
        });
}

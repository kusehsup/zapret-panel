mod admin;
mod commands;
mod probe;
mod process;
mod state;
mod tg;
mod update;

use state::SharedState;
use std::sync::Mutex;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(Mutex::new(state::AppState::default()) as SharedState)
        .invoke_handler(tauri::generate_handler![
            commands::get_status,
            commands::list_strategies,
            commands::get_preferred_strategy,
            commands::start_bypass,
            commands::stop_bypass,
            commands::check_updates,
            commands::apply_update,
            commands::probe_strategies,
            commands::is_admin,
            commands::relaunch_as_admin,
            commands::tg_get_status,
            commands::tg_start,
            commands::tg_stop,
            commands::tg_ensure,
            commands::bootstrap_on_start,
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
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

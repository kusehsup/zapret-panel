mod admin;
mod autostart;
mod commands;
mod config;
mod events;
mod flowseal;
mod monitor;
mod net;
mod paths;
mod probe;
mod process;
mod state;
mod sync;
mod tg;
mod update;
mod winproc;
mod zapret_settings;

use state::{load_config, request_probe_cancel, SharedState};
use std::sync::Mutex;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{Manager, RunEvent, WindowEvent};
use tauri_plugin_log::{RotationStrategy, Target, TargetKind};

fn cleanup_children(app: &tauri::AppHandle) {
    static DONE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if DONE.swap(true, std::sync::atomic::Ordering::SeqCst) {
        return;
    }
    let cfg = load_config();
    if let Some(state) = app.try_state::<SharedState>() {
        let state = state.inner();
        {
            let mut guard = sync::lock(state);
            request_probe_cancel(&mut guard);
            guard.want_bypass = false;
            guard.want_tg = false;
        }
        if cfg.stop_bypass_on_exit {
            process::stop_all(state);
        }
        if cfg.stop_tg_on_exit {
            tg::stop(state);
        }
    }
}

fn show_main_window(app: &tauri::AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

/// Паника → запись в лог (раньше паника на главном потоке молча убивала
/// процесс, и понять причину было невозможно).
fn install_panic_hook() {
    let default = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let thread = std::thread::current();
        let name = thread.name().unwrap_or("<unnamed>");
        let bt = std::backtrace::Backtrace::force_capture();
        log::error!("PANIC в потоке «{name}»: {info}\n{bt}");
        default(info);
    }));
}

fn log_plugin() -> tauri::plugin::TauriPlugin<tauri::Wry> {
    let mut targets = vec![Target::new(TargetKind::LogDir { file_name: None })];
    if cfg!(debug_assertions) {
        targets.push(Target::new(TargetKind::Stdout));
    }
    tauri_plugin_log::Builder::default()
        .targets(targets)
        .level(log::LevelFilter::Info)
        .max_file_size(2 * 1024 * 1024)
        .rotation_strategy(RotationStrategy::KeepOne)
        .build()
}

fn build_tray(app: &tauri::App) -> tauri::Result<()> {
    let show_i = MenuItem::with_id(app, "show", "Открыть панель", true, None::<&str>)?;
    let toggle_i = MenuItem::with_id(app, "toggle", "Включить обход", true, None::<&str>)?;
    let sep = tauri::menu::PredefinedMenuItem::separator(app)?;
    let quit_i = MenuItem::with_id(app, "quit", "Выход", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&show_i, &toggle_i, &sep, &quit_i])?;
    app.manage(events::TrayToggle(toggle_i.clone()));

    let mut tray = TrayIconBuilder::with_id("main")
        .tooltip("Zapret Panel")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "show" => show_main_window(app),
            "toggle" => commands::toggle_bypass(app),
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
        });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app)?;
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    install_panic_hook();
    // После «Перезапустить от администратора» старый экземпляр ещё жив
    // несколько сотен мс — ждём его, иначе single-instance закроет нас.
    admin::wait_for_previous_instance();

    let result = tauri::Builder::default()
        // single-instance — обязательно первым.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            show_main_window(app);
        }))
        .plugin(log_plugin())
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
            commands::get_data_dir,
            commands::get_health,
            commands::check_health_now,
            commands::open_log_dir,
            commands::open_data_dir,
            commands::open_tg_link,
            commands::frontend_ready,
        ])
        .setup(|app| {
            log::info!(
                "Zapret Panel {} · данные: {} · admin: {}",
                env!("CARGO_PKG_VERSION"),
                paths::data_root().display(),
                winproc::is_elevated()
            );

            if let Err(e) = build_tray(app) {
                // Без трея жить можно — только не прятать окно при закрытии.
                log::error!("tray: {e}");
            }

            // Окно создаётся скрытым и показывается фронтом (`frontend_ready`).
            // Страховка: если фронт не отозвался — показываем сами.
            if !autostart::launched_from_autostart() {
                let handle = app.handle().clone();
                std::thread::spawn(move || {
                    std::thread::sleep(std::time::Duration::from_secs(6));
                    if let Some(w) = handle.get_webview_window("main") {
                        if !w.is_visible().unwrap_or(true) {
                            log::warn!("фронт не сообщил о готовности — показываю окно");
                            let _ = w.show();
                        }
                    }
                });
            }

            std::thread::spawn(|| {
                update::cleanup_leftovers();
                if let Err(e) = autostart::sync_from_config(load_config().windows_autostart) {
                    log::warn!("autostart sync: {e}");
                }
            });
            monitor::start(app.handle().clone());
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                let has_tray = window.app_handle().tray_by_id("main").is_some();
                if has_tray && load_config().minimize_to_tray {
                    let _ = window.hide();
                    api.prevent_close();
                }
            }
        })
        .build(tauri::generate_context!());

    let app = match result {
        Ok(app) => app,
        Err(e) => {
            log::error!("Не удалось запустить приложение: {e}");
            winproc::error_box(
                "Zapret Panel",
                &format!(
                    "Не удалось запустить Zapret Panel:\n\n{e}\n\n\
                     Если ошибка про WebView2 — установите Microsoft Edge WebView2 Runtime."
                ),
            );
            std::process::exit(1);
        }
    };

    app.run(|app, event| {
        if let RunEvent::Exit = event {
            cleanup_children(app);
        }
    });
}

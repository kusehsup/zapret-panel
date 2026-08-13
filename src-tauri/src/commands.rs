use crate::admin;
use crate::process::{
    list_strategies as list_strategies_inner, reap_child, start_strategy, sync_child, take_child,
};
use crate::probe;
use crate::state::{
    ensure_tg_secret, load_config, refresh_local_version, request_probe_cancel, status_from,
    update_config, BypassStatus, PanelSettingsPatch, ProbeResult, SettingsSnapshot, SharedState,
    StrategyInfo, TgSettingsPatch, TgStatus, UpdateInfo,
};
use crate::tg;
use crate::update;
use crate::zapret_settings;
use serde::Serialize;
use std::thread;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, State};

#[derive(Debug, Clone, Serialize)]
pub struct BootstrapResult {
    pub elevated: bool,
    pub has_strategies: bool,
    pub needs_probe: bool,
    pub needs_deps: bool,
    pub strategy_id: Option<String>,
    pub tg: TgStatus,
    pub message: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ProbeDoneEvent {
    pub ok: bool,
    pub result: Option<ProbeResult>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct JobEvent {
    pub kind: String,
    pub message: String,
}

#[tauri::command]
pub fn get_app_version() -> String {
    env!("CARGO_PKG_VERSION").into()
}

#[tauri::command]
pub fn get_last_probe() -> Result<Option<ProbeResult>, String> {
    Ok(load_config().last_probe)
}

#[tauri::command]
pub fn get_status(state: State<'_, SharedState>) -> Result<BypassStatus, String> {
    let mut guard = state.lock().map_err(|e| e.to_string())?;
    sync_child(&mut guard.child);
    Ok(status_from(&guard))
}

#[tauri::command]
pub fn list_strategies() -> Result<Vec<StrategyInfo>, String> {
    list_strategies_inner()
}

#[tauri::command]
pub fn get_preferred_strategy() -> Result<Option<String>, String> {
    Ok(load_config().last_good_strategy)
}

#[tauri::command]
pub fn start_bypass(
    strategy_id: String,
    app: AppHandle,
    state: State<'_, SharedState>,
) -> Result<BypassStatus, String> {
    do_start_bypass(&strategy_id, &app, &state)
}

fn do_start_bypass(
    strategy_id: &str,
    app: &AppHandle,
    state: &SharedState,
) -> Result<BypassStatus, String> {
    let was_probing = {
        let mut guard = state.lock().map_err(|e| e.to_string())?;
        let probing = guard.probing;
        if probing {
            request_probe_cancel(&mut guard);
        }
        let old = take_child(&mut guard.child);
        drop(guard);
        if let Some(c) = old {
            reap_child(c);
        }
        crate::process::kill_winws();
        probing
    };
    if was_probing {
        thread::sleep(Duration::from_millis(100));
    }

    let strategies = list_strategies_inner()?;
    let strategy = strategies
        .into_iter()
        .find(|s| s.id == strategy_id)
        .ok_or_else(|| format!("Стратегия не найдена: {strategy_id}"))?;

    let child = start_strategy(&strategy, Some(app))?;
    let mut guard = state.lock().map_err(|e| e.to_string())?;
    if let Some(prev) = take_child(&mut guard.child) {
        // Rare race: drop lock to reap, then re-lock.
        drop(guard);
        reap_child(prev);
        let mut guard = state.lock().map_err(|e| e.to_string())?;
        guard.child = Some(child);
        guard.strategy = Some(strategy.id.clone());
        guard.probing = false;
        guard.want_bypass = true;
        guard.message = format!("Запущено: {}", strategy.name);
        return Ok(status_from(&guard));
    }
    guard.child = Some(child);
    guard.strategy = Some(strategy.id.clone());
    guard.probing = false;
    guard.want_bypass = true;
    guard.message = format!("Запущено: {}", strategy.name);
    Ok(status_from(&guard))
}

#[tauri::command]
pub fn stop_bypass(state: State<'_, SharedState>) -> Result<BypassStatus, String> {
    let old = {
        let mut guard = state.lock().map_err(|e| e.to_string())?;
        request_probe_cancel(&mut guard);
        guard.want_bypass = false;
        take_child(&mut guard.child)
    };
    if let Some(c) = old {
        reap_child(c);
    }
    crate::process::kill_winws();
    let mut guard = state.lock().map_err(|e| e.to_string())?;
    guard.message = "Остановлено".into();
    Ok(status_from(&guard))
}

#[tauri::command]
pub fn check_updates(state: State<'_, SharedState>) -> Result<UpdateInfo, String> {
    let info = update::check_flowseal_update()?;
    let mut guard = state.lock().map_err(|e| e.to_string())?;
    refresh_local_version(&mut guard);
    Ok(info)
}

#[tauri::command]
pub fn apply_update(app: AppHandle, state: State<'_, SharedState>) -> Result<(), String> {
    {
        let mut guard = state.lock().map_err(|e| e.to_string())?;
        if guard.probing {
            request_probe_cancel(&mut guard);
        }
        guard.maintenance = true;
        guard.want_bypass = false;
        let old = take_child(&mut guard.child);
        guard.message = "Скачиваю Flowseal в фоне…".into();
        drop(guard);
        if let Some(c) = old {
            reap_child(c);
        }
        crate::process::kill_winws();
    }
    let _ = app.emit(
        "job",
        JobEvent {
            kind: "update".into(),
            message: "Скачиваю Flowseal…".into(),
        },
    );
    let app2 = app.clone();
    thread::spawn(move || {
        let payload = match update::apply_flowseal_update() {
            Ok(info) => {
                if let Some(state) = app2.try_state::<SharedState>() {
                    if let Ok(mut guard) = state.lock() {
                        refresh_local_version(&mut guard);
                        guard.maintenance = false;
                        guard.message = info
                            .notes
                            .clone()
                            .unwrap_or_else(|| "Flowseal обновлён".into());
                    }
                }
                JobEvent {
                    kind: "update-done".into(),
                    message: info
                        .notes
                        .unwrap_or_else(|| "Flowseal обновлён".into()),
                }
            }
            Err(e) => {
                if let Some(state) = app2.try_state::<SharedState>() {
                    if let Ok(mut guard) = state.lock() {
                        guard.maintenance = false;
                    }
                }
                JobEvent {
                    kind: "update-error".into(),
                    message: e,
                }
            }
        };
        let _ = app2.emit("job", payload);
    });
    Ok(())
}

/// Fire-and-forget probe. Result arrives via `probe-done` event.
#[tauri::command]
pub fn start_probe(app: AppHandle, state: State<'_, SharedState>) -> Result<(), String> {
    {
        let mut guard = state.lock().map_err(|e| e.to_string())?;
        if guard.probing {
            return Err("Автотест уже идёт".into());
        }
        guard.want_bypass = false;
    }

    let app2 = app.clone();
    thread::spawn(move || {
        let Some(state) = app2.try_state::<SharedState>() else {
            let _ = app2.emit(
                "probe-done",
                ProbeDoneEvent {
                    ok: false,
                    result: None,
                    error: Some("Нет state".into()),
                },
            );
            return;
        };

        let done = match probe::run_probe(app2.clone(), state.inner()) {
            Ok(result) => ProbeDoneEvent {
                ok: true,
                result: Some(result),
                error: None,
            },
            Err(e) => ProbeDoneEvent {
                ok: false,
                result: None,
                error: Some(e),
            },
        };
        let _ = app2.emit("probe-done", done);
    });

    Ok(())
}

#[tauri::command]
pub fn is_admin() -> bool {
    admin::is_elevated()
}

#[tauri::command]
pub fn relaunch_as_admin(app: AppHandle) -> Result<(), String> {
    if admin::is_elevated() {
        return Err("Уже запущено от администратора".into());
    }
    {
        if let Some(state) = app.try_state::<SharedState>() {
            if let Ok(mut guard) = state.lock() {
                request_probe_cancel(&mut guard);
                let bypass = take_child(&mut guard.child);
                let tg_child = guard.tg_child.take();
                drop(guard);
                if let Some(c) = bypass {
                    reap_child(c);
                }
                crate::process::kill_winws();
                if let Some(mut c) = tg_child {
                    let _ = c.kill();
                    let _ = c.wait();
                }
                tg::kill_tg();
            }
        }
    }
    admin::relaunch_as_admin()?;
    thread::spawn(move || {
        thread::sleep(Duration::from_millis(400));
        app.exit(0);
    });
    Ok(())
}

#[tauri::command]
pub fn tg_get_status(state: State<'_, SharedState>) -> Result<TgStatus, String> {
    tg::sync_tg_child(&state);
    Ok(tg::status_now(None))
}

#[tauri::command]
pub fn tg_start(state: State<'_, SharedState>) -> Result<TgStatus, String> {
    let old = {
        let mut guard = state.lock().map_err(|e| e.to_string())?;
        guard.tg_child.take()
    };
    if let Some(mut c) = old {
        let _ = c.kill();
        let _ = c.wait();
    }
    let mut slot = None;
    let status = tg::start_tg(&mut slot)?;
    let mut guard = state.lock().map_err(|e| e.to_string())?;
    guard.tg_child = slot;
    guard.want_tg = true;
    Ok(status)
}

#[tauri::command]
pub fn tg_stop(state: State<'_, SharedState>) -> Result<TgStatus, String> {
    let old = {
        let mut guard = state.lock().map_err(|e| e.to_string())?;
        guard.want_tg = false;
        guard.tg_child.take()
    };
    if let Some(mut c) = old {
        let _ = c.kill();
        let _ = c.wait();
    }
    tg::kill_tg();
    Ok(tg::status_now(Some("TG WS Proxy остановлен")))
}

#[tauri::command]
pub fn tg_ensure(app: AppHandle) -> Result<(), String> {
    let app2 = app.clone();
    let _ = app.emit(
        "job",
        JobEvent {
            kind: "deps".into(),
            message: "Проверяю tg-ws-proxy…".into(),
        },
    );
    thread::spawn(move || {
        let msg = match tg::ensure_installed() {
            Ok(tag) => JobEvent {
                kind: "deps-done".into(),
                message: format!("tg-ws-proxy готов ({tag})"),
            },
            Err(e) => JobEvent {
                kind: "deps-error".into(),
                message: e,
            },
        };
        let _ = app2.emit("job", msg);
    });
    Ok(())
}

/// Instant bootstrap — never downloads, never probes.
#[tauri::command]
pub fn bootstrap_on_start(
    app: AppHandle,
    state: State<'_, SharedState>,
) -> Result<BootstrapResult, String> {
    let cfg = load_config();
    let elevated = admin::is_elevated();
    let strategies = list_strategies_inner()?;
    let has_strategies = !strategies.is_empty();
    let tg_installed = tg::is_installed();
    let needs_deps = !has_strategies || !tg_installed;

    let strategy_id = cfg
        .last_good_strategy
        .as_ref()
        .and_then(|id| strategies.iter().find(|s| &s.id == id).map(|s| s.id.clone()));

    // Probe only when admin, no known-good strategy, and strategies are present.
    let needs_probe = elevated && cfg.auto_probe_on_start && strategy_id.is_none() && has_strategies;

    {
        let mut guard = state.lock().map_err(|e| e.to_string())?;
        guard.bootstrapped = true;
        guard.message = if !elevated {
            "Нужен admin для zapret".into()
        } else if strategy_id.is_some() {
            "Готов · last-good стратегия".into()
        } else if needs_probe {
            "Готов · нужен автотест".into()
        } else if needs_deps {
            "Готов · качаю зависимости в фоне".into()
        } else {
            "Готов".into()
        };
    }

    if needs_deps {
        let app2 = app.clone();
        let _ = app.emit(
            "job",
            JobEvent {
                kind: "deps".into(),
                message: "Скачиваю зависимости в фоне…".into(),
            },
        );
        thread::spawn(move || {
            if !has_strategies {
                let _ = update::apply_flowseal_update();
            }
            let _ = tg::ensure_installed();
            let _ = app2.emit(
                "job",
                JobEvent {
                    kind: "deps-done".into(),
                    message: "Зависимости готовы".into(),
                },
            );
            let _ = app2.emit("deps-ready", true);
        });
    }

    // Start TG in background so UI stays snappy.
    if cfg.tg_auto_start {
        let app2 = app.clone();
        thread::spawn(move || {
            if let Some(state) = app2.try_state::<SharedState>() {
                if let Ok(mut guard) = state.lock() {
                    match tg::start_tg(&mut guard.tg_child) {
                        Ok(_) => guard.want_tg = true,
                        Err(_) => guard.want_tg = false,
                    }
                }
            }
            let _ = app2.emit(
                "job",
                JobEvent {
                    kind: "tg".into(),
                    message: "TG WS Proxy".into(),
                },
            );
        });
    }

    let message = if !elevated {
        "Нажми Admin".into()
    } else if strategy_id.is_some() {
        "Запускаю сохранённую стратегию".into()
    } else if needs_probe {
        "Запускаю автотест в фоне".into()
    } else {
        "Готово".into()
    };

    Ok(BootstrapResult {
        elevated,
        has_strategies,
        needs_probe,
        needs_deps,
        strategy_id,
        tg: tg::status_now(None),
        message,
    })
}

fn maybe_restart_bypass(app: &AppHandle, state: &SharedState) -> Result<Option<String>, String> {
    let strategy_id = {
        let guard = state.lock().map_err(|e| e.to_string())?;
        if guard.child.is_some() || crate::process::winws_running_cached() {
            guard.strategy.clone()
        } else {
            None
        }
    };
    let Some(id) = strategy_id else {
        return Ok(None);
    };
    do_start_bypass(&id, app, state)?;
    Ok(Some(format!("Стратегия перезапущена: {id}")))
}

fn maybe_restart_tg(state: &SharedState) -> Result<Option<String>, String> {
    if !tg::tg_running_cached() && !tg::tg_process_running() {
        return Ok(None);
    }
    let old = {
        let mut guard = state.lock().map_err(|e| e.to_string())?;
        guard.tg_child.take()
    };
    if let Some(mut c) = old {
        let _ = c.kill();
        let _ = c.wait();
    }
    let mut slot = None;
    tg::start_tg(&mut slot)?;
    let mut guard = state.lock().map_err(|e| e.to_string())?;
    guard.tg_child = slot;
    guard.want_tg = true;
    Ok(Some("TG WS Proxy перезапущен".into()))
}

fn build_settings_snapshot(state: &SharedState) -> Result<SettingsSnapshot, String> {
    let cfg = load_config();
    let secret = ensure_tg_secret().unwrap_or_default();
    let bypass_running = {
        let mut guard = state.lock().map_err(|e| e.to_string())?;
        sync_child(&mut guard.child);
        guard.child.is_some() || crate::process::winws_running_cached()
    };
    Ok(SettingsSnapshot {
        auto_probe_on_start: cfg.auto_probe_on_start,
        auto_start_best: cfg.auto_start_best,
        stop_bypass_on_exit: cfg.stop_bypass_on_exit,
        stop_tg_on_exit: cfg.stop_tg_on_exit,
        minimize_to_tray: cfg.minimize_to_tray,
        tg_auto_start: cfg.tg_auto_start,
        windows_autostart: cfg.windows_autostart,
        watchdog_enabled: cfg.watchdog_enabled,
        health_check_minutes: cfg.health_check_minutes,
        tg_host: cfg.tg_host,
        tg_port: cfg.tg_port,
        tg_secret: secret,
        tg_fake_tls_domain: cfg.tg_fake_tls_domain.unwrap_or_default(),
        tg_no_cfproxy: cfg.tg_no_cfproxy,
        tg_buf_kb: cfg.tg_buf_kb,
        tg_pool_size: cfg.tg_pool_size,
        game_filter: zapret_settings::get_game_filter(),
        ipset_filter: zapret_settings::get_ipset_filter(),
        bypass_running,
        tg_running: tg::tg_running_cached(),
    })
}

#[tauri::command]
pub fn get_settings(state: State<'_, SharedState>) -> Result<SettingsSnapshot, String> {
    build_settings_snapshot(&state)
}

#[tauri::command]
pub fn set_panel_settings(
    patch: PanelSettingsPatch,
    state: State<'_, SharedState>,
) -> Result<SettingsSnapshot, String> {
    if let Some(want) = patch.windows_autostart {
        crate::autostart::set_enabled(want)?;
    }
    update_config(|cfg| {
        if let Some(v) = patch.auto_probe_on_start {
            cfg.auto_probe_on_start = v;
        }
        if let Some(v) = patch.auto_start_best {
            cfg.auto_start_best = v;
        }
        if let Some(v) = patch.stop_bypass_on_exit {
            cfg.stop_bypass_on_exit = v;
        }
        if let Some(v) = patch.stop_tg_on_exit {
            cfg.stop_tg_on_exit = v;
        }
        if let Some(v) = patch.minimize_to_tray {
            cfg.minimize_to_tray = v;
        }
        if let Some(v) = patch.tg_auto_start {
            cfg.tg_auto_start = v;
        }
        if let Some(v) = patch.windows_autostart {
            cfg.windows_autostart = v;
        }
        if let Some(v) = patch.watchdog_enabled {
            cfg.watchdog_enabled = v;
        }
        if let Some(v) = patch.health_check_minutes {
            cfg.health_check_minutes = v;
        }
    })?;
    build_settings_snapshot(&state)
}

#[tauri::command]
pub fn set_tg_settings(
    patch: TgSettingsPatch,
    state: State<'_, SharedState>,
) -> Result<SettingsSnapshot, String> {
    if let Some(secret) = patch.secret.as_ref() {
        let s = secret.trim();
        if !s.is_empty() {
            if s.len() != 32 || !s.chars().all(|c| c.is_ascii_hexdigit()) {
                return Err("Secret должен быть 32 hex-символа".into());
            }
        }
    }
    if let Some(port) = patch.port {
        if port == 0 {
            return Err("Порт TG не может быть 0".into());
        }
    }

    update_config(|cfg| {
        if let Some(host) = patch.host {
            let host = host.trim().to_string();
            cfg.tg_host = if host.is_empty() {
                "127.0.0.1".into()
            } else {
                host
            };
        }
        if let Some(port) = patch.port {
            cfg.tg_port = port;
        }
        if let Some(secret) = patch.secret {
            let s = secret.trim().to_string();
            if !s.is_empty() {
                cfg.tg_secret = Some(s);
            }
        }
        if let Some(auto) = patch.auto_start {
            cfg.tg_auto_start = auto;
        }
        if let Some(domain) = patch.fake_tls_domain {
            let d = domain.trim().to_string();
            cfg.tg_fake_tls_domain = if d.is_empty() { None } else { Some(d) };
        }
        if let Some(v) = patch.no_cfproxy {
            cfg.tg_no_cfproxy = v;
        }
        if let Some(v) = patch.buf_kb {
            cfg.tg_buf_kb = v.max(4);
        }
        if let Some(v) = patch.pool_size {
            cfg.tg_pool_size = v;
        }
    })?;

    let note = maybe_restart_tg(&state)?;
    if let Some(msg) = note {
        if let Ok(mut guard) = state.lock() {
            guard.message = msg;
        }
    }
    build_settings_snapshot(&state)
}

#[derive(Debug, Clone, Serialize)]
pub struct SettingActionResult {
    pub settings: SettingsSnapshot,
    pub message: String,
}

#[tauri::command]
pub fn set_game_filter(
    mode: String,
    app: AppHandle,
    state: State<'_, SharedState>,
) -> Result<SettingActionResult, String> {
    let mode = zapret_settings::set_game_filter(&mode)?;
    let restarted = maybe_restart_bypass(&app, &state)?;
    let settings = build_settings_snapshot(&state)?;
    Ok(SettingActionResult {
        settings,
        message: restarted.unwrap_or_else(|| format!("Game Filter: {mode}")),
    })
}

#[tauri::command]
pub fn set_ipset_filter(
    mode: String,
    app: AppHandle,
    state: State<'_, SharedState>,
) -> Result<SettingActionResult, String> {
    let mode = zapret_settings::set_ipset_filter(&mode)?;
    let restarted = maybe_restart_bypass(&app, &state)?;
    let settings = build_settings_snapshot(&state)?;
    Ok(SettingActionResult {
        settings,
        message: restarted.unwrap_or_else(|| format!("IPSet Filter: {mode}")),
    })
}

#[tauri::command]
pub fn update_ipset_list(app: AppHandle) -> Result<(), String> {
    let _ = app.emit(
        "job",
        JobEvent {
            kind: "ipset".into(),
            message: "Обновляю IPSet…".into(),
        },
    );
    let app2 = app.clone();
    thread::spawn(move || {
        let payload = match zapret_settings::update_ipset_list() {
            Ok(msg) => {
                if let Some(state) = app2.try_state::<SharedState>() {
                    let _ = maybe_restart_bypass(&app2, state.inner());
                }
                JobEvent {
                    kind: "ipset-done".into(),
                    message: msg,
                }
            }
            Err(e) => JobEvent {
                kind: "ipset-error".into(),
                message: e,
            },
        };
        let _ = app2.emit("job", payload);
    });
    Ok(())
}

//! Tauri-команды.
//!
//! Все команды `async` и выполняют работу через [`blocking`] в пуле потоков.
//! В Tauri 2 синхронные команды выполняются на главном потоке — любой
//! `taskkill`, сетевой запрос или ожидание mutex вешали окно («Не отвечает»).
//! Паника внутри команды превращается в ошибку, а не роняет приложение.

use crate::admin;
use crate::config::{validate_secret, DEFAULT_TG_PORT};
use crate::events;
use crate::paths::zapret_dir;
use crate::probe;
use crate::process::{self, find_strategy, list_strategies as list_strategies_inner, stop_all};
use crate::state::{
    ensure_tg_secret, load_config, request_probe_cancel, status_from, unix_now, update_config,
    BypassStatus, HealthSnapshot, PanelSettingsPatch, ProbeResult, SettingsSnapshot, SharedState,
    StrategyInfo, TgSettingsPatch, TgStatus, UpdateInfo,
};
use crate::sync::lock;
use crate::tg;
use crate::update;
use crate::zapret_settings;
use serde::Serialize;
use std::thread;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};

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

#[derive(Debug, Clone, Serialize)]
pub struct SettingActionResult {
    pub settings: SettingsSnapshot,
    pub message: String,
}

fn emit_job(app: &AppHandle, kind: &str, message: impl Into<String>) {
    let _ = app.emit(
        "job",
        JobEvent {
            kind: kind.into(),
            message: message.into(),
        },
    );
}

/// Выполнить блокирующую работу вне главного потока.
async fn blocking<T, F>(app: AppHandle, f: F) -> Result<T, String>
where
    T: Send + 'static,
    F: FnOnce(&AppHandle, &SharedState) -> Result<T, String> + Send + 'static,
{
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<SharedState>();
        let out = f(&app, state.inner());
        // Дедуплицировано: событие уйдёт, только если статус изменился.
        events::notify_bypass(&app, false);
        events::notify_tg(&app, false);
        out
    })
    .await
    .map_err(|e| {
        log::error!("command panicked: {e}");
        "Внутренняя ошибка панели (подробности в логе)".to_string()
    })?
}

/// Запустить фоновую задачу, логируя панику вместо тихой смерти потока.
fn spawn_job(app: &AppHandle, name: &'static str, f: impl FnOnce(AppHandle) + Send + 'static) {
    let app = app.clone();
    thread::spawn(move || {
        let handle = app.clone();
        if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(app))).is_err() {
            log::error!("фоновая задача «{name}» запаниковала");
        }
        events::notify_bypass(&handle, false);
        events::notify_tg(&handle, false);
    });
}

/// Отменить автотест и дождаться, пока его поток действительно остановится
/// (иначе он в конце убьёт только что запущенный winws).
fn cancel_probe_and_wait(state: &SharedState) {
    {
        let mut guard = lock(state);
        if !guard.probing {
            return;
        }
        request_probe_cancel(&mut guard);
    }
    let deadline = Instant::now() + Duration::from_secs(15);
    while lock(state).probing && Instant::now() < deadline {
        thread::sleep(Duration::from_millis(50));
    }
}

// ---------------------------------------------------------------------------
// Статус и стратегии
// ---------------------------------------------------------------------------

#[tauri::command]
pub fn get_app_version() -> String {
    env!("CARGO_PKG_VERSION").into()
}

#[tauri::command]
pub async fn get_last_probe() -> Result<Option<ProbeResult>, String> {
    Ok(load_config().last_probe)
}

#[tauri::command]
pub async fn get_status(app: AppHandle) -> Result<BypassStatus, String> {
    blocking(app, |_, state| {
        let mut guard = lock(state);
        process::sync_child(&mut guard.child);
        Ok(status_from(&guard))
    })
    .await
}

#[tauri::command]
pub async fn list_strategies(app: AppHandle) -> Result<Vec<StrategyInfo>, String> {
    blocking(app, |_, _| list_strategies_inner()).await
}

#[tauri::command]
pub async fn get_preferred_strategy() -> Result<Option<String>, String> {
    Ok(load_config().last_good_strategy)
}

pub fn do_start_bypass(
    strategy_id: &str,
    app: &AppHandle,
    state: &SharedState,
) -> Result<BypassStatus, String> {
    cancel_probe_and_wait(state);
    let strategy = find_strategy(strategy_id)?;
    stop_all(state);

    let child = match process::start_strategy(&strategy, Some(app), None) {
        Ok(c) => c,
        Err(e) => {
            log::warn!("start {} не удался: {e}", strategy.name);
            let mut guard = lock(state);
            guard.want_bypass = false;
            guard.message = e.clone();
            return Err(e);
        }
    };

    let old = {
        let mut guard = lock(state);
        let old = guard.child.replace(child);
        guard.strategy = Some(strategy.id.clone());
        guard.want_bypass = true;
        guard.started_at = Some(unix_now());
        guard.message = format!("Запущено: {}", strategy.name);
        log::info!("обход включён: {}", strategy.name);
        old
    };
    if let Some(c) = old {
        process::reap_child(c);
    }
    Ok(status_from(&lock(state)))
}

#[tauri::command]
pub async fn start_bypass(strategy_id: String, app: AppHandle) -> Result<BypassStatus, String> {
    blocking(app, move |app, state| {
        let status = do_start_bypass(&strategy_id, app, state)?;
        schedule_health_check(app);
        Ok(status)
    })
    .await
}

/// Проверка доступности через несколько секунд после запуска — чтобы на
/// главном экране сразу было видно, помогла ли стратегия.
fn schedule_health_check(app: &AppHandle) {
    spawn_job(app, "health-after-start", |app| {
        thread::sleep(Duration::from_secs(4));
        let state = app.state::<SharedState>();
        let running = {
            let g = lock(state.inner());
            g.want_bypass && !g.probing
        };
        if running {
            crate::monitor::run_health_check(&app, state.inner());
        }
    });
}

#[tauri::command]
pub async fn stop_bypass(app: AppHandle) -> Result<BypassStatus, String> {
    blocking(app, |_, state| {
        lock(state).want_bypass = false;
        cancel_probe_and_wait(state);
        stop_all(state);
        let mut guard = lock(state);
        guard.want_bypass = false;
        guard.started_at = None;
        guard.message = "Остановлено".into();
        Ok(status_from(&guard))
    })
    .await
}

// ---------------------------------------------------------------------------
// Обновление Flowseal
// ---------------------------------------------------------------------------

#[tauri::command]
pub async fn check_updates(app: AppHandle) -> Result<UpdateInfo, String> {
    blocking(app, |_, _| update::check_flowseal_update()).await
}

#[tauri::command]
pub async fn apply_update(app: AppHandle) -> Result<(), String> {
    blocking(app, |app, state| {
        let resume = {
            let mut guard = lock(state);
            if guard.maintenance {
                return Err("Обновление уже идёт".into());
            }
            guard.maintenance = true;
            let resume = guard.want_bypass.then(|| guard.strategy.clone()).flatten();
            guard.want_bypass = false;
            guard.message = "Скачиваю Flowseal…".into();
            resume
        };
        cancel_probe_and_wait(state);
        emit_job(app, "update", "Скачиваю Flowseal…");

        spawn_job(app, "flowseal-update", move |app| {
            let state = app.state::<SharedState>();
            let state = state.inner();
            stop_all(state);
            let outcome = update::apply_flowseal_update();
            lock(state).maintenance = false;

            match outcome {
                Ok(info) => {
                    let mut message = info.notes.unwrap_or_else(|| "Flowseal обновлён".into());
                    // Если обход работал — поднимаем его снова, если стратегия осталась.
                    if let Some(id) = resume {
                        match do_start_bypass(&id, &app, state) {
                            Ok(_) => message.push_str(" · обход перезапущен"),
                            Err(e) => message.push_str(&format!(" · не перезапущен: {e}")),
                        }
                    }
                    lock(state).message = message.clone();
                    emit_job(&app, "update-done", message);
                }
                Err(e) => {
                    log::error!("flowseal update: {e}");
                    if let Some(id) = resume {
                        let _ = do_start_bypass(&id, &app, state);
                    }
                    emit_job(&app, "update-error", e);
                }
            }
        });
        Ok(())
    })
    .await
}

// ---------------------------------------------------------------------------
// Автотест
// ---------------------------------------------------------------------------

/// Результат приходит событием `probe-done`.
#[tauri::command]
pub async fn start_probe(app: AppHandle) -> Result<(), String> {
    blocking(app, |app, state| {
        {
            let guard = lock(state);
            if guard.probing {
                return Err("Автотест уже идёт".into());
            }
            if guard.maintenance {
                return Err("Идёт обновление Flowseal — подожди".into());
            }
        }
        if !admin::is_elevated() {
            return Err("Для автотеста нужны права администратора".into());
        }
        spawn_job(app, "probe", |app| {
            let state = app.state::<SharedState>();
            let done = match probe::run_probe(app.clone(), state.inner()) {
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
            let _ = app.emit("probe-done", done);
        });
        Ok(())
    })
    .await
}

// ---------------------------------------------------------------------------
// Права администратора
// ---------------------------------------------------------------------------

#[tauri::command]
pub fn is_admin() -> bool {
    admin::is_elevated()
}

#[tauri::command]
pub async fn relaunch_as_admin(app: AppHandle) -> Result<(), String> {
    blocking(app, |app, state| {
        if admin::is_elevated() {
            return Err("Уже запущено от администратора".into());
        }
        // Сначала UAC: если пользователь отменит — ничего не трогаем.
        admin::relaunch_as_admin()?;
        cancel_probe_and_wait(state);
        stop_all(state);
        tg::stop(state);
        app.exit(0);
        Ok(())
    })
    .await
}

// ---------------------------------------------------------------------------
// Telegram
// ---------------------------------------------------------------------------

#[tauri::command]
pub async fn tg_get_status(app: AppHandle) -> Result<TgStatus, String> {
    blocking(app, |_, state| {
        tg::sync_tg_child(state);
        Ok(tg::status_now(None))
    })
    .await
}

#[tauri::command]
pub async fn tg_start(app: AppHandle) -> Result<TgStatus, String> {
    blocking(app, |_, state| tg::start(state)).await
}

#[tauri::command]
pub async fn tg_stop(app: AppHandle) -> Result<TgStatus, String> {
    blocking(app, |_, state| {
        lock(state).want_tg = false;
        tg::stop(state);
        Ok(tg::status_now(Some("TG WS Proxy остановлен")))
    })
    .await
}

#[tauri::command]
pub async fn tg_ensure(app: AppHandle) -> Result<(), String> {
    emit_job(&app, "deps", "Проверяю tg-ws-proxy…");
    spawn_job(&app, "tg-ensure", |app| match tg::ensure_installed() {
        Ok(tag) => emit_job(&app, "deps-done", format!("tg-ws-proxy готов ({tag})")),
        Err(e) => emit_job(&app, "deps-error", e),
    });
    Ok(())
}

// ---------------------------------------------------------------------------
// Старт панели
// ---------------------------------------------------------------------------

/// Быстрый старт: ничего не качает и не тестирует синхронно.
#[tauri::command]
pub async fn bootstrap_on_start(app: AppHandle) -> Result<BootstrapResult, String> {
    blocking(app, |app, state| {
        let cfg = load_config();
        let elevated = admin::is_elevated();
        let strategies = list_strategies_inner()?;
        let has_strategies = !strategies.is_empty();
        let tg_installed = tg::is_installed();
        let needs_deps = !has_strategies || !tg_installed;

        let strategy_id = cfg
            .last_good_strategy
            .as_ref()
            .filter(|id| strategies.iter().any(|s| &s.id == *id))
            .cloned();

        let needs_probe =
            elevated && cfg.auto_probe_on_start && strategy_id.is_none() && has_strategies;

        lock(state).message = if !elevated {
            "Нужны права администратора для zapret".into()
        } else if strategy_id.is_some() {
            "Готов · сохранённая стратегия".into()
        } else if needs_probe {
            "Готов · нужен автотест".into()
        } else if needs_deps {
            "Готов · качаю компоненты в фоне".into()
        } else {
            "Готов".into()
        };

        if needs_deps {
            emit_job(app, "deps", "Скачиваю компоненты в фоне…");
            spawn_job(app, "deps", move |app| {
                let mut errors = Vec::new();
                if !has_strategies {
                    let state = app.state::<SharedState>();
                    lock(state.inner()).maintenance = true;
                    if let Err(e) = update::apply_flowseal_update() {
                        errors.push(format!("Flowseal: {e}"));
                    }
                    lock(state.inner()).maintenance = false;
                }
                if let Err(e) = tg::ensure_installed() {
                    errors.push(format!("tg-ws-proxy: {e}"));
                }
                if errors.is_empty() {
                    emit_job(&app, "deps-done", "Компоненты готовы");
                } else {
                    let msg = errors.join(" · ");
                    log::error!("deps: {msg}");
                    emit_job(&app, "deps-error", msg);
                }
                let _ = app.emit("deps-ready", true);
            });
        }

        if cfg.tg_auto_start {
            spawn_job(app, "tg-autostart", |app| {
                let state = app.state::<SharedState>();
                let state = state.inner();
                // Прокси мог остаться от прошлого запуска — не перезапускаем зря.
                if tg::tg_process_running() {
                    lock(state).want_tg = true;
                } else if let Err(e) = tg::start(state) {
                    log::warn!("tg autostart: {e}");
                    lock(state).want_tg = false;
                }
                emit_job(&app, "tg", "TG WS Proxy");
            });
        }

        let message = if !elevated {
            "Нажми «Перезапустить от администратора»".into()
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
    })
    .await
}

// ---------------------------------------------------------------------------
// Настройки
// ---------------------------------------------------------------------------

fn maybe_restart_bypass(app: &AppHandle, state: &SharedState) -> Result<Option<String>, String> {
    let strategy_id = {
        let guard = lock(state);
        if guard.want_bypass && (guard.child.is_some() || process::winws_running_cached()) {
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
    tg::sync_tg_child(state);
    if !tg::tg_running_cached() {
        return Ok(None);
    }
    tg::start(state)?;
    Ok(Some("TG WS Proxy перезапущен".into()))
}

fn build_settings_snapshot(state: &SharedState) -> Result<SettingsSnapshot, String> {
    let secret = ensure_tg_secret().unwrap_or_default();
    let cfg = load_config();
    let bypass_running = {
        let mut guard = lock(state);
        process::sync_child(&mut guard.child);
        guard.child.is_some() || process::winws_running_cached()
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
        tg_host: cfg.tg_host_or_default(),
        tg_port: cfg.tg_port_or_default(),
        tg_secret: secret,
        tg_fake_tls_domain: cfg.tg_fake_tls_domain.clone().unwrap_or_default(),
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
pub async fn get_settings(app: AppHandle) -> Result<SettingsSnapshot, String> {
    blocking(app, |_, state| build_settings_snapshot(state)).await
}

#[tauri::command]
pub async fn set_panel_settings(
    patch: PanelSettingsPatch,
    app: AppHandle,
) -> Result<SettingsSnapshot, String> {
    blocking(app, move |_, state| {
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
                cfg.health_check_minutes = v.min(24 * 60);
            }
        })?;
        build_settings_snapshot(state)
    })
    .await
}

#[tauri::command]
pub async fn set_tg_settings(
    patch: TgSettingsPatch,
    app: AppHandle,
) -> Result<SettingsSnapshot, String> {
    blocking(app, move |_, state| {
        let secret = patch
            .secret
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_ascii_lowercase);
        if let Some(s) = &secret {
            validate_secret(s)?;
        }
        if patch.port == Some(0) {
            return Err("Порт TG не может быть 0".into());
        }

        update_config(|cfg| {
            if let Some(host) = patch.host {
                let host = host.trim();
                cfg.tg_host = if host.is_empty() {
                    crate::config::default_tg_host()
                } else {
                    host.to_string()
                };
            }
            if let Some(port) = patch.port {
                cfg.tg_port = if port == 0 { DEFAULT_TG_PORT } else { port };
            }
            if let Some(s) = secret {
                cfg.tg_secret = Some(s);
            }
            if let Some(auto) = patch.auto_start {
                cfg.tg_auto_start = auto;
            }
            if let Some(domain) = patch.fake_tls_domain {
                let d = domain.trim();
                cfg.tg_fake_tls_domain = (!d.is_empty()).then(|| d.to_string());
            }
            if let Some(v) = patch.no_cfproxy {
                cfg.tg_no_cfproxy = v;
            }
            if let Some(v) = patch.buf_kb {
                cfg.tg_buf_kb = v.clamp(4, 65536);
            }
            if let Some(v) = patch.pool_size {
                cfg.tg_pool_size = v.clamp(1, 64);
            }
        })?;

        if let Some(msg) = maybe_restart_tg(state)? {
            lock(state).message = msg;
        }
        build_settings_snapshot(state)
    })
    .await
}

#[tauri::command]
pub async fn set_game_filter(mode: String, app: AppHandle) -> Result<SettingActionResult, String> {
    blocking(app, move |app, state| {
        let mode = zapret_settings::set_game_filter(&mode)?;
        let restarted = maybe_restart_bypass(app, state)?;
        Ok(SettingActionResult {
            settings: build_settings_snapshot(state)?,
            message: restarted.unwrap_or_else(|| format!("Game Filter: {mode}")),
        })
    })
    .await
}

#[tauri::command]
pub async fn set_ipset_filter(mode: String, app: AppHandle) -> Result<SettingActionResult, String> {
    blocking(app, move |app, state| {
        let mode = zapret_settings::set_ipset_filter(&mode)?;
        let restarted = maybe_restart_bypass(app, state)?;
        Ok(SettingActionResult {
            settings: build_settings_snapshot(state)?,
            message: restarted.unwrap_or_else(|| format!("IPSet Filter: {mode}")),
        })
    })
    .await
}

#[tauri::command]
pub async fn update_ipset_list(app: AppHandle) -> Result<(), String> {
    emit_job(&app, "ipset", "Обновляю IPSet…");
    spawn_job(
        &app,
        "ipset",
        |app| match zapret_settings::update_ipset_list() {
            Ok(msg) => {
                let state = app.state::<SharedState>();
                let msg = match maybe_restart_bypass(&app, state.inner()) {
                    Ok(Some(r)) => format!("{msg} · {r}"),
                    Ok(None) => msg,
                    Err(e) => format!("{msg} · перезапуск не удался: {e}"),
                };
                emit_job(&app, "ipset-done", msg);
            }
            Err(e) => emit_job(&app, "ipset-error", e),
        },
    );
    Ok(())
}

/// Папка с данными панели — для диагностики.
#[tauri::command]
pub fn get_data_dir() -> String {
    zapret_dir()
        .parent()
        .map(|p| p.display().to_string())
        .unwrap_or_default()
}

// ---------------------------------------------------------------------------
// Доступность, журнал, Telegram-ссылка, окно
// ---------------------------------------------------------------------------

#[tauri::command]
pub async fn get_health(app: AppHandle) -> Result<Option<HealthSnapshot>, String> {
    blocking(app, |_, state| Ok(lock(state).health.clone())).await
}

/// Проверить Discord/YouTube прямо сейчас.
#[tauri::command]
pub async fn check_health_now(app: AppHandle) -> Result<HealthSnapshot, String> {
    blocking(app, |app, state| {
        Ok(crate::monitor::run_health_check(app, state))
    })
    .await
}

#[tauri::command]
pub async fn open_log_dir(app: AppHandle) -> Result<(), String> {
    let dir = app.path().app_log_dir().map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    crate::winproc::shell_open(dir.as_os_str())
}

#[tauri::command]
pub async fn open_data_dir() -> Result<(), String> {
    let dir = crate::paths::data_root();
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    crate::winproc::shell_open(dir.as_os_str())
}

/// Открыть `tg://proxy?...` — Telegram предложит добавить прокси.
#[tauri::command]
pub async fn open_tg_link() -> Result<(), String> {
    let status = tg::status_now(None);
    if !status.link.starts_with("tg://proxy?") {
        return Err("Некорректная ссылка прокси".into());
    }
    crate::winproc::shell_open(std::ffi::OsStr::new(&status.link))
        .map_err(|_| "Не удалось открыть Telegram. Установлен ли Telegram Desktop?".to_string())
}

/// Фронт отрисовался — показываем окно (оно создаётся скрытым, чтобы не
/// мигать белым). При старте из автозапуска остаёмся в трее.
#[tauri::command]
pub fn frontend_ready(app: AppHandle) {
    let to_tray = crate::autostart::launched_from_autostart()
        && load_config().minimize_to_tray
        && app.tray_by_id("main").is_some();
    if !to_tray {
        if let Some(w) = app.get_webview_window("main") {
            let _ = w.show();
            let _ = w.set_focus();
        }
    }
    events::notify_all(&app);
}

/// Включить/выключить обход из трея.
pub fn toggle_bypass(app: &AppHandle) {
    let app = app.clone();
    spawn_job(&app.clone(), "tray-toggle", move |_| {
        let state = app.state::<SharedState>();
        let state = state.inner();
        let running = events::bypass_status(state).running;
        if running {
            lock(state).want_bypass = false;
            cancel_probe_and_wait(state);
            stop_all(state);
            let mut g = lock(state);
            g.started_at = None;
            g.message = "Остановлено".into();
            return;
        }
        let id = lock(state)
            .strategy
            .clone()
            .or_else(|| load_config().last_good_strategy);
        let result = match id {
            Some(id) => do_start_bypass(&id, &app, state).map(|_| schedule_health_check(&app)),
            None => Err("Сначала выбери стратегию или запусти автотест".into()),
        };
        if let Err(e) = result {
            log::warn!("tray toggle: {e}");
            use tauri_plugin_notification::NotificationExt;
            let _ = app
                .notification()
                .builder()
                .title("Zapret Panel")
                .body(&e)
                .show();
        }
    });
}

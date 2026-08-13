use crate::admin;
use crate::process::{list_strategies as list_strategies_inner, start_strategy, stop_child, sync_child};
use crate::probe;
use crate::state::{
    load_config, refresh_local_version, request_probe_cancel, status_from, BypassStatus,
    ProbeResult, SharedState, StrategyInfo, TgStatus, UpdateInfo,
};
use crate::tg;
use crate::update;
use serde::Serialize;
use tauri::{AppHandle, Manager, State};

#[derive(Debug, Clone, Serialize)]
pub struct BootstrapResult {
    pub elevated: bool,
    pub probed: bool,
    pub started: bool,
    pub needs_probe: bool,
    pub strategy_id: Option<String>,
    pub probe: Option<ProbeResult>,
    pub tg: TgStatus,
    pub message: String,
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
    let mut guard = state.lock().map_err(|e| e.to_string())?;
    sync_child(&mut guard.child);

    if guard.probing {
        return Err("Сначала дождись окончания автотеста".into());
    }

    let strategies = list_strategies_inner()?;
    let strategy = strategies
        .into_iter()
        .find(|s| s.id == strategy_id)
        .ok_or_else(|| format!("Стратегия не найдена: {strategy_id}"))?;

    stop_child(&mut guard.child);
    let child = start_strategy(&strategy, Some(app))?;
    guard.strategy = Some(strategy.id.clone());
    guard.child = Some(child);
    guard.message = format!("Запущено: {}", strategy.name);
    Ok(status_from(&guard))
}

#[tauri::command]
pub fn stop_bypass(state: State<'_, SharedState>) -> Result<BypassStatus, String> {
    let mut guard = state.lock().map_err(|e| e.to_string())?;
    // Always allow stop — even mid-probe.
    crate::state::request_probe_cancel(&mut guard);
    stop_child(&mut guard.child);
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
pub fn apply_update(state: State<'_, SharedState>) -> Result<UpdateInfo, String> {
    {
        let mut guard = state.lock().map_err(|e| e.to_string())?;
        if guard.probing {
            return Err("Нельзя обновлять во время теста".into());
        }
        stop_child(&mut guard.child);
        guard.message = "Скачиваю Flowseal…".into();
    }

    let info = update::apply_flowseal_update()?;
    let mut guard = state.lock().map_err(|e| e.to_string())?;
    refresh_local_version(&mut guard);
    guard.message = info
        .notes
        .clone()
        .unwrap_or_else(|| "Flowseal обновлён".into());
    Ok(info)
}

#[tauri::command]
pub fn probe_strategies(
    app: AppHandle,
    state: State<'_, SharedState>,
) -> Result<ProbeResult, String> {
    probe::run_probe(app, &state)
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
        let state = app.try_state::<SharedState>();
        if let Some(state) = state {
            if let Ok(mut guard) = state.lock() {
                request_probe_cancel(&mut guard);
                stop_child(&mut guard.child);
                tg::stop_tg_child(&mut guard.tg_child);
            }
        }
    }
    admin::relaunch_as_admin()?;
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(400));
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
    let mut guard = state.lock().map_err(|e| e.to_string())?;
    tg::start_tg(&mut guard.tg_child)
}

#[tauri::command]
pub fn tg_stop(state: State<'_, SharedState>) -> Result<TgStatus, String> {
    let mut guard = state.lock().map_err(|e| e.to_string())?;
    tg::stop_tg_child(&mut guard.tg_child);
    Ok(tg::status_now(Some("TG WS Proxy остановлен")))
}

#[tauri::command]
pub fn tg_ensure(state: State<'_, SharedState>) -> Result<TgStatus, String> {
    let _ = state;
    tg::ensure_installed()?;
    Ok(tg::status_now(Some("TG WS Proxy готов")))
}

#[tauri::command]
pub fn bootstrap_on_start(
    _app: AppHandle,
    state: State<'_, SharedState>,
) -> Result<BootstrapResult, String> {
    {
        let mut guard = state.lock().map_err(|e| e.to_string())?;
        if guard.bootstrapped {
            let elevated = admin::is_elevated();
            return Ok(BootstrapResult {
                elevated,
                probed: false,
                started: guard.child.is_some() || crate::process::winws_running(),
                needs_probe: elevated && load_config().auto_probe_on_start,
                strategy_id: guard.strategy.clone().or(load_config().last_good_strategy),
                probe: None,
                tg: tg::status_now(None),
                message: "Bootstrap уже выполнен".into(),
            });
        }
        guard.bootstrapped = true;
        guard.message = "Стартовая настройка…".into();
    }

    let cfg = load_config();
    let elevated = admin::is_elevated();

    // Keep startup light: install missing bits, start TG, defer long probe to UI.
    if crate::process::list_strategies()?.is_empty() {
        let _ = update::apply_flowseal_update();
    }
    let _ = tg::ensure_installed();
    if cfg.tg_auto_start {
        let mut guard = state.lock().map_err(|e| e.to_string())?;
        let _ = tg::start_tg(&mut guard.tg_child);
    }

    {
        let mut guard = state.lock().map_err(|e| e.to_string())?;
        guard.message = if elevated {
            "Готов · запускаю автотест…".into()
        } else {
            "Нужен admin для zapret".into()
        };
    }

    Ok(BootstrapResult {
        elevated,
        probed: false,
        started: false,
        needs_probe: elevated && cfg.auto_probe_on_start,
        strategy_id: cfg.last_good_strategy,
        probe: None,
        tg: tg::status_now(None),
        message: if elevated {
            "Стартовая настройка готова".into()
        } else {
            "Нажми Admin — потом автотест и zapret".into()
        },
    })
}

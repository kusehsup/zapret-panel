use crate::process::{
    list_strategies, mark_winws_running, reap_child, start_strategy, sync_child, take_child,
    winws_running, winws_running_cached,
};
use crate::probe;
use crate::state::{load_config, SharedState};
use crate::tg;
use serde::Serialize;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::thread;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_notification::NotificationExt;

static STARTED: AtomicBool = AtomicBool::new(false);

#[derive(Debug, Clone, Serialize)]
struct HealthAlert {
    ok: bool,
    message: String,
    targets: Vec<crate::state::ProbeTargetResult>,
}

struct MonitorGate {
    last_bypass_restart: Option<Instant>,
    last_tg_restart: Option<Instant>,
    last_health_alert: Option<Instant>,
    last_health_ok: bool,
}

impl Default for MonitorGate {
    fn default() -> Self {
        Self {
            last_bypass_restart: None,
            last_tg_restart: None,
            last_health_alert: None,
            last_health_ok: true,
        }
    }
}

fn emit_log(app: &AppHandle, line: &str) {
    let _ = app.emit("winws-log", line.to_string());
}

fn cooldown_ok(last: Option<Instant>, secs: u64) -> bool {
    last.map(|t| t.elapsed() >= Duration::from_secs(secs))
        .unwrap_or(true)
}

fn restart_bypass(app: &AppHandle, state: &SharedState) -> Result<(), String> {
    let strategy_id = {
        let guard = state.lock().map_err(|e| e.to_string())?;
        guard.strategy.clone()
    };
    let Some(id) = strategy_id else {
        return Err("Нет стратегии для watchdog".into());
    };
    let strategies = list_strategies()?;
    let strategy = strategies
        .into_iter()
        .find(|s| s.id == id)
        .ok_or_else(|| format!("Стратегия не найдена: {id}"))?;

    let old = {
        let mut guard = state.lock().map_err(|e| e.to_string())?;
        take_child(&mut guard.child)
    };
    if let Some(c) = old {
        reap_child(c);
    }
    crate::process::kill_winws();

    let child = start_strategy(&strategy, Some(app))?;
    let mut guard = state.lock().map_err(|e| e.to_string())?;
    guard.child = Some(child);
    guard.strategy = Some(strategy.id);
    guard.message = format!("Watchdog: перезапуск {}", strategy.name);
    mark_winws_running(true);
    Ok(())
}

fn restart_tg(state: &SharedState) -> Result<(), String> {
    let old = {
        let mut guard = state.lock().map_err(|e| e.to_string())?;
        guard.tg_child.take()
    };
    if let Some(mut c) = old {
        let _ = c.kill();
        let _ = c.wait();
    }
    tg::kill_tg();
    let mut slot = None;
    tg::start_tg(&mut slot)?;
    let mut guard = state.lock().map_err(|e| e.to_string())?;
    guard.tg_child = slot;
    Ok(())
}

fn tick_watchdog(app: &AppHandle, gate: &Mutex<MonitorGate>) {
    let cfg = load_config();
    if !cfg.watchdog_enabled {
        return;
    }

    let Some(state) = app.try_state::<SharedState>() else {
        return;
    };

    let (want_bypass, want_tg, probing, maintenance, strategy) = {
        let Ok(mut guard) = state.lock() else {
            return;
        };
        sync_child(&mut guard.child);
        (
            guard.want_bypass,
            guard.want_tg,
            guard.probing,
            guard.maintenance,
            guard.strategy.clone(),
        )
    };
    tg::sync_tg_child(&state);

    if probing || maintenance {
        return;
    }

    if want_bypass {
        let alive = {
            let Ok(mut guard) = state.lock() else {
                return;
            };
            sync_child(&mut guard.child);
            guard.child.is_some() || winws_running_cached() || winws_running()
        };
        if !alive {
            if strategy.is_none() {
                return;
            }
            let mut g = match gate.lock() {
                Ok(g) => g,
                Err(_) => return,
            };
            if !cooldown_ok(g.last_bypass_restart, 12) {
                return;
            }
            g.last_bypass_restart = Some(Instant::now());
            drop(g);
            match restart_bypass(app, &state) {
                Ok(()) => emit_log(app, "[watchdog] zapret перезапущен"),
                Err(e) => emit_log(app, &format!("[watchdog] zapret: {e}")),
            }
        }
    }

    if want_tg {
        let alive = tg::tg_running_cached() || tg::tg_process_running();
        if !alive {
            let mut g = match gate.lock() {
                Ok(g) => g,
                Err(_) => return,
            };
            if !cooldown_ok(g.last_tg_restart, 12) {
                return;
            }
            g.last_tg_restart = Some(Instant::now());
            drop(g);
            match restart_tg(&state) {
                Ok(()) => emit_log(app, "[watchdog] TG перезапущен"),
                Err(e) => emit_log(app, &format!("[watchdog] TG: {e}")),
            }
        }
    }
}

fn tick_health(app: &AppHandle, gate: &Mutex<MonitorGate>) {
    let cfg = load_config();
    if cfg.health_check_minutes == 0 {
        return;
    }

    let Some(state) = app.try_state::<SharedState>() else {
        return;
    };

    let (want_bypass, probing, maintenance, running) = {
        let Ok(mut guard) = state.lock() else {
            return;
        };
        sync_child(&mut guard.child);
        let running = guard.child.is_some() || winws_running_cached();
        (
            guard.want_bypass,
            guard.probing,
            guard.maintenance,
            running,
        )
    };

    if !want_bypass || !running || probing || maintenance {
        return;
    }

    let targets = probe::check_targets();
    let ok = targets.iter().all(|t| t.ok);
    let failed: Vec<_> = targets
        .iter()
        .filter(|t| !t.ok)
        .map(|t| t.name.as_str())
        .collect();

    let mut g = match gate.lock() {
        Ok(g) => g,
        Err(_) => return,
    };

    if ok {
        if !g.last_health_ok {
            emit_log(app, "[health] Discord/YouTube снова доступны");
        }
        g.last_health_ok = true;
        return;
    }

    // Alert at most once per 30 minutes while still failing.
    if !g.last_health_ok && !cooldown_ok(g.last_health_alert, 30 * 60) {
        return;
    }

    g.last_health_ok = false;
    g.last_health_alert = Some(Instant::now());
    drop(g);

    let names = failed.join(", ");
    let message = format!("Похоже, снова режут: {names}. Можно перепрогнать автотест.");
    emit_log(app, &format!("[health] сбой: {names}"));

    let alert = HealthAlert {
        ok: false,
        message: message.clone(),
        targets,
    };
    let _ = app.emit("health-alert", alert);

    let _ = app
        .notification()
        .builder()
        .title("Zapret Panel")
        .body(&message)
        .show();
}

pub fn start(app: AppHandle) {
    if STARTED.swap(true, Ordering::SeqCst) {
        return;
    }
    let gate = Mutex::new(MonitorGate::default());
    thread::spawn(move || {
        let mut elapsed_secs: u64 = 0;
        loop {
            thread::sleep(Duration::from_secs(5));
            elapsed_secs += 5;
            tick_watchdog(&app, &gate);

            let interval_min = load_config().health_check_minutes;
            if interval_min > 0 {
                let need = u64::from(interval_min) * 60;
                if elapsed_secs >= need {
                    elapsed_secs = 0;
                    tick_health(&app, &gate);
                }
            } else {
                elapsed_secs = 0;
            }
        }
    });
}

use crate::probe;
use crate::process::{
    find_strategy, start_strategy, stop_all, sync_child, winws_running, winws_running_cached,
};
use crate::state::{load_config, unix_now, HealthSnapshot, SharedState};
use crate::sync::lock;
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
    let id = lock(state)
        .strategy
        .clone()
        .ok_or("Нет стратегии для watchdog")?;
    let strategy = find_strategy(&id)?;
    stop_all(state);
    let child = start_strategy(&strategy, Some(app), None)?;
    let mut guard = lock(state);
    // Пока мы запускали, пользователь мог нажать «Стоп» или начать автотест.
    if !guard.want_bypass || guard.probing || guard.maintenance {
        drop(guard);
        crate::process::reap_child(child);
        crate::process::kill_winws();
        return Ok(());
    }
    guard.child = Some(child);
    guard.message = format!("Watchdog: перезапуск {}", strategy.name);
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
        let mut guard = lock(&state);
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
            let mut guard = lock(&state);
            sync_child(&mut guard.child);
            guard.child.is_some() || winws_running_cached() || winws_running()
        };
        if !alive {
            if strategy.is_none() {
                return;
            }
            let mut g = lock(gate);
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
            let mut g = lock(gate);
            if !cooldown_ok(g.last_tg_restart, 12) {
                return;
            }
            g.last_tg_restart = Some(Instant::now());
            drop(g);
            match tg::start(&state).map(|_| ()) {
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
        let mut guard = lock(&state);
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

    let snapshot = run_health_check(app, &state);
    let ok = snapshot.ok;
    let targets = snapshot.targets;
    let failed: Vec<_> = targets
        .iter()
        .filter(|t| !t.ok)
        .map(|t| t.name.as_str())
        .collect();

    let mut g = lock(gate);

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

/// Проверить Discord/YouTube, сохранить снимок и отправить его в UI.
pub fn run_health_check(app: &AppHandle, state: &SharedState) -> HealthSnapshot {
    let targets = probe::check_targets();
    let snapshot = HealthSnapshot {
        checked_at: unix_now(),
        ok: !targets.is_empty() && targets.iter().all(|t| t.ok),
        targets,
    };
    lock(state).health = Some(snapshot.clone());
    let _ = app.emit("health", snapshot.clone());
    snapshot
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
            // Паника в одном тике не должна навсегда убивать watchdog.
            let watchdog = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                tick_watchdog(&app, &gate)
            }));
            if watchdog.is_err() {
                log::error!("watchdog: паника в тике");
            }
            crate::events::notify_bypass(&app, false);
            crate::events::notify_tg(&app, false);

            let interval_min = load_config().health_check_minutes;
            if interval_min > 0 {
                let need = u64::from(interval_min) * 60;
                if elapsed_secs >= need {
                    elapsed_secs = 0;
                    let health = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                        tick_health(&app, &gate)
                    }));
                    if health.is_err() {
                        log::error!("health: паника в тике");
                    }
                }
            } else {
                elapsed_secs = 0;
            }
        }
    });
}

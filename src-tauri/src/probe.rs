use crate::process::{kill_winws, list_strategies, start_strategy, stop_child};
use crate::state::{
    update_config, ProbeProgress, ProbeResult, ProbeStrategyResult, ProbeTargetResult, SharedState,
};
use std::sync::atomic::Ordering;
use std::sync::MutexGuard;
use std::thread;
use std::time::Duration;
use tauri::{AppHandle, Emitter};

const TARGETS: &[(&str, &str)] = &[
    ("Discord", "https://discord.com"),
    ("YouTube", "https://www.youtube.com"),
];

fn emit_progress(app: &AppHandle, progress: ProbeProgress) {
    let _ = app.emit("probe-progress", progress);
}

fn probe_url(url: &str) -> ProbeTargetResult {
    let name = url.to_string();
    let client = match reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(8))
        .redirect(reqwest::redirect::Policy::limited(5))
        .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) ZapretPanel/0.1")
        .build()
    {
        Ok(c) => c,
        Err(e) => {
            return ProbeTargetResult {
                name,
                ok: false,
                detail: e.to_string(),
            }
        }
    };

    match client.get(url).send() {
        Ok(resp) => {
            let status = resp.status();
            let ok = status.is_success() || status.is_redirection() || status.as_u16() == 403;
            ProbeTargetResult {
                name: url.to_string(),
                ok,
                detail: format!("HTTP {}", status.as_u16()),
            }
        }
        Err(e) => ProbeTargetResult {
            name: url.to_string(),
            ok: false,
            detail: e.to_string(),
        },
    }
}

fn probe_targets() -> Vec<ProbeTargetResult> {
    TARGETS
        .iter()
        .map(|(label, url)| {
            let mut r = probe_url(url);
            r.name = (*label).to_string();
            r
        })
        .collect()
}

fn cancelled(state: &SharedState) -> bool {
    state
        .lock()
        .map(|g| g.probe_cancel.load(Ordering::SeqCst))
        .unwrap_or(true)
}

pub fn run_probe(app: AppHandle, state: &SharedState) -> Result<ProbeResult, String> {
    let cancel_flag = {
        let mut guard = state.lock().map_err(|e| e.to_string())?;
        if guard.probing {
            return Err("Тест уже идёт".into());
        }
        guard.probe_cancel.store(false, Ordering::SeqCst);
        guard.probing = true;
        guard.message = "Идёт автотест стратегий…".into();
        stop_child(&mut guard.child);
        guard.probe_cancel.clone()
    };

    let strategies = list_strategies()?;
    if strategies.is_empty() {
        let mut guard = state.lock().map_err(|e| e.to_string())?;
        guard.probing = false;
        guard.message = "Нет стратегий — сначала обнови Flowseal".into();
        return Err(guard.message.clone());
    }

    let total = strategies.len();
    let mut results: Vec<ProbeStrategyResult> = Vec::new();
    let mut best: Option<(String, String, u32)> = None;
    let mut aborted = false;

    for (index, strategy) in strategies.iter().enumerate() {
        if cancel_flag.load(Ordering::SeqCst) {
            aborted = true;
            break;
        }

        emit_progress(
            &app,
            ProbeProgress {
                index,
                total,
                strategy_id: strategy.id.clone(),
                strategy_name: strategy.name.clone(),
                phase: "start".into(),
                message: format!("Запуск {} ({}/{})", strategy.name, index + 1, total),
            },
        );

        {
            let mut guard = lock(state)?;
            if cancel_flag.load(Ordering::SeqCst) {
                aborted = true;
                break;
            }
            stop_child(&mut guard.child);
            match start_strategy(strategy, None) {
                Ok(child) => {
                    guard.child = Some(child);
                    guard.strategy = Some(strategy.id.clone());
                    guard.message = format!("Тест: {}", strategy.name);
                }
                Err(e) => {
                    results.push(ProbeStrategyResult {
                        id: strategy.id.clone(),
                        name: strategy.name.clone(),
                        score: 0,
                        targets: vec![ProbeTargetResult {
                            name: "launch".into(),
                            ok: false,
                            detail: e,
                        }],
                    });
                    continue;
                }
            }
        }

        // Interruptible wait for winws settle.
        for _ in 0..10 {
            if cancel_flag.load(Ordering::SeqCst) {
                aborted = true;
                break;
            }
            thread::sleep(Duration::from_millis(500));
        }
        if aborted {
            break;
        }

        emit_progress(
            &app,
            ProbeProgress {
                index,
                total,
                strategy_id: strategy.id.clone(),
                strategy_name: strategy.name.clone(),
                phase: "probe".into(),
                message: format!("Проверка Discord/YouTube · {}", strategy.name),
            },
        );

        let targets = probe_targets();
        let score = targets.iter().filter(|t| t.ok).count() as u32;
        results.push(ProbeStrategyResult {
            id: strategy.id.clone(),
            name: strategy.name.clone(),
            score,
            targets,
        });

        if best.as_ref().map(|(_, _, s)| *s).unwrap_or(0) < score {
            best = Some((strategy.id.clone(), strategy.name.clone(), score));
        }

        {
            let mut guard = lock(state)?;
            stop_child(&mut guard.child);
        }
        thread::sleep(Duration::from_millis(400));

        if score == TARGETS.len() as u32 {
            break;
        }
    }

    kill_winws();

    let (best_id, best_name, message) = if aborted {
        (
            best.as_ref().map(|(id, _, _)| id.clone()),
            best.as_ref().map(|(_, name, _)| name.clone()),
            "Автотест остановлен".into(),
        )
    } else {
        match best {
            Some((id, name, score)) if score > 0 => {
                let _ = update_config(|c| c.last_good_strategy = Some(id.clone()));
                (
                    Some(id.clone()),
                    Some(name.clone()),
                    format!("Лучшая стратегия: {name} (score {score}/{})", TARGETS.len()),
                )
            }
            _ => (
                None,
                None,
                "Ни одна стратегия не прошла Discord/YouTube. Нужен admin или другая сеть."
                    .into(),
            ),
        }
    };

    {
        let mut guard = lock(state)?;
        guard.probing = false;
        guard.probe_cancel.store(false, Ordering::SeqCst);
        guard.strategy = best_id.clone();
        guard.message = message.clone();
        stop_child(&mut guard.child);
    }

    emit_progress(
        &app,
        ProbeProgress {
            index: total.saturating_sub(1),
            total,
            strategy_id: best_id.clone().unwrap_or_default(),
            strategy_name: best_name.clone().unwrap_or_else(|| "—".into()),
            phase: "done".into(),
            message: message.clone(),
        },
    );

    let _ = cancelled(state);
    Ok(ProbeResult {
        best_id,
        best_name,
        results,
        message,
    })
}

fn lock(state: &SharedState) -> Result<MutexGuard<'_, crate::state::AppState>, String> {
    state.lock().map_err(|e| e.to_string())
}

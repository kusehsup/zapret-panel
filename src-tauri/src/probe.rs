use crate::flowseal;
use crate::paths::zapret_dir;
use crate::process::{kill_winws, list_strategies, reap_child, start_strategy, stop_all};
use crate::state::{
    update_config, ProbeProgress, ProbeResult, ProbeStrategyResult, ProbeTargetResult, SharedState,
};
use crate::sync::lock;
use std::sync::atomic::Ordering;
use std::sync::mpsc;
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

fn probe_url(url: &str, label: &str) -> ProbeTargetResult {
    let client = match reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(4))
        .redirect(reqwest::redirect::Policy::limited(5))
        .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) ZapretPanel")
        .build()
    {
        Ok(c) => c,
        Err(e) => {
            return ProbeTargetResult {
                name: label.to_string(),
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
                name: label.to_string(),
                ok,
                detail: format!("HTTP {}", status.as_u16()),
            }
        }
        Err(e) => ProbeTargetResult {
            name: label.to_string(),
            ok: false,
            detail: e.to_string(),
        },
    }
}

pub fn check_targets() -> Vec<ProbeTargetResult> {
    probe_targets()
}

fn probe_targets() -> Vec<ProbeTargetResult> {
    let (tx, rx) = mpsc::channel();
    for (label, url) in TARGETS {
        let tx = tx.clone();
        let label = (*label).to_string();
        let url = (*url).to_string();
        thread::spawn(move || {
            let _ = tx.send(probe_url(&url, &label));
        });
    }
    drop(tx);
    let mut out = Vec::with_capacity(TARGETS.len());
    for _ in 0..TARGETS.len() {
        if let Ok(r) = rx.recv_timeout(Duration::from_secs(6)) {
            out.push(r);
        }
    }
    // Stable order: Discord, YouTube
    out.sort_by(|a, b| {
        let ia = TARGETS.iter().position(|(n, _)| *n == a.name).unwrap_or(99);
        let ib = TARGETS.iter().position(|(n, _)| *n == b.name).unwrap_or(99);
        ia.cmp(&ib)
    });
    out
}

pub fn run_probe(app: AppHandle, state: &SharedState) -> Result<ProbeResult, String> {
    let cancel_flag = {
        let mut guard = lock(state);
        if guard.probing {
            return Err("Автотест уже идёт".into());
        }
        guard.probe_cancel.store(false, Ordering::SeqCst);
        guard.probing = true;
        guard.want_bypass = false;
        guard.message = "Идёт автотест стратегий…".into();
        guard.probe_cancel.clone()
    };
    crate::events::notify_bypass(&app, false);
    // Что бы ни случилось дальше — флаг probing снимаем.
    let result = run_probe_inner(&app, state, &cancel_flag);
    if result.is_err() {
        stop_all(state);
    }
    {
        let mut guard = lock(state);
        guard.probing = false;
        guard.probe_cancel.store(false, Ordering::SeqCst);
        if let Err(e) = &result {
            guard.message = e.clone();
        }
    }
    result
}

fn run_probe_inner(
    app: &AppHandle,
    state: &SharedState,
    cancel_flag: &std::sync::atomic::AtomicBool,
) -> Result<ProbeResult, String> {
    let app = app.clone();
    stop_all(state);

    let strategies = list_strategies()?;
    if strategies.is_empty() {
        return Err("Нет стратегий — сначала обнови Flowseal".into());
    }
    let env = flowseal::evaluate_env(&zapret_dir());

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

        // Drop any previous child without holding the mutex during taskkill/spawn.
        stop_all(state);
        if cancel_flag.load(Ordering::SeqCst) {
            aborted = true;
            break;
        }

        match start_strategy(strategy, None, Some(&env)) {
            Ok(child) => {
                let mut guard = lock(state);
                if cancel_flag.load(Ordering::SeqCst) {
                    drop(guard);
                    reap_child(child);
                    kill_winws();
                    aborted = true;
                    break;
                }
                guard.child = Some(child);
                guard.strategy = Some(strategy.id.clone());
                guard.message = format!("Тест: {}", strategy.name);
            }
            Err(e) => {
                log::warn!("автотест {}: не запустилась: {e}", strategy.name);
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

        // Interruptible wait for winws settle (mutex free).
        for _ in 0..8 {
            if cancel_flag.load(Ordering::SeqCst) {
                aborted = true;
                break;
            }
            thread::sleep(Duration::from_millis(400));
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
        log::info!(
            "автотест {}: {score}/{} · {}",
            strategy.name,
            TARGETS.len(),
            targets
                .iter()
                .map(|t| format!(
                    "{}={}{}",
                    t.name,
                    if t.ok { "ok" } else { "fail" },
                    if t.ok || t.detail.is_empty() {
                        String::new()
                    } else {
                        format!(" ({})", t.detail)
                    }
                ))
                .collect::<Vec<_>>()
                .join(", ")
        );
        results.push(ProbeStrategyResult {
            id: strategy.id.clone(),
            name: strategy.name.clone(),
            score,
            targets,
        });

        if best.as_ref().map(|(_, _, s)| *s).unwrap_or(0) < score {
            best = Some((strategy.id.clone(), strategy.name.clone(), score));
        }

        stop_all(state);
        thread::sleep(Duration::from_millis(200));

        if score == TARGETS.len() as u32 {
            break;
        }
    }

    kill_winws();

    let tested_at = {
        use std::time::{SystemTime, UNIX_EPOCH};
        let secs = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        // Simple ISO-ish UTC stamp without chrono crate.
        Some(format!("{secs}"))
    };

    let (best_id, best_name, message) = if aborted {
        (
            best.as_ref().map(|(id, _, _)| id.clone()),
            best.as_ref().map(|(_, name, _)| name.clone()),
            "Проверка остановлена".into(),
        )
    } else {
        match best {
            Some((id, name, score)) if score > 0 => {
                let _ = update_config(|c| c.last_good_strategy = Some(id.clone()));
                (
                    Some(id.clone()),
                    Some(name.clone()),
                    if score == TARGETS.len() as u32 {
                        format!("Лучший вариант: {name}")
                    } else {
                        format!(
                            "Лучший вариант: {name} (Discord/YouTube: {score}/{})",
                            TARGETS.len()
                        )
                    },
                )
            }
            _ => (
                None,
                None,
                "Ни один вариант сейчас не открыл Discord и YouTube.".into(),
            ),
        }
    };
    log::info!(
        "автотест завершён{}: {message}",
        if aborted { " (прерван)" } else { "" }
    );

    let result = ProbeResult {
        best_id: best_id.clone(),
        best_name: best_name.clone(),
        results: results.clone(),
        message: message.clone(),
        tested_at: tested_at.clone(),
        aborted,
    };
    // Persist even partial runs so the UI can show history.
    if !results.is_empty() {
        let _ = update_config(|c| c.last_probe = Some(result.clone()));
    }

    {
        let old = {
            let mut guard = lock(state);
            guard.strategy = best_id.clone();
            guard.message = message.clone();
            guard.child.take()
        };
        if let Some(c) = old {
            reap_child(c);
        }
        kill_winws();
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

    Ok(result)
}

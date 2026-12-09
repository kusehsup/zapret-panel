//! Жизненный цикл winws / winws2.

use crate::flowseal::{self, LaunchSpec, WINWS_NAMES};
use crate::paths::zapret_dir;
use crate::state::{SharedState, StrategyInfo};
use crate::sync::lock;
use crate::winproc;
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read};
use std::process::{Child, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};

static WINWS_RUNNING_CACHE: AtomicBool = AtomicBool::new(false);

pub fn mark_winws_running(running: bool) {
    WINWS_RUNNING_CACHE.store(running, Ordering::SeqCst);
}

pub fn winws_running_cached() -> bool {
    WINWS_RUNNING_CACHE.load(Ordering::SeqCst)
}

/// Реальная проверка по списку процессов (быстро, без запуска tasklist).
pub fn winws_running() -> bool {
    let running = winproc::any_running(WINWS_NAMES);
    mark_winws_running(running);
    running
}

/// Убить все winws/winws2 (включая запущенные не панелью) и дождаться выхода,
/// чтобы WinDivert освободился до следующего старта.
pub fn kill_winws() {
    let failed = winproc::kill_by_name(WINWS_NAMES, Duration::from_millis(1500));
    if failed > 0 {
        log::warn!("winws: не удалось завершить {failed} процесс(ов) — нет прав?");
    }
    mark_winws_running(winws_running());
}

pub fn reap_child(mut child: Child) {
    let _ = child.kill();
    let _ = child.wait();
}

pub fn sync_child(child: &mut Option<Child>) {
    if let Some(c) = child.as_mut() {
        match c.try_wait() {
            Ok(None) => mark_winws_running(true),
            Ok(Some(_)) | Err(_) => {
                *child = None;
                mark_winws_running(false);
            }
        }
    }
}

/// Остановить отслеживаемый процесс и все winws. Lock берётся только чтобы
/// забрать `Child`; ожидание — уже без lock'а.
pub fn stop_all(state: &SharedState) {
    let old = lock(state).child.take();
    if let Some(c) = old {
        reap_child(c);
    }
    kill_winws();
}

pub fn list_strategies() -> Result<Vec<StrategyInfo>, String> {
    flowseal::list_strategies(&zapret_dir())
}

pub fn find_strategy(id: &str) -> Result<StrategyInfo, String> {
    list_strategies()?
        .into_iter()
        .find(|s| s.id == id)
        .ok_or_else(|| format!("Стратегия не найдена: {id}"))
}

fn attach_log_reader<R: Read + Send + 'static>(app: AppHandle, stream: R) {
    thread::spawn(move || {
        let reader = BufReader::new(stream);
        for line in reader.split(b'\n').map_while(Result::ok) {
            let line = String::from_utf8_lossy(&line).trim_end().to_string();
            if !line.is_empty() {
                let _ = app.emit("winws-log", line);
            }
        }
    });
}

fn spawn(spec: &LaunchSpec, with_logs: bool) -> Result<Child, String> {
    let mut cmd = winproc::hidden_command(&spec.exe);
    cmd.args(&spec.args)
        .current_dir(&spec.cwd)
        .stdin(Stdio::null());
    if with_logs {
        cmd.stdout(Stdio::piped()).stderr(Stdio::piped());
    } else {
        cmd.stdout(Stdio::null()).stderr(Stdio::null());
    }
    cmd.spawn().map_err(|e| {
        if winproc::is_elevated() {
            format!("Не удалось запустить {}: {e}", spec.exe.display())
        } else {
            format!("Не удалось запустить winws — нужны права администратора: {e}")
        }
    })
}

/// Запустить стратегию. `env` — переменные сборки (см.
/// [`flowseal::evaluate_env`]); `None` — вычислить сейчас.
///
/// Если winws завершается в первые полсекунды (битые аргументы, нет прав,
/// занят WinDivert) — это ошибка, а не «запущено».
pub fn start_strategy(
    strategy: &StrategyInfo,
    app: Option<&AppHandle>,
    env: Option<&HashMap<String, String>>,
) -> Result<Child, String> {
    if !winproc::is_elevated() {
        return Err("Нужны права администратора, чтобы запустить zapret".into());
    }
    kill_winws();
    let root = zapret_dir();
    let owned_env;
    let env = match env {
        Some(e) => e,
        None => {
            owned_env = flowseal::evaluate_env(&root);
            &owned_env
        }
    };
    flowseal::ensure_tcp_timestamps();
    let spec = flowseal::build_launch(&root, strategy, env)?;
    log::info!(
        "start {} · {} {:?}",
        strategy.name,
        spec.exe.display(),
        spec.args
    );

    let mut child = spawn(&spec, app.is_some())?;
    if let Some(app) = app {
        let _ = app.emit(
            "winws-log",
            format!("▶ {} · {}", strategy.name, spec.exe.display()),
        );
        if let Some(out) = child.stdout.take() {
            attach_log_reader(app.clone(), out);
        }
        if let Some(err) = child.stderr.take() {
            attach_log_reader(app.clone(), err);
        }
    }

    let deadline = Instant::now() + Duration::from_millis(600);
    while Instant::now() < deadline {
        if let Ok(Some(status)) = child.try_wait() {
            mark_winws_running(false);
            log::warn!(
                "{}: процесс завершился сразу, код {:?}",
                strategy.name,
                status.code()
            );
            return Err(format!(
                "{} сразу завершился (код {}). Подробности — в журнале.",
                spec.exe.file_name().unwrap_or_default().to_string_lossy(),
                status.code().map_or("?".into(), |c| c.to_string())
            ));
        }
        thread::sleep(Duration::from_millis(50));
    }
    mark_winws_running(true);
    Ok(child)
}

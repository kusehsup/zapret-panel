use crate::state::{zapret_dir, StrategyInfo};
use std::fs;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;
use tauri::{AppHandle, Emitter};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

static WINWS_RUNNING_CACHE: AtomicBool = AtomicBool::new(false);

pub fn mark_winws_running(running: bool) {
    WINWS_RUNNING_CACHE.store(running, Ordering::SeqCst);
}

pub fn winws_running_cached() -> bool {
    WINWS_RUNNING_CACHE.load(Ordering::SeqCst)
}

#[allow(dead_code)]
pub fn winws_running() -> bool {
    let mut cmd = Command::new("tasklist");
    cmd.args(["/FI", "IMAGENAME eq winws.exe", "/NH"]);
    #[cfg(windows)]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let running = match cmd.output() {
        Ok(out) => {
            let text = String::from_utf8_lossy(&out.stdout).to_ascii_lowercase();
            text.contains("winws.exe")
        }
        Err(_) => false,
    };
    mark_winws_running(running);
    running
}

/// Kill winws without long settle sleep (safe for probe loops / UI path).
pub fn kill_winws() {
    kill_winws_with_settle(false);
}

pub fn kill_winws_with_settle(settle: bool) {
    let mut cmd = Command::new("taskkill");
    cmd.args(["/IM", "winws.exe", "/F"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let _ = cmd.status();
    mark_winws_running(false);
    if settle {
        thread::sleep(Duration::from_millis(200));
    }
}

pub fn take_child(child: &mut Option<Child>) -> Option<Child> {
    child.take()
}

pub fn reap_child(mut child: Child) {
    let _ = child.kill();
    let _ = child.wait();
}

/// Stop tracked child + winws. Prefer calling this OUTSIDE the AppState mutex.
#[allow(dead_code)]
pub fn stop_child(child: &mut Option<Child>) {
    if let Some(c) = child.take() {
        reap_child(c);
    }
    kill_winws();
}

pub fn sync_child(child: &mut Option<Child>) {
    if let Some(c) = child.as_mut() {
        match c.try_wait() {
            Ok(Some(_)) => {
                *child = None;
                mark_winws_running(false);
            }
            Ok(None) => {
                mark_winws_running(true);
            }
            Err(_) => {
                *child = None;
                mark_winws_running(false);
            }
        }
    }
}

pub fn list_strategies() -> Result<Vec<StrategyInfo>, String> {
    let dir = zapret_dir();
    if !dir.exists() {
        return Ok(vec![]);
    }

    let mut out = Vec::new();
    let entries = fs::read_dir(&dir).map_err(|e| e.to_string())?;
    for entry in entries.flatten() {
        let path = entry.path();
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        let lower = name.to_ascii_lowercase();
        if !(lower.starts_with("general") && lower.ends_with(".bat")) {
            continue;
        }
        let stem = name.trim_end_matches(".bat").trim_end_matches(".BAT");
        let id = stem
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() {
                    c.to_ascii_lowercase()
                } else {
                    '-'
                }
            })
            .collect::<String>();
        out.push(StrategyInfo {
            id,
            name: stem.to_string(),
            path: path.to_string_lossy().to_string(),
        });
    }
    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    Ok(out)
}

fn ensure_user_lists(root: &Path) {
    let lists = root.join("lists");
    let _ = fs::create_dir_all(&lists);
    for name in [
        "list-general-user.txt",
        "list-exclude-user.txt",
        "list-exclude.txt",
        "ipset-exclude-user.txt",
        "ipset-exclude.txt",
    ] {
        let path = lists.join(name);
        if !path.exists() {
            let _ = fs::write(path, "");
        }
    }
}

fn game_filter_ports(root: &Path) -> (String, String) {
    let flag = root.join("utils").join("game_filter.enabled");
    if !flag.exists() {
        return ("12".into(), "12".into());
    }
    let mode = fs::read_to_string(&flag)
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase();
    match mode.as_str() {
        "all" => ("1024-65535".into(), "1024-65535".into()),
        "tcp" => ("1024-65535".into(), "12".into()),
        "udp" => ("12".into(), "1024-65535".into()),
        _ => ("12".into(), "12".into()),
    }
}

fn expand_vars(raw: &str, root: &Path, strategy_name: &str) -> String {
    let bin = format!("{}\\", root.join("bin").to_string_lossy());
    let lists = format!("{}\\", root.join("lists").to_string_lossy());
    let root_slash = format!("{}\\", root.to_string_lossy());
    let (tcp, udp) = game_filter_ports(root);

    raw.replace("%BIN%", &bin)
        .replace("%LISTS%", &lists)
        .replace("%~dp0", &root_slash)
        .replace("%~n0", strategy_name)
        .replace("%GameFilterTCP%", &tcp)
        .replace("%GameFilterUDP%", &udp)
        .replace('/', "\\")
}

fn tokenize(command_line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut in_quotes = false;
    for ch in command_line.chars() {
        match ch {
            '"' => in_quotes = !in_quotes,
            c if c.is_whitespace() && !in_quotes => {
                if !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                }
            }
            c => cur.push(c),
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

/// Extract winws.exe argv from a Flowseal general*.bat without running cmd/start.
pub fn parse_winws_args(strategy: &StrategyInfo) -> Result<(PathBuf, Vec<String>), String> {
    let root = zapret_dir();
    let bat = PathBuf::from(&strategy.path);
    let raw = fs::read_to_string(&bat).map_err(|e| format!("Не прочитать {}: {e}", strategy.path))?;

    let mut joined = String::new();
    let mut collecting = false;
    for line in raw.lines() {
        let trimmed = line.trim();
        if !collecting {
            let lower = trimmed.to_ascii_lowercase();
            if lower.contains("winws.exe") && (lower.contains("start ") || lower.contains("\"%bin%winws.exe\"")) {
                collecting = true;
                joined.push_str(trimmed.trim_end_matches('^').trim());
                joined.push(' ');
                if !trimmed.ends_with('^') {
                    break;
                }
                continue;
            }
        } else {
            joined.push_str(trimmed.trim_end_matches('^').trim());
            joined.push(' ');
            if !trimmed.ends_with('^') {
                break;
            }
        }
    }

    if joined.is_empty() {
        return Err(format!("В {} не найден запуск winws.exe", strategy.name));
    }

    let expanded = expand_vars(&joined, &root, &strategy.name);
    let tokens = tokenize(&expanded);
    let winws_idx = tokens
        .iter()
        .position(|t| t.to_ascii_lowercase().ends_with("winws.exe"))
        .ok_or_else(|| "Не удалось найти путь к winws.exe в bat".to_string())?;

    let exe = PathBuf::from(&tokens[winws_idx]);
    let args = tokens[winws_idx + 1..].to_vec();
    if !exe.exists() {
        return Err(format!("winws.exe не найден: {}", exe.display()));
    }
    Ok((exe, args))
}

fn attach_log_reader(app: AppHandle, child: &mut Child) {
    if let Some(stdout) = child.stdout.take() {
        let app_out = app.clone();
        thread::spawn(move || {
            let reader = BufReader::new(stdout);
            for line in reader.lines().flatten() {
                let _ = app_out.emit("winws-log", line);
            }
        });
    }
    if let Some(stderr) = child.stderr.take() {
        let app_err = app.clone();
        thread::spawn(move || {
            let reader = BufReader::new(stderr);
            for line in reader.lines().flatten() {
                let _ = app_err.emit("winws-log", line);
            }
        });
    }
}

pub fn start_strategy(strategy: &StrategyInfo, app: Option<&AppHandle>) -> Result<Child, String> {
    kill_winws_with_settle(true);
    let root = zapret_dir();
    ensure_user_lists(&root);

    let (exe, args) = parse_winws_args(strategy)?;
    let bin_dir = root.join("bin");

    let mut cmd = Command::new(&exe);
    cmd.args(&args)
        .current_dir(&bin_dir)
        .stdin(Stdio::null());

    if app.is_some() {
        cmd.stdout(Stdio::piped()).stderr(Stdio::piped());
    } else {
        cmd.stdout(Stdio::null()).stderr(Stdio::null());
    }

    #[cfg(windows)]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    let mut child = cmd.spawn().map_err(|e| {
        format!(
            "Не удалось запустить winws.exe скрыто. Запусти панель от администратора: {e}"
        )
    })?;
    mark_winws_running(true);

    if let Some(app) = app {
        let _ = app.emit(
            "winws-log",
            format!("▶ {} · {}", strategy.name, exe.display()),
        );
        attach_log_reader(app.clone(), &mut child);
    }

    Ok(child)
}

//! Всё, что знает о формате сборки Flowseal (zapret-discord-youtube).
//!
//! Поддерживаются обе линейки:
//! * 1.x — `bin\winws.exe`, game filter = одно слово в `utils\game_filter.enabled`;
//! * 2.x — `bin\winws2.exe` (zapret2), Lua-скрипты, `%YoutubeWS*%`,
//!   game filter в формате `mode=/tcp=/udp=`.
//!
//! Команда запуска извлекается из `general*.bat` так же, как это делает сам
//! `service.bat` при установке службы. Переменные (`%GameFilterTCP%`,
//! `%YoutubeWSProfile%`, …) вычисляет сам `service.bat` — так панель не
//! дублирует его логику и переживёт её изменения.

use crate::state::StrategyInfo;
use crate::winproc::{hidden_command, is_elevated};
use std::collections::HashMap;
use std::fs;
use std::io::Read;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

/// Имена бинарников обхода во всех поддерживаемых версиях.
pub const WINWS_NAMES: &[&str] = &["winws.exe", "winws2.exe"];

const GAME_RANGE_DEFAULT: &str = "1024-65535";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Generation {
    V1,
    V2,
}

pub fn generation(root: &Path) -> Generation {
    if root.join("bin").join("winws2.exe").exists() {
        Generation::V2
    } else {
        Generation::V1
    }
}

/// id стратегии из имени файла. Формат не менять: по нему хранится
/// `last_good_strategy` у существующих пользователей.
pub fn strategy_id(stem: &str) -> String {
    stem.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect()
}

pub fn list_strategies(root: &Path) -> Result<Vec<StrategyInfo>, String> {
    if !root.exists() {
        return Ok(vec![]);
    }
    let mut out = Vec::new();
    let entries = fs::read_dir(root).map_err(|e| format!("{}: {e}", root.display()))?;
    for entry in entries.flatten() {
        let path = entry.path();
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        let lower = name.to_ascii_lowercase();
        if !(lower.starts_with("general") && lower.ends_with(".bat")) {
            continue;
        }
        let stem = &name[..name.len() - 4];
        out.push(StrategyInfo {
            id: strategy_id(stem),
            name: stem.to_string(),
            path: path.to_string_lossy().to_string(),
        });
    }
    out.sort_by(|a, b| natural_cmp(&a.name, &b.name));
    Ok(out)
}

/// Естественный порядок: `ALT2` раньше `ALT10`, регистр не важен.
fn natural_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    let (la, lb) = (a.to_lowercase(), b.to_lowercase());
    let (mut ia, mut ib) = (la.chars().peekable(), lb.chars().peekable());
    loop {
        match (ia.peek().copied(), ib.peek().copied()) {
            (None, None) => return a.cmp(b),
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(x), Some(y)) if x.is_ascii_digit() && y.is_ascii_digit() => {
                let take = |it: &mut std::iter::Peekable<std::str::Chars>| {
                    let mut n = String::new();
                    while let Some(c) = it.peek().copied().filter(char::is_ascii_digit) {
                        n.push(c);
                        it.next();
                    }
                    n.trim_start_matches('0').to_string()
                };
                let (na, nb) = (take(&mut ia), take(&mut ib));
                let ord = na.len().cmp(&nb.len()).then_with(|| na.cmp(&nb));
                if ord != Ordering::Equal {
                    return ord;
                }
            }
            (Some(x), Some(y)) => {
                if x != y {
                    return x.cmp(&y);
                }
                ia.next();
                ib.next();
            }
        }
    }
}

/// Сырая команда запуска из bat: имя exe и строка аргументов
/// (с неразвёрнутыми `%VAR%`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawCommand {
    pub exe_name: String,
    pub args: String,
}

/// Повторяет разбор из `service.bat`: ищем строку `start ...winws(2).exe"`,
/// собираем продолжения по `^`. Пустые строки пропускаются (`for /f` в
/// `service.bat` их тоже не видит) — в 2.x ими разделены профили.
pub fn extract_command(bat: &str) -> Option<RawCommand> {
    let mut exe_name: Option<String> = None;
    let mut args = String::new();

    for line in bat.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with(';') {
            continue;
        }

        let piece = if exe_name.is_none() {
            if !line.to_ascii_lowercase().starts_with("start ") {
                continue;
            }
            let lower = line.to_ascii_lowercase();
            let Some((name, idx)) = WINWS_NAMES
                .iter()
                .filter_map(|n| lower.find(&format!("{n}\"")).map(|i| (*n, i)))
                .min_by_key(|(_, i)| *i)
            else {
                continue;
            };
            exe_name = Some(name.to_string());
            &line[idx + name.len() + 1..]
        } else {
            line
        };

        let (body, more) = match piece.strip_suffix('^') {
            Some(rest) => (rest, true),
            None => (piece, false),
        };
        let body = body.trim();
        if !body.is_empty() {
            if !args.is_empty() {
                args.push(' ');
            }
            args.push_str(body);
        }
        if !more {
            return exe_name.map(|exe_name| RawCommand { exe_name, args });
        }
    }

    // Файл закончился на `^` — cmd в этом случае тоже выполнит то, что есть.
    exe_name.map(|exe_name| RawCommand { exe_name, args })
}

/// Развернуть `%VAR%` как cmd: неизвестная переменная → пустая строка,
/// `%%` → `%`, одиночный `%` без пары остаётся как есть.
pub fn expand_vars(raw: &str, vars: &HashMap<String, String>) -> String {
    let mut out = String::with_capacity(raw.len() * 2);
    let mut rest = raw;
    while let Some(start) = rest.find('%') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        if let Some(stripped) = after.strip_prefix('%') {
            out.push('%');
            rest = stripped;
            continue;
        }
        match after.find('%') {
            Some(end) => {
                let name = &after[..end];
                let valid =
                    !name.is_empty() && !name.contains(char::is_whitespace) && !name.contains('"');
                if valid {
                    if let Some(v) = vars.get(&name.to_ascii_uppercase()) {
                        out.push_str(v);
                    }
                    rest = &after[end + 1..];
                } else {
                    out.push('%');
                    rest = after;
                }
            }
            None => {
                out.push('%');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// Разбить строку аргументов на argv по правилам cmd/CRT: кавычки
/// группируют, `^` вне кавычек экранирует следующий символ
/// (`--dpi-desync-fake-tls=^!` → `--dpi-desync-fake-tls=!`).
pub fn tokenize(command_line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut in_quotes = false;
    let mut has_token = false;
    let mut chars = command_line.chars();
    while let Some(ch) = chars.next() {
        match ch {
            '^' if !in_quotes => {
                if let Some(next) = chars.next() {
                    cur.push(next);
                    has_token = true;
                }
            }
            '"' => {
                in_quotes = !in_quotes;
                has_token = true;
            }
            c if c.is_whitespace() && !in_quotes => {
                if has_token {
                    out.push(std::mem::take(&mut cur));
                    has_token = false;
                }
            }
            c => {
                cur.push(c);
                has_token = true;
            }
        }
    }
    if has_token {
        out.push(cur);
    }
    out
}

fn dir_with_slash(p: &Path) -> String {
    let mut s = p.to_string_lossy().to_string();
    if !s.ends_with('\\') {
        s.push('\\');
    }
    s
}

fn base_vars(root: &Path) -> HashMap<String, String> {
    let mut vars = HashMap::new();
    vars.insert("BIN".into(), dir_with_slash(&root.join("bin")));
    vars.insert("LISTS".into(), dir_with_slash(&root.join("lists")));
    vars.insert("LUA".into(), dir_with_slash(&root.join("lua")));
    vars
}

/// `%~dp0` / `%~n0` — не пара `%…%`, а параметры bat-файла; подставляем до
/// общего разворачивания.
fn expand_bat_params(raw: &str, root: &Path, strategy_name: &str) -> String {
    raw.replace("%~dp0", &dir_with_slash(root))
        .replace("%~n0", strategy_name)
}

// ---------------------------------------------------------------------------
// Переменные из service.bat
// ---------------------------------------------------------------------------

fn service_supports(service_bat: &str, command: &str) -> bool {
    // Неизвестная команда в service.bat уводит в ветку «запросить права
    // администратора» с UAC и меню — вызываем только то, что точно есть.
    service_bat.contains(&format!("\"%~1\"==\"{command}\""))
}

/// Вызвать `service.bat load_*` и забрать получившиеся переменные окружения.
fn evaluate_with_service(root: &Path) -> Result<HashMap<String, String>, String> {
    let service = root.join("service.bat");
    let text = fs::read(&service).map_err(|e| format!("service.bat: {e}"))?;
    let text = String::from_utf8_lossy(&text);

    let mut script = String::new();
    for command in ["load_game_filter", "load_youtube_ws", "load_user_lists"] {
        if service_supports(&text, command) {
            script.push_str(&format!(
                "call \"{}\" {command} >nul 2>&1 & ",
                service.display()
            ));
        }
    }
    script.push_str("set");

    let mut child = hidden_command("cmd.exe")
        // /u — вывод встроенных команд в UTF-16, /s — снять внешние кавычки.
        .raw_arg(format!("/d /u /s /c \"{script}\""))
        .current_dir(root)
        .env("NO_UPDATE_CHECK", "1")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("cmd.exe: {e}"))?;

    let mut stdout = child.stdout.take().ok_or("нет stdout")?;
    let reader = thread::spawn(move || {
        let mut buf = Vec::new();
        let _ = stdout.read_to_end(&mut buf);
        buf
    });

    let deadline = Instant::now() + Duration::from_secs(15);
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if Instant::now() < deadline => thread::sleep(Duration::from_millis(20)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return Err("service.bat не ответил за 15 с".into());
            }
        }
    }
    let buf = reader.join().map_err(|_| "чтение вывода cmd")?;
    let units: Vec<u16> = buf
        .chunks_exact(2)
        .map(|c| u16::from_le_bytes([c[0], c[1]]))
        .collect();
    let text = String::from_utf16_lossy(&units);

    let mut vars = HashMap::new();
    for line in text.lines() {
        if let Some((k, v)) = line.split_once('=') {
            if !k.is_empty() {
                vars.insert(k.to_ascii_uppercase(), v.to_string());
            }
        }
    }
    if !vars.contains_key("GAMEFILTERTCP") {
        return Err("service.bat не выставил GameFilterTCP".into());
    }
    Ok(vars)
}

/// Запасной вариант, если service.bat недоступен: game filter читаем сами,
/// YouTube WS выключен.
fn evaluate_native(root: &Path) -> HashMap<String, String> {
    let gf = read_game_filter(root);
    let (tcp, udp) = match gf.mode {
        GameMode::Off => ("12".to_string(), "12".to_string()),
        GameMode::All => (gf.tcp_range.clone(), gf.udp_range.clone()),
        GameMode::Tcp => (gf.tcp_range.clone(), "12".to_string()),
        GameMode::Udp => ("12".to_string(), gf.udp_range.clone()),
    };
    let mut vars = HashMap::new();
    let game = match gf.mode {
        GameMode::Udp => udp.clone(),
        GameMode::Off => "12".into(),
        _ => tcp.clone(),
    };
    vars.insert("GAMEFILTER".into(), game);
    vars.insert("GAMEFILTERTCP".into(), tcp);
    vars.insert("GAMEFILTERUDP".into(), udp);
    vars
}

/// Переменные окружения сборки, нужные для разворачивания bat.
pub fn evaluate_env(root: &Path) -> HashMap<String, String> {
    let vars = match evaluate_with_service(root) {
        Ok(v) => v,
        Err(e) => {
            log::warn!("flowseal: {e}; использую встроенный расчёт переменных");
            evaluate_native(root)
        }
    };
    ensure_user_lists(root);
    vars
}

// ---------------------------------------------------------------------------
// Запуск
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct LaunchSpec {
    pub exe: PathBuf,
    pub args: Vec<String>,
    pub cwd: PathBuf,
}

pub fn build_launch(
    root: &Path,
    strategy: &StrategyInfo,
    env: &HashMap<String, String>,
) -> Result<LaunchSpec, String> {
    let bytes =
        fs::read(&strategy.path).map_err(|e| format!("Не прочитать {}: {e}", strategy.path))?;
    let text = String::from_utf8_lossy(&bytes);
    let raw = extract_command(&text)
        .ok_or_else(|| format!("В «{}» не найдена команда запуска winws", strategy.name))?;

    let mut vars = env.clone();
    vars.extend(base_vars(root));
    let args = tokenize(&expand_vars(
        &expand_bat_params(&raw.args, root, &strategy.name),
        &vars,
    ));

    let bin = root.join("bin");
    let exe = bin.join(&raw.exe_name);
    if !exe.exists() {
        return Err(format!("{} не найден: {}", raw.exe_name, exe.display()));
    }
    Ok(LaunchSpec {
        exe,
        args,
        cwd: bin,
    })
}

/// То же, что делает `service.bat status_zapret` перед запуском: включает
/// TCP timestamps (нужно части стратегий). Один раз за сессию, только с
/// правами администратора.
pub fn ensure_tcp_timestamps() {
    static DONE: AtomicBool = AtomicBool::new(false);
    if !is_elevated() || DONE.swap(true, Ordering::SeqCst) {
        return;
    }
    let _ = hidden_command("netsh")
        .args(["interface", "tcp", "set", "global", "timestamps=enabled"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}

/// Пользовательские списки. 2.x требует, чтобы они не были пустыми
/// («Never leave this file empty»), поэтому пустые файлы, оставшиеся от
/// старой панели, тоже заполняются заглушкой.
pub fn ensure_user_lists(root: &Path) {
    let lists = root.join("lists");
    if fs::create_dir_all(&lists).is_err() {
        return;
    }
    let defaults: [(&str, &str); 3] = [
        ("ipset-exclude-user.txt", "203.0.113.113/32\r\n"),
        (
            "list-general-user.txt",
            "# Never leave this file empty\r\ndomain.example.abc\r\n",
        ),
        ("list-exclude-user.txt", "domain.example.abc\r\n"),
    ];
    for (name, content) in defaults {
        let path = lists.join(name);
        let empty = fs::read_to_string(&path)
            .map(|s| s.trim().is_empty())
            .unwrap_or(true);
        if empty {
            let _ = fs::write(&path, content);
        }
    }
    for name in ["list-exclude.txt", "ipset-exclude.txt"] {
        let path = lists.join(name);
        if !path.exists() {
            let _ = fs::write(path, "");
        }
    }
}

// ---------------------------------------------------------------------------
// Game filter
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GameMode {
    Off,
    All,
    Tcp,
    Udp,
}

impl GameMode {
    pub fn as_str(self) -> &'static str {
        match self {
            GameMode::Off => "off",
            GameMode::All => "all",
            GameMode::Tcp => "tcp",
            GameMode::Udp => "udp",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "off" | "disabled" => Some(GameMode::Off),
            "all" => Some(GameMode::All),
            "tcp" => Some(GameMode::Tcp),
            "udp" => Some(GameMode::Udp),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GameFilter {
    pub mode: GameMode,
    pub tcp_range: String,
    pub udp_range: String,
}

fn game_flag_path(root: &Path) -> PathBuf {
    root.join("utils").join("game_filter.enabled")
}

/// Разбор `game_filter.enabled` в обоих форматах (повторяет service.bat 2.x,
/// который понимает и старый формат).
pub fn parse_game_filter(raw: Option<&str>, gen: Generation) -> GameFilter {
    let mut gf = GameFilter {
        mode: GameMode::Off,
        tcp_range: GAME_RANGE_DEFAULT.into(),
        udp_range: GAME_RANGE_DEFAULT.into(),
    };
    let Some(raw) = raw else {
        return gf;
    };

    if gen == Generation::V1 {
        // 1.x: первая строка — режим; любой непустой неизвестный → udp
        // (так устроен service.bat 1.x).
        let first = raw.lines().map(str::trim).find(|l| !l.is_empty());
        gf.mode = match first.map(|s| s.to_ascii_lowercase()) {
            Some(m) if m == "all" => GameMode::All,
            Some(m) if m == "tcp" => GameMode::Tcp,
            Some(_) => GameMode::Udp,
            None => GameMode::Udp,
        };
        return gf;
    }

    for line in raw.lines() {
        let line = line.trim();
        let (k, v) = match line.split_once('=') {
            Some((k, v)) => (k.trim().to_ascii_lowercase(), v.trim().to_string()),
            None => (line.to_ascii_lowercase(), String::new()),
        };
        match k.as_str() {
            "mode" => gf.mode = GameMode::parse(&v).unwrap_or(GameMode::Off),
            "all" => gf.mode = GameMode::All,
            "tcp" if v.is_empty() => gf.mode = GameMode::Tcp,
            "udp" if v.is_empty() => gf.mode = GameMode::Udp,
            "tcp" if valid_ranges(&v) => gf.tcp_range = v,
            "udp" if valid_ranges(&v) => gf.udp_range = v,
            _ => {}
        }
    }
    gf
}

fn valid_ranges(s: &str) -> bool {
    let s: String = s.chars().filter(|c| !c.is_whitespace()).collect();
    !s.is_empty()
        && s.split(',').all(|item| {
            let mut parts = item.splitn(2, '-');
            let ok = |p: Option<&str>| {
                p.and_then(|x| x.parse::<u32>().ok())
                    .is_some_and(|n| (1..=65535).contains(&n))
            };
            match (parts.next(), parts.next()) {
                (a, None) => ok(a),
                (a, b) => ok(a) && ok(b),
            }
        })
}

pub fn read_game_filter(root: &Path) -> GameFilter {
    let raw = fs::read_to_string(game_flag_path(root)).ok();
    parse_game_filter(raw.as_deref(), generation(root))
}

pub fn write_game_filter(root: &Path, mode: GameMode) -> Result<(), String> {
    let path = game_flag_path(root);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    match generation(root) {
        Generation::V1 => {
            if mode == GameMode::Off {
                if path.exists() {
                    fs::remove_file(&path).map_err(|e| e.to_string())?;
                }
                Ok(())
            } else {
                fs::write(&path, format!("{}\r\n", mode.as_str())).map_err(|e| e.to_string())
            }
        }
        Generation::V2 => {
            // Сохраняем пользовательские диапазоны портов.
            let current = read_game_filter(root);
            let mode_s = if mode == GameMode::Off {
                "disabled"
            } else {
                mode.as_str()
            };
            let raw = format!(
                "mode={mode_s}\r\ntcp={}\r\nudp={}\r\n",
                current.tcp_range, current.udp_range
            );
            fs::write(&path, raw).map_err(|e| e.to_string())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIX: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures");

    #[test]
    fn natural_order() {
        let mut v = vec![
            "general (ALT10)",
            "general (ALT2)",
            "general",
            "general (ALT)",
            "general (FAKE TLS AUTO)",
            "general (ALT11)",
            "general (ALT3)",
        ];
        v.sort_by(|a, b| natural_cmp(a, b));
        assert_eq!(
            v,
            [
                "general",
                "general (ALT)",
                "general (ALT2)",
                "general (ALT3)",
                "general (ALT10)",
                "general (ALT11)",
                "general (FAKE TLS AUTO)",
            ]
        );
    }

    fn fixture(ver: &str, name: &str) -> String {
        fs::read_to_string(format!("{FIX}/flowseal-{ver}/{name}")).unwrap()
    }

    fn vars_v2() -> HashMap<String, String> {
        let mut v = HashMap::new();
        v.insert("GAMEFILTERTCP".into(), "12".into());
        v.insert("GAMEFILTERUDP".into(), "12".into());
        v.insert(
            "YOUTUBEWSOPTIONS".into(),
            "--wf-tcp-empty=1 --lua-init=@\"..\\lua\\wssize-retry.lua\"".into(),
        );
        v.insert(
            "YOUTUBEWSPROFILE".into(),
            "--name=GooglevideoWS --filter-tcp=443 --new".into(),
        );
        v.extend(base_vars(Path::new(r"C:\z")));
        v
    }

    #[test]
    fn ids_are_stable() {
        assert_eq!(
            strategy_id("general (FAKE TLS AUTO ALT2)"),
            "general--fake-tls-auto-alt2-"
        );
        assert_eq!(strategy_id("general"), "general");
    }

    #[test]
    fn extracts_all_v1_fixtures() {
        for name in [
            "general.bat",
            "general (ALT).bat",
            "general (FAKE TLS AUTO).bat",
            "general (SIMPLE FAKE).bat",
        ] {
            let raw = extract_command(&fixture("1.10.1", name)).unwrap_or_else(|| panic!("{name}"));
            assert_eq!(raw.exe_name, "winws.exe");
            assert!(
                raw.args.starts_with("--wf-tcp="),
                "{name}: {}",
                &raw.args[..40]
            );
            assert!(raw.args.contains("--new"));
            assert!(!raw.args.ends_with('^'));
            let argv = tokenize(&raw.args);
            assert!(argv.iter().all(|a| !a.contains('^')), "{name}");
        }
    }

    #[test]
    fn extracts_all_v2_fixtures_across_blank_lines() {
        for name in [
            "general.bat",
            "general (ALT).bat",
            "general (FAKE TLS AUTO).bat",
            "general (SIMPLE FAKE).bat",
        ] {
            let text = fixture("2.0.0", name);
            let raw = extract_command(&text).unwrap_or_else(|| panic!("{name}"));
            assert_eq!(raw.exe_name, "winws2.exe");
            assert!(raw.args.starts_with("--wf-tcp-out="), "{name}");
            assert!(!raw.args.contains('^'));
            // Последний профиль (GameFilter UDP) идёт после множества пустых строк.
            assert!(raw.args.contains("%GameFilterUDP% --ipset="), "{name}");
            assert!(
                raw.args.contains("--lua-init=@\"%LUA%zapret-lib.lua\""),
                "{name}"
            );
            let new_count = raw.args.matches("--new").count();
            let file_new = text.matches("--new").count();
            assert_eq!(new_count, file_new, "{name}: потеряны профили");
        }
    }

    #[test]
    fn expands_and_tokenizes_v2() {
        let raw = extract_command(&fixture("2.0.0", "general.bat")).unwrap();
        let argv = tokenize(&expand_vars(&raw.args, &vars_v2()));
        assert!(argv
            .iter()
            .any(|a| a == r"--lua-init=@C:\z\lua\zapret-lib.lua"));
        assert!(argv
            .iter()
            .any(|a| a == r"--lua-init=@..\lua\wssize-retry.lua"));
        assert!(argv.iter().any(|a| a == "--name=GooglevideoWS"));
        assert!(argv.iter().any(|a| a == "--name=Domain Quic"));
        assert!(argv
            .iter()
            .any(|a| a == r"--hostlist=C:\z\lists\list-general-user.txt"));
        assert!(
            argv.iter().all(|a| !a.contains('%')),
            "остались %VAR%: {argv:?}"
        );
        assert!(argv.iter().all(|a| !a.is_empty()));
    }

    #[test]
    fn expand_semantics_match_cmd() {
        let mut v = HashMap::new();
        v.insert("A".into(), "x".into());
        assert_eq!(expand_vars("%a%-%B%-100%%-50%", &v), "x--100%-50%");
        assert_eq!(expand_vars("plain", &v), "plain");
        assert_eq!(
            expand_bat_params("%~dp0x %~n0", Path::new(r"C:\z"), "g"),
            r"C:\z\x g"
        );
    }

    #[test]
    fn tokenize_keeps_spaces_in_quotes() {
        assert_eq!(
            tokenize(r#"--name="IP TLS" --a=@"C:\p q\x.lua"  --b"#),
            vec!["--name=IP TLS", r"--a=@C:\p q\x.lua", "--b"]
        );
        assert_eq!(tokenize(r#"--x="""#), vec!["--x="]);
        assert_eq!(
            tokenize("--dpi-desync-fake-tls=^! --b"),
            vec!["--dpi-desync-fake-tls=!", "--b"]
        );
        assert_eq!(tokenize(r#"--a="x^y""#), vec!["--a=x^y"]);
    }

    #[test]
    fn no_start_line() {
        assert!(extract_command("@echo off\r\necho hi\r\n").is_none());
    }

    #[test]
    fn game_filter_v1() {
        assert_eq!(parse_game_filter(None, Generation::V1).mode, GameMode::Off);
        assert_eq!(
            parse_game_filter(Some("all\r\n"), Generation::V1).mode,
            GameMode::All
        );
        assert_eq!(
            parse_game_filter(Some("tcp"), Generation::V1).mode,
            GameMode::Tcp
        );
        assert_eq!(
            parse_game_filter(Some("udp"), Generation::V1).mode,
            GameMode::Udp
        );
    }

    #[test]
    fn game_filter_v2() {
        let gf = parse_game_filter(
            Some("mode=tcp\r\ntcp=1000-2000,3000\r\nudp=bogus\r\n"),
            Generation::V2,
        );
        assert_eq!(gf.mode, GameMode::Tcp);
        assert_eq!(gf.tcp_range, "1000-2000,3000");
        assert_eq!(gf.udp_range, GAME_RANGE_DEFAULT);
        assert_eq!(
            parse_game_filter(Some("mode=disabled"), Generation::V2).mode,
            GameMode::Off
        );
        // Старый формат читается и 2.x.
        assert_eq!(
            parse_game_filter(Some("all"), Generation::V2).mode,
            GameMode::All
        );
    }

    #[test]
    fn game_filter_roundtrip_v2() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        fs::create_dir_all(root.join("bin")).unwrap();
        fs::write(root.join("bin").join("winws2.exe"), b"").unwrap();
        fs::create_dir_all(root.join("utils")).unwrap();
        fs::write(
            game_flag_path(root),
            "mode=disabled\ntcp=5000\nudp=6000-7000\n",
        )
        .unwrap();
        write_game_filter(root, GameMode::All).unwrap();
        let gf = read_game_filter(root);
        assert_eq!(gf.mode, GameMode::All);
        assert_eq!(gf.tcp_range, "5000");
        assert_eq!(gf.udp_range, "6000-7000");
        write_game_filter(root, GameMode::Off).unwrap();
        assert_eq!(read_game_filter(root).mode, GameMode::Off);
    }

    #[test]
    fn game_filter_roundtrip_v1() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        write_game_filter(root, GameMode::Tcp).unwrap();
        assert_eq!(read_game_filter(root).mode, GameMode::Tcp);
        write_game_filter(root, GameMode::Off).unwrap();
        assert!(!game_flag_path(root).exists());
    }

    #[test]
    fn user_lists_filled_when_empty() {
        let dir = tempfile::tempdir().unwrap();
        let lists = dir.path().join("lists");
        fs::create_dir_all(&lists).unwrap();
        fs::write(lists.join("list-general-user.txt"), "").unwrap();
        fs::write(lists.join("list-exclude-user.txt"), "my.site\n").unwrap();
        ensure_user_lists(dir.path());
        assert!(fs::read_to_string(lists.join("list-general-user.txt"))
            .unwrap()
            .contains("domain.example.abc"));
        assert_eq!(
            fs::read_to_string(lists.join("list-exclude-user.txt")).unwrap(),
            "my.site\n"
        );
        assert!(lists.join("ipset-exclude-user.txt").exists());
    }

    #[test]
    fn service_command_detection() {
        let v1 = r#"if "%~1"=="load_game_filter" ("#;
        assert!(service_supports(v1, "load_game_filter"));
        assert!(!service_supports(v1, "load_youtube_ws"));
    }

    /// Ручная проверка на реальных сборках:
    /// `ZP_FLOWSEAL_DIRS="C:;C:" cargo test real_builds -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn real_builds() {
        let dirs = std::env::var("ZP_FLOWSEAL_DIRS").expect("ZP_FLOWSEAL_DIRS");
        for dir in dirs.split(';').filter(|d| !d.is_empty()) {
            let root = Path::new(dir);
            let env = evaluate_with_service(root).expect("service.bat");
            println!("== {dir} ({:?})", generation(root));
            for k in [
                "GAMEFILTERTCP",
                "GAMEFILTERUDP",
                "YOUTUBEWSOPTIONS",
                "YOUTUBEWSPROFILE",
            ] {
                println!("   {k} = {:?}", env.get(k));
            }
            let strategies = list_strategies(root).unwrap();
            assert!(!strategies.is_empty());
            for s in &strategies {
                let spec =
                    build_launch(root, s, &env).unwrap_or_else(|e| panic!("{}: {e}", s.name));
                assert!(
                    spec.args
                        .iter()
                        .all(|a| !a.contains('%') && !a.contains('^')),
                    "{}: {:?}",
                    s.name,
                    spec.args
                );
                for a in &spec.args {
                    for prefix in [
                        "--hostlist=",
                        "--ipset=",
                        "--hostlist-exclude=",
                        "--ipset-exclude=",
                        "--lua-init=@",
                    ] {
                        if let Some(p) = a.strip_prefix(prefix) {
                            let path = spec.cwd.join(p);
                            assert!(path.exists(), "{}: нет файла {}", s.name, path.display());
                        }
                    }
                }
                println!("   ok {:<36} {} args", s.name, spec.args.len());
            }
        }
    }
}

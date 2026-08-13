use crate::state::zapret_dir;
use std::fs;
use std::io::Read;
use std::path::PathBuf;
use std::time::Duration;

const IPSET_URL: &str =
    "https://raw.githubusercontent.com/Flowseal/zapret-discord-youtube/refs/heads/main/.service/ipset-service.txt";
const NONE_MARKER: &str = "203.0.113.113/32";

fn game_flag_path() -> PathBuf {
    zapret_dir().join("utils").join("game_filter.enabled")
}

fn ipset_path() -> PathBuf {
    zapret_dir().join("lists").join("ipset-all.txt")
}

fn ipset_backup_path() -> PathBuf {
    zapret_dir().join("lists").join("ipset-all.txt.backup")
}

pub fn get_game_filter() -> String {
    let flag = game_flag_path();
    if !flag.exists() {
        return "off".into();
    }
    let mode = fs::read_to_string(&flag)
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase();
    match mode.as_str() {
        "all" | "tcp" | "udp" => mode,
        _ => "off".into(),
    }
}

pub fn set_game_filter(mode: &str) -> Result<String, String> {
    let mode = mode.trim().to_ascii_lowercase();
    let flag = game_flag_path();
    if let Some(parent) = flag.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }

    match mode.as_str() {
        "off" => {
            if flag.exists() {
                fs::remove_file(&flag).map_err(|e| e.to_string())?;
            }
            Ok("off".into())
        }
        "all" | "tcp" | "udp" => {
            fs::write(&flag, format!("{mode}\n")).map_err(|e| e.to_string())?;
            Ok(mode)
        }
        _ => Err("Режим Game Filter: off | all | tcp | udp".into()),
    }
}

pub fn get_ipset_filter() -> String {
    let path = ipset_path();
    let raw = fs::read_to_string(&path).unwrap_or_default();
    let lines: Vec<&str> = raw
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with("rem "))
        .collect();

    if lines.is_empty() {
        return "any".into();
    }
    if lines.len() == 1 && lines[0] == NONE_MARKER {
        return "none".into();
    }
    "loaded".into()
}

pub fn set_ipset_filter(mode: &str) -> Result<String, String> {
    let mode = mode.trim().to_ascii_lowercase();
    let path = ipset_path();
    let backup = ipset_backup_path();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }

    let current = get_ipset_filter();
    match mode.as_str() {
        "none" => {
            if current == "loaded" && path.exists() {
                if backup.exists() {
                    let _ = fs::remove_file(&backup);
                }
                fs::rename(&path, &backup).map_err(|e| e.to_string())?;
            }
            fs::write(&path, format!("{NONE_MARKER}\n")).map_err(|e| e.to_string())?;
            Ok("none".into())
        }
        "any" => {
            if current == "loaded" && path.exists() && !backup.exists() {
                fs::copy(&path, &backup).map_err(|e| e.to_string())?;
            }
            fs::write(&path, "").map_err(|e| e.to_string())?;
            Ok("any".into())
        }
        "loaded" => {
            if backup.exists() {
                let _ = fs::remove_file(&path);
                fs::rename(&backup, &path).map_err(|e| e.to_string())?;
                Ok("loaded".into())
            } else if current == "loaded" {
                Ok("loaded".into())
            } else {
                Err(
                    "Нет backup ipset-all.txt. Сначала нажми «Обновить IPSet»."
                        .into(),
                )
            }
        }
        _ => Err("Режим IPSet: none | loaded | any".into()),
    }
}

pub fn update_ipset_list() -> Result<String, String> {
    let path = ipset_path();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }

    let client = reqwest::blocking::Client::builder()
        .user_agent("zapret-panel/0.1 (personal)")
        .timeout(Duration::from_secs(120))
        .build()
        .map_err(|e| e.to_string())?;

    let mut resp = client
        .get(IPSET_URL)
        .send()
        .map_err(|e| format!("Скачивание IPSet: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("IPSet download status {}", resp.status()));
    }
    let mut buf = String::new();
    resp.read_to_string(&mut buf)
        .map_err(|e| format!("Чтение IPSet: {e}"))?;
    if buf.trim().is_empty() {
        return Err("Пустой IPSet с GitHub".into());
    }

    // Keep previous loaded list as backup when replacing.
    if path.exists() && get_ipset_filter() == "loaded" {
        let backup = ipset_backup_path();
        let _ = fs::copy(&path, &backup);
    }

    fs::write(&path, buf).map_err(|e| e.to_string())?;
    Ok("IPSet обновлён (loaded)".into())
}

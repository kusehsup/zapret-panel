use crate::config::write_atomic;
use crate::flowseal::{self, GameMode};
use crate::net::download_bytes;
use crate::paths::zapret_dir;
use std::fs;
use std::path::PathBuf;
use std::time::Duration;

const IPSET_URL: &str =
    "https://raw.githubusercontent.com/Flowseal/zapret-discord-youtube/refs/heads/main/.service/ipset-service.txt";
const NONE_MARKER: &str = "203.0.113.113/32";

fn ipset_path() -> PathBuf {
    zapret_dir().join("lists").join("ipset-all.txt")
}

fn ipset_backup_path() -> PathBuf {
    zapret_dir().join("lists").join("ipset-all.txt.backup")
}

pub fn get_game_filter() -> String {
    flowseal::read_game_filter(&zapret_dir()).mode.as_str().into()
}

pub fn set_game_filter(mode: &str) -> Result<String, String> {
    let mode = GameMode::parse(mode).ok_or("Режим Game Filter: off | all | tcp | udp")?;
    flowseal::write_game_filter(&zapret_dir(), mode)?;
    Ok(mode.as_str().into())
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
    if lines.contains(&NONE_MARKER) {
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

    let bytes = download_bytes(IPSET_URL, Duration::from_secs(120))
        .map_err(|e| format!("IPSet: {e}"))?;
    let buf = String::from_utf8_lossy(&bytes).to_string();
    if buf.trim().is_empty() {
        return Err("Пустой IPSet с GitHub".into());
    }

    // Keep previous loaded list as backup when replacing.
    if path.exists() && get_ipset_filter() == "loaded" {
        let backup = ipset_backup_path();
        let _ = fs::copy(&path, &backup);
    }

    write_atomic(&path, buf.as_bytes())?;
    Ok("IPSet обновлён (loaded)".into())
}

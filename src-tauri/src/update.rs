//! Обновление сборки Flowseal (zapret-discord-youtube).
//!
//! Раньше папка сначала очищалась, а потом распаковывался архив: любой сбой
//! посередине (сеть, занятый WinDivert64.sys) оставлял панель без zapret.
//! Теперь: распаковка в `zapret.new` → перенос пользовательских файлов →
//! подмена папки переименованием, с откатом при ошибке.

use crate::config::update_config;
use crate::flowseal::{self, Generation};
use crate::net::{download_bytes, fetch_latest_release, truncate_chars};
use crate::paths::{data_root, zapret_dir};
use crate::state::{read_local_version, UpdateInfo};
use crate::winproc::hidden_command;
use std::fs;
use std::io::copy;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;
use walkdir::WalkDir;
use zip::ZipArchive;

const REPO: &str = "Flowseal/zapret-discord-youtube";

fn normalize_tag(t: &str) -> &str {
    t.trim().trim_start_matches(['v', 'V'])
}

pub fn check_flowseal_update() -> Result<UpdateInfo, String> {
    let current = read_local_version();
    let release = fetch_latest_release(REPO)?;
    let latest = release.tag_name.clone();
    let available = current == "none" || normalize_tag(&current) != normalize_tag(&latest);
    let notes = release
        .body
        .as_deref()
        .map(|b| truncate_chars(&b.lines().take(4).collect::<Vec<_>>().join(" "), 220))
        .filter(|s| !s.trim().is_empty());
    Ok(UpdateInfo {
        current,
        latest: Some(latest),
        available,
        notes,
    })
}

/// Пользовательские файлы, которые переживают обновление.
fn should_preserve(rel: &Path) -> bool {
    let name = rel
        .file_name()
        .map(|n| n.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    let in_utils = rel
        .parent()
        .and_then(|p| p.file_name())
        .is_some_and(|p| p.eq_ignore_ascii_case("utils"));
    name.ends_with("-user.txt") || (in_utils && name.ends_with(".enabled"))
}

fn extract_zip(bytes: &[u8], dest: &Path) -> Result<(), String> {
    let mut archive =
        ZipArchive::new(std::io::Cursor::new(bytes)).map_err(|e| format!("ZIP: {e}"))?;
    let tmp = tempfile::tempdir_in(data_root()).map_err(|e| e.to_string())?;
    for i in 0..archive.len() {
        let mut file = archive.by_index(i).map_err(|e| format!("ZIP: {e}"))?;
        let Some(rel) = file.enclosed_name() else {
            continue;
        };
        let out = tmp.path().join(rel);
        if file.is_dir() {
            fs::create_dir_all(&out).map_err(|e| e.to_string())?;
            continue;
        }
        if let Some(parent) = out.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let mut f = fs::File::create(&out).map_err(|e| format!("{}: {e}", out.display()))?;
        copy(&mut file, &mut f).map_err(|e| e.to_string())?;
    }

    // Архив с одной папкой верхнего уровня — берём её содержимое.
    let entries: Vec<_> = fs::read_dir(tmp.path())
        .map_err(|e| e.to_string())?
        .flatten()
        .collect();
    let source = match entries.as_slice() {
        [only] if only.path().is_dir() => only.path(),
        _ => tmp.path().to_path_buf(),
    };
    copy_dir(&source, dest)
}

fn copy_dir(src: &Path, dest: &Path) -> Result<(), String> {
    fs::create_dir_all(dest).map_err(|e| e.to_string())?;
    for entry in WalkDir::new(src).into_iter().filter_map(Result::ok) {
        let rel = entry.path().strip_prefix(src).map_err(|e| e.to_string())?;
        if rel.as_os_str().is_empty() {
            continue;
        }
        let target = dest.join(rel);
        if entry.file_type().is_dir() {
            fs::create_dir_all(&target).map_err(|e| e.to_string())?;
        } else {
            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            fs::copy(entry.path(), &target).map_err(|e| format!("{}: {e}", target.display()))?;
        }
    }
    Ok(())
}

fn copy_preserved(from: &Path, to: &Path) -> Result<usize, String> {
    if !from.exists() {
        return Ok(0);
    }
    let mut n = 0;
    for entry in WalkDir::new(from).into_iter().filter_map(Result::ok) {
        if !entry.file_type().is_file() {
            continue;
        }
        let rel = entry.path().strip_prefix(from).map_err(|e| e.to_string())?;
        if !should_preserve(rel) {
            continue;
        }
        let target = to.join(rel);
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        fs::copy(entry.path(), &target).map_err(|e| e.to_string())?;
        n += 1;
    }
    Ok(n)
}

fn sibling(suffix: &str) -> PathBuf {
    data_root().join(format!("zapret.{suffix}"))
}

/// Удалить остатки прошлых обновлений (best-effort, в т.ч. при старте).
pub fn cleanup_leftovers() {
    for suffix in ["new", "old"] {
        let p = sibling(suffix);
        if p.exists() {
            let _ = fs::remove_dir_all(&p);
        }
    }
}

/// WinDivert держит драйвер загруженным после выхода winws — останавливаем,
/// чтобы старую папку можно было убрать.
fn stop_windivert() {
    for svc in ["WinDivert", "WinDivert14"] {
        let _ = hidden_command("sc")
            .args(["stop", svc])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
}

fn swap_in(staging: &Path, dest: &Path) -> Result<(), String> {
    let old = sibling("old");
    if old.exists() {
        fs::remove_dir_all(&old).map_err(|e| format!("{}: {e}", old.display()))?;
    }
    if dest.exists() {
        if let Err(e) = fs::rename(dest, &old) {
            // Папка занята (открыт файл) — копируем поверх как раньше.
            log::warn!("update: rename не удался ({e}), копирую поверх");
            copy_dir(staging, dest)?;
            let _ = fs::remove_dir_all(staging);
            return Ok(());
        }
    }
    if let Err(e) = fs::rename(staging, dest) {
        // Откат.
        if old.exists() {
            let _ = fs::rename(&old, dest);
        }
        return Err(format!("Не удалось установить новую версию: {e}"));
    }
    let _ = fs::remove_dir_all(&old);
    Ok(())
}

/// Скачать и установить последний релиз. Перед вызовом winws должен быть
/// остановлен.
pub fn apply_flowseal_update() -> Result<UpdateInfo, String> {
    let release = fetch_latest_release(REPO)?;
    let asset = release
        .assets
        .iter()
        .find(|a| a.name.to_ascii_lowercase().ends_with(".zip"))
        .ok_or("В релизе Flowseal нет .zip")?;

    let bytes = download_bytes(&asset.browser_download_url, Duration::from_secs(180))?;
    if asset.size > 0 && bytes.len() as u64 != asset.size {
        return Err(format!(
            "Архив скачан не полностью ({} из {} байт)",
            bytes.len(),
            asset.size
        ));
    }

    fs::create_dir_all(data_root()).map_err(|e| e.to_string())?;
    let dest = zapret_dir();
    let staging = sibling("new");
    if staging.exists() {
        fs::remove_dir_all(&staging).map_err(|e| e.to_string())?;
    }

    let result = (|| {
        extract_zip(&bytes, &staging)?;
        if flowseal::list_strategies(&staging)?.is_empty() {
            return Err("В архиве нет стратегий general*.bat — формат сборки изменился?".into());
        }
        let kept = copy_preserved(&dest, &staging)?;
        log::info!("update: перенесено пользовательских файлов: {kept}");
        let tag = serde_json::json!({ "tag": release.tag_name }).to_string();
        fs::write(staging.join("version.json"), tag).map_err(|e| e.to_string())?;
        Ok::<(), String>(())
    })();
    if let Err(e) = result {
        let _ = fs::remove_dir_all(&staging);
        return Err(e);
    }

    let gen_before = dest.exists().then(|| flowseal::generation(&dest));
    stop_windivert();
    swap_in(&staging, &dest)?;
    flowseal::ensure_user_lists(&dest);

    // Смена поколения (1.x → 2.x): старая «лучшая стратегия» больше ничего
    // не значит — пусть автотест подберёт заново.
    let gen_after = flowseal::generation(&dest);
    if gen_before.is_some_and(|g| g != gen_after) {
        let _ = update_config(|c| {
            c.last_good_strategy = None;
            c.last_probe = None;
        });
    }

    let mut notes = format!("Установлено {}", release.tag_name);
    if gen_before == Some(Generation::V1) && gen_after == Generation::V2 {
        notes.push_str(" (zapret2) — нужен новый автотест");
    }
    Ok(UpdateInfo {
        current: release.tag_name.clone(),
        latest: Some(release.tag_name),
        available: false,
        notes: Some(notes),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preserve_rules() {
        assert!(should_preserve(Path::new("lists/list-general-user.txt")));
        assert!(should_preserve(Path::new("utils/game_filter.enabled")));
        assert!(should_preserve(Path::new("utils/youtube_ws.enabled")));
        assert!(!should_preserve(Path::new("lists/list-general.txt")));
        assert!(!should_preserve(Path::new("bin/winws.exe")));
        assert!(!should_preserve(Path::new("version.json")));
    }

    #[test]
    fn tag_compare() {
        assert_eq!(normalize_tag("v1.10.1"), normalize_tag("1.10.1"));
    }
}

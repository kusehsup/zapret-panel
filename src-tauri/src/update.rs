use crate::state::{read_local_version, zapret_dir, UpdateInfo};
use serde::Deserialize;
use std::fs;
use std::io::{copy, Read};
use std::path::{Path, PathBuf};
use walkdir::WalkDir;
use zip::ZipArchive;

const RELEASES_URL: &str =
    "https://api.github.com/repos/Flowseal/zapret-discord-youtube/releases/latest";
const USER_AGENT: &str = "zapret-panel/0.1 (personal)";

#[derive(Debug, Deserialize)]
struct GhRelease {
    tag_name: String,
    body: Option<String>,
    assets: Vec<GhAsset>,
}

#[derive(Debug, Deserialize)]
struct GhAsset {
    name: String,
    browser_download_url: String,
    size: u64,
}

fn http_client() -> Result<reqwest::blocking::Client, String> {
    reqwest::blocking::Client::builder()
        .user_agent(USER_AGENT)
        .timeout(std::time::Duration::from_secs(120))
        .build()
        .map_err(|e| e.to_string())
}

fn fetch_latest() -> Result<GhRelease, String> {
    let client = http_client()?;
    let resp = client
        .get(RELEASES_URL)
        .header("Accept", "application/vnd.github+json")
        .send()
        .map_err(|e| format!("GitHub API: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("GitHub API status {}", resp.status()));
    }
    resp.json::<GhRelease>()
        .map_err(|e| format!("Не разобрать ответ GitHub: {e}"))
}

fn pick_zip_asset(release: &GhRelease) -> Result<&GhAsset, String> {
    release
        .assets
        .iter()
        .find(|a| a.name.to_ascii_lowercase().ends_with(".zip"))
        .ok_or_else(|| "В релизе нет .zip ассета".to_string())
}

pub fn check_flowseal_update() -> Result<UpdateInfo, String> {
    let current = read_local_version();
    let release = fetch_latest()?;
    let latest = release.tag_name.clone();
    let available = current == "none" || current.trim_start_matches('v') != latest.trim_start_matches('v');
    let notes = release
        .body
        .as_deref()
        .map(|b| {
            let one_line = b.lines().take(4).collect::<Vec<_>>().join(" ");
            if one_line.len() > 220 {
                format!("{}…", &one_line[..220])
            } else {
                one_line
            }
        })
        .filter(|s| !s.trim().is_empty());

    Ok(UpdateInfo {
        current,
        latest: Some(latest),
        available,
        notes,
    })
}

fn should_preserve(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.ends_with("-user.txt")
        || lower == "panel-config.json"
        || lower == "version.json"
}

fn backup_user_files(dir: &Path) -> Result<Vec<(PathBuf, Vec<u8>)>, String> {
    let mut saved = Vec::new();
    if !dir.exists() {
        return Ok(saved);
    }
    for entry in WalkDir::new(dir).into_iter().filter_map(|e| e.ok()) {
        if !entry.file_type().is_file() {
            continue;
        }
        let Some(name) = entry.file_name().to_str() else {
            continue;
        };
        if !should_preserve(name) {
            continue;
        }
        let rel = entry
            .path()
            .strip_prefix(dir)
            .map_err(|e| e.to_string())?
            .to_path_buf();
        let bytes = fs::read(entry.path()).map_err(|e| e.to_string())?;
        saved.push((rel, bytes));
    }
    Ok(saved)
}

fn restore_user_files(dir: &Path, saved: Vec<(PathBuf, Vec<u8>)>) -> Result<(), String> {
    for (rel, bytes) in saved {
        let target = dir.join(&rel);
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        // Don't overwrite if updater already shipped a newer user template? Prefer keep user.
        fs::write(target, bytes).map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn clear_dir_keep_none(dir: &Path) -> Result<(), String> {
    if !dir.exists() {
        fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        return Ok(());
    }
    for entry in fs::read_dir(dir).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let path = entry.path();
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if should_preserve(&name) {
            continue;
        }
        if path.is_dir() {
            fs::remove_dir_all(&path).map_err(|e| e.to_string())?;
        } else {
            fs::remove_file(&path).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

fn extract_zip(zip_path: &Path, dest: &Path) -> Result<(), String> {
    let file = fs::File::open(zip_path).map_err(|e| e.to_string())?;
    let mut archive = ZipArchive::new(file).map_err(|e| format!("ZIP: {e}"))?;

    let tmp = tempfile::tempdir().map_err(|e| e.to_string())?;
    for i in 0..archive.len() {
        let mut file = archive.by_index(i).map_err(|e| e.to_string())?;
        let outpath = match file.enclosed_name() {
            Some(p) => tmp.path().join(p),
            None => continue,
        };
        if file.name().ends_with('/') {
            fs::create_dir_all(&outpath).map_err(|e| e.to_string())?;
            continue;
        }
        if let Some(parent) = outpath.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let mut outfile = fs::File::create(&outpath).map_err(|e| e.to_string())?;
        copy(&mut file, &mut outfile).map_err(|e| e.to_string())?;
    }

    // If archive has a single top-level folder, use its contents.
    let mut top_dirs = Vec::new();
    let mut top_files = 0usize;
    for entry in fs::read_dir(tmp.path()).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        if entry.file_type().map_err(|e| e.to_string())?.is_dir() {
            top_dirs.push(entry.path());
        } else {
            top_files += 1;
        }
    }

    let source = if top_files == 0 && top_dirs.len() == 1 {
        top_dirs.remove(0)
    } else {
        tmp.path().to_path_buf()
    };

    copy_dir_recursive(&source, dest)?;
    Ok(())
}

fn copy_dir_recursive(src: &Path, dest: &Path) -> Result<(), String> {
    fs::create_dir_all(dest).map_err(|e| e.to_string())?;
    for entry in WalkDir::new(src).into_iter().filter_map(|e| e.ok()) {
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
            fs::copy(entry.path(), &target).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

fn write_version_tag(tag: &str) -> Result<(), String> {
    let path = zapret_dir().join("version.json");
    let raw = serde_json::json!({ "tag": tag }).to_string();
    fs::write(path, raw).map_err(|e| e.to_string())
}

pub fn apply_flowseal_update() -> Result<UpdateInfo, String> {
    let release = fetch_latest()?;
    let asset = pick_zip_asset(&release)?;
    let client = http_client()?;

    let dest = zapret_dir();
    fs::create_dir_all(&dest).map_err(|e| e.to_string())?;
    let preserved = backup_user_files(&dest)?;

    let tmp_zip = tempfile::NamedTempFile::new().map_err(|e| e.to_string())?;
    let mut resp = client
        .get(&asset.browser_download_url)
        .send()
        .map_err(|e| format!("Скачивание: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("Скачивание status {}", resp.status()));
    }

    let mut file = fs::File::create(tmp_zip.path()).map_err(|e| e.to_string())?;
    let mut buf = Vec::with_capacity(asset.size as usize);
    resp.read_to_end(&mut buf)
        .map_err(|e| format!("Чтение архива: {e}"))?;
    std::io::Write::write_all(&mut file, &buf).map_err(|e| e.to_string())?;

    clear_dir_keep_none(&dest)?;
    extract_zip(tmp_zip.path(), &dest)?;
    restore_user_files(&dest, preserved)?;
    write_version_tag(&release.tag_name)?;

    Ok(UpdateInfo {
        current: release.tag_name.clone(),
        latest: Some(release.tag_name.clone()),
        available: false,
        notes: Some(format!("Установлено {} ({})", release.tag_name, asset.name)),
    })
}

use crate::state::{ensure_tg_secret, load_config, tg_dir, update_config, SharedState, TgStatus};
use serde::Deserialize;
use std::fs;
use std::io::Read;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

const RELEASES_URL: &str = "https://api.github.com/repos/Flowseal/tg-ws-proxy/releases/latest";
const USER_AGENT: &str = "zapret-panel/0.1 (personal)";
const EXE_NAME: &str = "TgWsProxy_windows.exe";

static TG_RUNNING_CACHE: AtomicBool = AtomicBool::new(false);

pub fn mark_tg_running(running: bool) {
    TG_RUNNING_CACHE.store(running, Ordering::SeqCst);
}

pub fn tg_running_cached() -> bool {
    TG_RUNNING_CACHE.load(Ordering::SeqCst)
}

#[derive(Debug, Deserialize)]
struct GhRelease {
    tag_name: String,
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
        .timeout(Duration::from_secs(180))
        .build()
        .map_err(|e| e.to_string())
}

fn exe_path() -> std::path::PathBuf {
    tg_dir().join(EXE_NAME)
}

fn version_path() -> std::path::PathBuf {
    tg_dir().join("version.json")
}

pub fn local_version() -> String {
    fs::read_to_string(version_path())
        .ok()
        .and_then(|raw| serde_json::from_str::<serde_json::Value>(&raw).ok())
        .and_then(|v| v.get("tag").and_then(|t| t.as_str()).map(|s| s.to_string()))
        .unwrap_or_else(|| "none".into())
}

pub fn is_installed() -> bool {
    exe_path().exists()
}

pub fn tg_process_running() -> bool {
    let mut cmd = Command::new("tasklist");
    cmd.args(["/FI", &format!("IMAGENAME eq {EXE_NAME}"), "/NH"]);
    #[cfg(windows)]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let running = match cmd.output() {
        Ok(out) => {
            let text = String::from_utf8_lossy(&out.stdout).to_ascii_lowercase();
            text.contains(&EXE_NAME.to_ascii_lowercase())
        }
        Err(_) => false,
    };
    mark_tg_running(running);
    running
}

pub fn kill_tg() {
    let mut cmd = Command::new("taskkill");
    cmd.args(["/IM", EXE_NAME, "/F"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let _ = cmd.status();
    mark_tg_running(false);
    thread::sleep(Duration::from_millis(150));
}

pub fn stop_tg_child(child: &mut Option<Child>) {
    if let Some(mut c) = child.take() {
        let _ = c.kill();
        let _ = c.wait();
    }
    kill_tg();
}

pub fn ensure_installed() -> Result<String, String> {
    if is_installed() && local_version() != "none" {
        return Ok(local_version());
    }
    apply_update()
}

fn fetch_latest() -> Result<GhRelease, String> {
    let client = http_client()?;
    let resp = client
        .get(RELEASES_URL)
        .header("Accept", "application/vnd.github+json")
        .send()
        .map_err(|e| format!("GitHub tg-ws-proxy: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("GitHub tg-ws-proxy status {}", resp.status()));
    }
    resp.json::<GhRelease>()
        .map_err(|e| format!("Не разобрать ответ tg-ws-proxy: {e}"))
}

pub fn apply_update() -> Result<String, String> {
    let release = fetch_latest()?;
    let asset = release
        .assets
        .iter()
        .find(|a| a.name.eq_ignore_ascii_case(EXE_NAME))
        .ok_or_else(|| format!("В релизе нет {EXE_NAME}"))?;

    let dir = tg_dir();
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    kill_tg();

    let client = http_client()?;
    let mut resp = client
        .get(&asset.browser_download_url)
        .send()
        .map_err(|e| format!("Скачивание tg-ws-proxy: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("Скачивание tg-ws-proxy status {}", resp.status()));
    }
    let mut buf = Vec::with_capacity(asset.size as usize);
    resp.read_to_end(&mut buf)
        .map_err(|e| format!("Чтение tg-ws-proxy: {e}"))?;
    let target = exe_path();
    fs::write(&target, &buf).map_err(|e| e.to_string())?;
    fs::write(
        version_path(),
        serde_json::json!({ "tag": release.tag_name }).to_string(),
    )
    .map_err(|e| e.to_string())?;
    Ok(release.tag_name)
}

pub fn start_tg(child_slot: &mut Option<Child>) -> Result<TgStatus, String> {
    ensure_installed()?;
    stop_tg_child(child_slot);
    let cfg = load_config();
    let secret = ensure_tg_secret()?;
    let host = if cfg.tg_host.trim().is_empty() {
        "127.0.0.1".into()
    } else {
        cfg.tg_host.trim().to_string()
    };
    let port = if cfg.tg_port == 0 { 1443 } else { cfg.tg_port };
    let port_s = port.to_string();
    let buf_kb = cfg.tg_buf_kb.max(4).to_string();
    let pool_size = cfg.tg_pool_size.to_string();
    let exe = exe_path();

    let mut args: Vec<String> = vec![
        "--host".into(),
        host,
        "--port".into(),
        port_s,
        "--secret".into(),
        secret,
        "--buf-kb".into(),
        buf_kb,
        "--pool-size".into(),
        pool_size,
    ];

    if cfg.tg_no_cfproxy {
        args.push("--no-cfproxy".into());
    }
    if let Some(domain) = cfg
        .tg_fake_tls_domain
        .as_ref()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
    {
        args.push("--fake-tls-domain".into());
        args.push(domain);
    }

    let mut cmd = Command::new(&exe);
    cmd.args(&args)
        .current_dir(tg_dir())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    let child = cmd
        .spawn()
        .map_err(|e| format!("Не удалось запустить tg-ws-proxy: {e}"))?;
    *child_slot = Some(child);
    mark_tg_running(true);
    let _ = update_config(|c| c.tg_auto_start = true);

    Ok(status_now(Some("TG WS Proxy запущен")))
}

pub fn status_now(message: Option<&str>) -> TgStatus {
    let cfg = load_config();
    let secret = ensure_tg_secret().unwrap_or_default();
    let host = if cfg.tg_host.trim().is_empty() {
        "127.0.0.1".into()
    } else {
        cfg.tg_host.clone()
    };
    let port = if cfg.tg_port == 0 { 1443 } else { cfg.tg_port };
    let running = tg_running_cached();
    TgStatus {
        installed: is_installed(),
        running,
        host,
        port,
        secret,
        version: local_version(),
        message: message
            .unwrap_or(if running {
                "TG WS Proxy активен"
            } else if is_installed() {
                "TG WS Proxy установлен, не запущен"
            } else {
                "TG WS Proxy не установлен"
            })
            .into(),
    }
}

pub fn sync_tg_child(state: &SharedState) {
    if let Ok(mut guard) = state.lock() {
        if let Some(child) = guard.tg_child.as_mut() {
            match child.try_wait() {
                Ok(Some(_)) => {
                    guard.tg_child = None;
                    mark_tg_running(false);
                }
                Ok(None) => mark_tg_running(true),
                Err(_) => {
                    guard.tg_child = None;
                    mark_tg_running(false);
                }
            }
        }
    }
}

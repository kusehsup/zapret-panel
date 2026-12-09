//! tg-ws-proxy (Flowseal): установка, запуск, статус.

use crate::config::{ensure_tg_secret, load_config, write_atomic};
use crate::net::{download_bytes, fetch_latest_release};
use crate::paths::tg_dir;
use crate::state::{read_version_tag, SharedState, TgStatus};
use crate::sync::lock;
use crate::winproc;
use std::path::PathBuf;
use std::process::{Child, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::Duration;

const REPO: &str = "Flowseal/tg-ws-proxy";
const EXE_NAME: &str = "TgWsProxy_windows.exe";

static TG_RUNNING_CACHE: AtomicBool = AtomicBool::new(false);
/// Не даём двум потокам одновременно качать/перезапускать прокси.
static TG_OP: Mutex<()> = Mutex::new(());

pub fn mark_tg_running(running: bool) {
    TG_RUNNING_CACHE.store(running, Ordering::SeqCst);
}

pub fn tg_running_cached() -> bool {
    TG_RUNNING_CACHE.load(Ordering::SeqCst)
}

fn exe_path() -> PathBuf {
    tg_dir().join(EXE_NAME)
}

fn version_path() -> PathBuf {
    tg_dir().join("version.json")
}

pub fn local_version() -> String {
    read_version_tag(&version_path())
}

pub fn is_installed() -> bool {
    exe_path().exists()
}

/// Есть ли процесс прокси (в т.ч. запущенный предыдущим экземпляром панели).
pub fn tg_process_running() -> bool {
    let running = winproc::any_running(&[EXE_NAME]);
    mark_tg_running(running);
    running
}

pub fn kill_tg() {
    let failed = winproc::kill_by_name(&[EXE_NAME], Duration::from_millis(1500));
    if failed > 0 {
        log::warn!("tg: не удалось завершить {failed} процесс(ов) — запущен с другими правами?");
    }
    tg_process_running();
}

fn stop_child(child: Option<Child>) {
    if let Some(mut c) = child {
        let _ = c.kill();
        let _ = c.wait();
    }
    kill_tg();
}

/// Остановить прокси: lock на state — только чтобы забрать `Child`.
pub fn stop(state: &SharedState) {
    let child = lock(state).tg_child.take();
    stop_child(child);
}

pub fn ensure_installed() -> Result<String, String> {
    let _op = lock(&TG_OP);
    if is_installed() && local_version() != "none" {
        return Ok(local_version());
    }
    install_latest()
}

fn install_latest() -> Result<String, String> {
    let release = fetch_latest_release(REPO)?;
    let asset = release
        .assets
        .iter()
        .find(|a| a.name.eq_ignore_ascii_case(EXE_NAME))
        .ok_or_else(|| format!("В релизе tg-ws-proxy нет {EXE_NAME}"))?;

    let bytes = download_bytes(&asset.browser_download_url, Duration::from_secs(180))?;
    if bytes.len() < 1024 || !bytes.starts_with(b"MZ") {
        return Err("Скачанный tg-ws-proxy повреждён".into());
    }

    std::fs::create_dir_all(tg_dir()).map_err(|e| e.to_string())?;
    kill_tg();
    write_atomic(&exe_path(), &bytes)?;
    write_atomic(
        &version_path(),
        serde_json::json!({ "tag": release.tag_name })
            .to_string()
            .as_bytes(),
    )?;
    Ok(release.tag_name)
}

fn build_args() -> Result<Vec<String>, String> {
    let cfg = load_config();
    let secret = ensure_tg_secret()?;
    let mut args: Vec<String> = vec![
        "--host".into(),
        cfg.tg_host_or_default(),
        "--port".into(),
        cfg.tg_port_or_default().to_string(),
        "--secret".into(),
        secret,
        "--buf-kb".into(),
        cfg.tg_buf_kb.max(4).to_string(),
        "--pool-size".into(),
        cfg.tg_pool_size.max(1).to_string(),
    ];
    if cfg.tg_no_cfproxy {
        args.push("--no-cfproxy".into());
    }
    if let Some(domain) = cfg
        .tg_fake_tls_domain
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        args.push("--fake-tls-domain".into());
        args.push(domain.to_string());
    }
    Ok(args)
}

/// (Пере)запустить прокси. Может скачать его — вызывать только из фонового
/// потока. Lock на state берётся лишь на короткие операции с полями.
pub fn start(state: &SharedState) -> Result<TgStatus, String> {
    ensure_installed()?;
    let _op = lock(&TG_OP);

    let old = lock(state).tg_child.take();
    stop_child(old);

    let args = build_args()?;
    let child = winproc::hidden_command(exe_path())
        .args(&args)
        .current_dir(tg_dir())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("Не удалось запустить tg-ws-proxy: {e}"))?;

    {
        let mut guard = lock(state);
        guard.tg_child = Some(child);
        guard.want_tg = true;
    }
    mark_tg_running(true);
    Ok(status_now(Some("TG WS Proxy запущен")))
}

/// Ссылка для Telegram в том же формате, что печатает сам tg-ws-proxy.
pub fn proxy_link(host: &str, port: u16, secret: &str, fake_tls_domain: Option<&str>) -> String {
    let host = if host == "0.0.0.0" { "127.0.0.1" } else { host };
    match fake_tls_domain
        .map(str::trim)
        .filter(|d| !d.is_empty() && d.is_ascii())
    {
        Some(domain) => {
            let hex: String = domain.bytes().map(|b| format!("{b:02x}")).collect();
            format!("tg://proxy?server={host}&port={port}&secret=ee{secret}{hex}")
        }
        None => format!("tg://proxy?server={host}&port={port}&secret=dd{secret}"),
    }
}

pub fn status_now(message: Option<&str>) -> TgStatus {
    let cfg = load_config();
    let running = tg_running_cached();
    let installed = is_installed();
    let default_msg = if running {
        "TG WS Proxy активен"
    } else if installed {
        "TG WS Proxy установлен, не запущен"
    } else {
        "TG WS Proxy не установлен"
    };
    let host = cfg.tg_host_or_default();
    let port = cfg.tg_port_or_default();
    let secret = ensure_tg_secret().unwrap_or_default();
    let link = proxy_link(&host, port, &secret, cfg.tg_fake_tls_domain.as_deref());
    TgStatus {
        installed,
        running,
        host,
        port,
        secret,
        version: local_version(),
        message: message.unwrap_or(default_msg).into(),
        link,
    }
}

/// Обновить кэш «запущен ли прокси». Учитывает и процесс, оставшийся от
/// прошлого запуска панели (по умолчанию прокси при выходе не гасится).
pub fn sync_tg_child(state: &SharedState) {
    let tracked_alive = {
        let mut guard = lock(state);
        match guard.tg_child.as_mut().map(|c| c.try_wait()) {
            Some(Ok(None)) => true,
            Some(_) => {
                guard.tg_child = None;
                false
            }
            None => false,
        }
    };
    if tracked_alive {
        mark_tg_running(true);
    } else {
        tg_process_running();
    }
}

#[cfg(test)]
mod tests {
    use super::proxy_link;

    #[test]
    fn link_formats_match_tg_ws_proxy() {
        let s = "00112233445566778899aabbccddeeff";
        assert_eq!(
            proxy_link("127.0.0.1", 1443, s, None),
            format!("tg://proxy?server=127.0.0.1&port=1443&secret=dd{s}")
        );
        assert_eq!(
            proxy_link("0.0.0.0", 1443, s, Some("ya.ru")),
            format!("tg://proxy?server=127.0.0.1&port=1443&secret=ee{s}79612e7275")
        );
    }
}

use serde::{Deserialize, Serialize};
use std::process::Child;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

pub use crate::config::{ensure_tg_secret, load_config, update_config};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BypassStatus {
    pub running: bool,
    pub strategy: Option<String>,
    pub pid: Option<u32>,
    pub message: String,
    /// Unix-время запуска обхода (сек), если запущен панелью.
    pub started_at: Option<u64>,
    pub probing: bool,
}

/// Последняя проверка доступности Discord/YouTube.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HealthSnapshot {
    pub checked_at: u64,
    pub ok: bool,
    pub targets: Vec<ProbeTargetResult>,
}

pub fn unix_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StrategyInfo {
    pub id: String,
    pub name: String,
    pub path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateInfo {
    pub current: String,
    pub latest: Option<String>,
    pub available: bool,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProbeTargetResult {
    pub name: String,
    pub ok: bool,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProbeStrategyResult {
    pub id: String,
    pub name: String,
    pub score: u32,
    pub targets: Vec<ProbeTargetResult>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProbeProgress {
    pub index: usize,
    pub total: usize,
    pub strategy_id: String,
    pub strategy_name: String,
    pub phase: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProbeResult {
    pub best_id: Option<String>,
    pub best_name: Option<String>,
    pub results: Vec<ProbeStrategyResult>,
    pub message: String,
    /// Unix-время в секундах (строкой — так ждёт фронт и старые конфиги).
    #[serde(default)]
    pub tested_at: Option<String>,
    /// Автотест остановлен пользователем — не запускать «лучшую» стратегию.
    #[serde(default)]
    pub aborted: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TgStatus {
    pub installed: bool,
    pub running: bool,
    pub host: String,
    pub port: u16,
    pub secret: String,
    pub version: String,
    pub message: String,
    /// Ссылка `tg://proxy?...` для подключения в один клик.
    pub link: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct PanelSettingsPatch {
    pub auto_probe_on_start: Option<bool>,
    pub auto_start_best: Option<bool>,
    pub stop_bypass_on_exit: Option<bool>,
    pub stop_tg_on_exit: Option<bool>,
    pub minimize_to_tray: Option<bool>,
    pub tg_auto_start: Option<bool>,
    pub windows_autostart: Option<bool>,
    pub watchdog_enabled: Option<bool>,
    pub health_check_minutes: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct TgSettingsPatch {
    pub host: Option<String>,
    pub port: Option<u16>,
    pub secret: Option<String>,
    pub auto_start: Option<bool>,
    pub fake_tls_domain: Option<String>,
    pub no_cfproxy: Option<bool>,
    pub buf_kb: Option<u32>,
    pub pool_size: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SettingsSnapshot {
    pub auto_probe_on_start: bool,
    pub auto_start_best: bool,
    pub stop_bypass_on_exit: bool,
    pub stop_tg_on_exit: bool,
    pub minimize_to_tray: bool,
    pub tg_auto_start: bool,
    pub windows_autostart: bool,
    pub watchdog_enabled: bool,
    pub health_check_minutes: u32,
    pub tg_host: String,
    pub tg_port: u16,
    pub tg_secret: String,
    pub tg_fake_tls_domain: String,
    pub tg_no_cfproxy: bool,
    pub tg_buf_kb: u32,
    pub tg_pool_size: u32,
    pub game_filter: String,
    pub ipset_filter: String,
    pub bypass_running: bool,
    pub tg_running: bool,
}

pub const MSG_READY: &str = "Готов к запуску";

/// Runtime-состояние. Правило: под lock'ом этого mutex — только чтение и
/// запись полей. Никаких процессов, сети и sleep.
pub struct AppState {
    pub strategy: Option<String>,
    pub child: Option<Child>,
    pub tg_child: Option<Child>,
    pub message: String,
    pub probing: bool,
    pub probe_cancel: Arc<AtomicBool>,
    /// Пользователь хочет, чтобы обход работал (watchdog).
    pub want_bypass: bool,
    /// Пользователь хочет, чтобы TG работал (watchdog).
    pub want_tg: bool,
    /// Пауза watchdog на время обновлений и тяжёлых операций.
    pub maintenance: bool,
    pub started_at: Option<u64>,
    pub health: Option<HealthSnapshot>,
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            strategy: None,
            child: None,
            tg_child: None,
            message: MSG_READY.into(),
            probing: false,
            probe_cancel: Arc::new(AtomicBool::new(false)),
            want_bypass: false,
            want_tg: false,
            maintenance: false,
            started_at: None,
            health: None,
        }
    }
}

pub type SharedState = Mutex<AppState>;

pub fn read_version_tag(path: &std::path::Path) -> String {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|raw| serde_json::from_str::<serde_json::Value>(&raw).ok())
        .and_then(|v| v.get("tag").and_then(|t| t.as_str()).map(str::to_string))
        .unwrap_or_else(|| "none".into())
}

pub fn read_local_version() -> String {
    read_version_tag(&crate::paths::zapret_dir().join("version.json"))
}

pub fn status_from(state: &AppState) -> BypassStatus {
    let running = state.child.is_some() || crate::process::winws_running_cached();
    let message =
        if !state.probing && running && (state.message == MSG_READY || state.message.is_empty()) {
            "zapret активен".into()
        } else {
            state.message.clone()
        };
    BypassStatus {
        running,
        strategy: state.strategy.clone(),
        pid: state.child.as_ref().map(|c| c.id()),
        message,
        started_at: if running { state.started_at } else { None },
        probing: state.probing,
    }
}

pub fn request_probe_cancel(state: &mut AppState) {
    state.probe_cancel.store(true, Ordering::SeqCst);
}

use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::process::Child;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BypassStatus {
    pub running: bool,
    pub strategy: Option<String>,
    pub pid: Option<u32>,
    pub message: String,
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
    #[serde(default)]
    pub tested_at: Option<String>,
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
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PanelConfig {
    pub last_good_strategy: Option<String>,
    #[serde(default = "default_true")]
    pub auto_probe_on_start: bool,
    #[serde(default = "default_true")]
    pub auto_start_best: bool,
    #[serde(default)]
    pub tg_secret: Option<String>,
    #[serde(default = "default_true")]
    pub tg_auto_start: bool,
    #[serde(default = "default_true")]
    pub stop_bypass_on_exit: bool,
    #[serde(default = "default_false")]
    pub stop_tg_on_exit: bool,
    #[serde(default = "default_true")]
    pub minimize_to_tray: bool,
    #[serde(default = "default_tg_host")]
    pub tg_host: String,
    #[serde(default = "default_tg_port")]
    pub tg_port: u16,
    #[serde(default)]
    pub tg_fake_tls_domain: Option<String>,
    #[serde(default)]
    pub tg_no_cfproxy: bool,
    #[serde(default = "default_tg_buf_kb")]
    pub tg_buf_kb: u32,
    #[serde(default = "default_tg_pool_size")]
    pub tg_pool_size: u32,
    #[serde(default)]
    pub last_probe: Option<ProbeResult>,
    #[serde(default = "default_false")]
    pub windows_autostart: bool,
    #[serde(default = "default_true")]
    pub watchdog_enabled: bool,
    /// 0 = выкл. Иначе интервал в минутах.
    #[serde(default = "default_health_minutes")]
    pub health_check_minutes: u32,
}

fn default_true() -> bool {
    true
}

fn default_false() -> bool {
    false
}

fn default_tg_host() -> String {
    "127.0.0.1".into()
}

fn default_tg_port() -> u16 {
    1443
}

fn default_tg_buf_kb() -> u32 {
    256
}

fn default_tg_pool_size() -> u32 {
    4
}

fn default_health_minutes() -> u32 {
    15
}

impl Default for PanelConfig {
    fn default() -> Self {
        Self {
            last_good_strategy: None,
            auto_probe_on_start: true,
            auto_start_best: true,
            tg_secret: None,
            tg_auto_start: true,
            stop_bypass_on_exit: true,
            stop_tg_on_exit: false,
            minimize_to_tray: true,
            tg_host: default_tg_host(),
            tg_port: default_tg_port(),
            tg_fake_tls_domain: None,
            tg_no_cfproxy: false,
            tg_buf_kb: default_tg_buf_kb(),
            tg_pool_size: default_tg_pool_size(),
            last_probe: None,
            windows_autostart: false,
            watchdog_enabled: true,
            health_check_minutes: default_health_minutes(),
        }
    }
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

pub struct AppState {
    pub strategy: Option<String>,
    pub child: Option<Child>,
    pub tg_child: Option<Child>,
    pub message: String,
    pub local_version: String,
    pub probing: bool,
    pub bootstrapped: bool,
    pub probe_cancel: Arc<AtomicBool>,
    /// User wants bypass running (watchdog).
    pub want_bypass: bool,
    /// User wants TG running (watchdog).
    pub want_tg: bool,
    /// Pause watchdog during updates / heavy jobs.
    pub maintenance: bool,
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            strategy: None,
            child: None,
            tg_child: None,
            message: "Готов к запуску".into(),
            local_version: read_local_version(),
            probing: false,
            bootstrapped: false,
            probe_cancel: Arc::new(AtomicBool::new(false)),
            want_bypass: false,
            want_tg: false,
            maintenance: false,
        }
    }
}

pub type SharedState = Mutex<AppState>;

pub fn project_root() -> PathBuf {
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    if cwd.join("vendor").exists() {
        cwd
    } else if cwd.join("../vendor").exists() {
        cwd.join("..")
    } else {
        cwd
    }
}

pub fn zapret_dir() -> PathBuf {
    project_root().join("vendor").join("zapret")
}

pub fn tg_dir() -> PathBuf {
    project_root().join("vendor").join("tg-ws-proxy")
}

pub fn config_path() -> PathBuf {
    project_root().join("vendor").join("panel-config.json")
}

pub fn load_config() -> PanelConfig {
    let path = config_path();
    std::fs::read_to_string(path)
        .ok()
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default()
}

pub fn save_config(config: &PanelConfig) -> Result<(), String> {
    let path = config_path();
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let raw = serde_json::to_string_pretty(config).map_err(|e| e.to_string())?;
    std::fs::write(path, raw).map_err(|e| e.to_string())
}

pub fn update_config(mutate: impl FnOnce(&mut PanelConfig)) -> Result<PanelConfig, String> {
    let mut cfg = load_config();
    mutate(&mut cfg);
    save_config(&cfg)?;
    Ok(cfg)
}

pub fn ensure_tg_secret() -> Result<String, String> {
    let cfg = load_config();
    if let Some(secret) = cfg.tg_secret.filter(|s| s.len() == 32) {
        return Ok(secret);
    }
    let secret = format!("{:032x}", rand_u128());
    update_config(|c| c.tg_secret = Some(secret.clone()))?;
    Ok(secret)
}

fn rand_u128() -> u128 {
    use std::time::{SystemTime, UNIX_EPOCH};
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let pid = std::process::id() as u128;
    nanos ^ (pid << 64) ^ 0xA5A5_F00D_C0DE_BEEF
}

pub fn read_local_version() -> String {
    let path = zapret_dir().join("version.json");
    if let Ok(raw) = std::fs::read_to_string(path) {
        if let Ok(v) = serde_json::from_str::<serde_json::Value>(&raw) {
            if let Some(tag) = v.get("tag").and_then(|x| x.as_str()) {
                return tag.to_string();
            }
        }
    }
    "none".into()
}

pub fn refresh_local_version(state: &mut AppState) {
    state.local_version = read_local_version();
}

pub fn status_from(state: &AppState) -> BypassStatus {
    // Cheap path only — never spawn tasklist here (it freezes UI under load).
    let running = state.child.is_some() || crate::process::winws_running_cached();
    let message = if state.probing {
        state.message.clone()
    } else if running {
        if state.message == "Готов к запуску" || state.message.is_empty() {
            "zapret активен".into()
        } else {
            state.message.clone()
        }
    } else {
        state.message.clone()
    };
    BypassStatus {
        running,
        strategy: state.strategy.clone(),
        pid: state.child.as_ref().map(|c| c.id()),
        message,
    }
}

pub fn request_probe_cancel(state: &mut AppState) {
    state.probe_cancel.store(true, Ordering::SeqCst);
    state.probing = false;
}

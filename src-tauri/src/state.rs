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
}

fn default_true() -> bool {
    true
}

impl Default for PanelConfig {
    fn default() -> Self {
        Self {
            last_good_strategy: None,
            auto_probe_on_start: true,
            auto_start_best: true,
            tg_secret: None,
            tg_auto_start: true,
        }
    }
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
    let winws = crate::process::winws_running();
    let running = state.child.is_some() || winws;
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

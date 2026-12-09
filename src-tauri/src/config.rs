//! Конфиг панели: один экземпляр в памяти под mutex, атомарная запись на диск.
//!
//! Раньше каждый вызов читал файл, менял и писал обратно — параллельные
//! изменения (автотест + настройки) теряли друг друга, а оборванная запись
//! превращала файл в мусор и все настройки молча сбрасывались.

use crate::paths::config_path;
use crate::state::ProbeResult;
use crate::sync::lock;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;
use std::sync::{Mutex, OnceLock};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PanelConfig {
    #[serde(default)]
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
    #[serde(default)]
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
    #[serde(default)]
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

pub fn default_tg_host() -> String {
    "127.0.0.1".into()
}

pub const DEFAULT_TG_PORT: u16 = 1443;

fn default_tg_port() -> u16 {
    DEFAULT_TG_PORT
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
        // Пустой JSON-объект → все serde-дефолты; единый источник правды.
        serde_json::from_str("{}").expect("PanelConfig defaults")
    }
}

impl PanelConfig {
    pub fn tg_host_or_default(&self) -> String {
        let host = self.tg_host.trim();
        if host.is_empty() {
            default_tg_host()
        } else {
            host.to_string()
        }
    }

    pub fn tg_port_or_default(&self) -> u16 {
        if self.tg_port == 0 {
            DEFAULT_TG_PORT
        } else {
            self.tg_port
        }
    }
}

static CONFIG: OnceLock<Mutex<PanelConfig>> = OnceLock::new();

fn cell() -> &'static Mutex<PanelConfig> {
    CONFIG.get_or_init(|| Mutex::new(read_from_disk(&config_path())))
}

fn read_from_disk(path: &Path) -> PanelConfig {
    let raw = match fs::read_to_string(path) {
        Ok(raw) => raw,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return PanelConfig::default(),
        Err(e) => {
            log::error!("config: не прочитать {}: {e}", path.display());
            return PanelConfig::default();
        }
    };
    match serde_json::from_str::<PanelConfig>(raw.trim_start_matches('\u{feff}')) {
        Ok(cfg) => cfg,
        Err(e) => {
            // Не затираем молча: сохраняем битый файл рядом для разбора.
            let bad = path.with_extension("json.bad");
            log::error!(
                "config: битый JSON ({e}), сохраняю копию в {} и беру дефолты",
                bad.display()
            );
            let _ = fs::copy(path, &bad);
            PanelConfig::default()
        }
    }
}

/// Атомарная запись: tmp-файл рядом + rename (на Windows заменяет существующий).
pub fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    }
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, bytes).map_err(|e| format!("{}: {e}", tmp.display()))?;
    fs::rename(&tmp, path).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        format!("{}: {e}", path.display())
    })
}

fn save(cfg: &PanelConfig) -> Result<(), String> {
    let raw = serde_json::to_string_pretty(cfg).map_err(|e| e.to_string())?;
    write_atomic(&config_path(), raw.as_bytes())
}

/// Снимок текущего конфига.
pub fn load_config() -> PanelConfig {
    lock(cell()).clone()
}

/// Изменить и сохранить конфиг. Lock держится на время mutate + записи,
/// поэтому параллельные изменения не теряются.
pub fn update_config(mutate: impl FnOnce(&mut PanelConfig)) -> Result<PanelConfig, String> {
    let mut guard = lock(cell());
    let mut next = guard.clone();
    mutate(&mut next);
    save(&next)?;
    *guard = next.clone();
    Ok(next)
}

fn is_valid_secret(s: &str) -> bool {
    s.len() == 32 && s.chars().all(|c| c.is_ascii_hexdigit())
}

pub fn validate_secret(s: &str) -> Result<(), String> {
    if is_valid_secret(s) {
        Ok(())
    } else {
        Err("Secret должен быть 32 hex-символа".into())
    }
}

/// Secret для tg-ws-proxy; генерируется криптостойко при первом обращении.
pub fn ensure_tg_secret() -> Result<String, String> {
    if let Some(secret) = load_config().tg_secret.filter(|s| is_valid_secret(s)) {
        return Ok(secret);
    }
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).map_err(|e| format!("Генератор случайных чисел: {e}"))?;
    let secret: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
    let cfg = update_config(|c| {
        // Другой поток мог успеть сгенерировать раньше нас.
        if !c.tg_secret.as_deref().is_some_and(is_valid_secret) {
            c.tg_secret = Some(secret.clone());
        }
    })?;
    Ok(cfg.tg_secret.unwrap_or(secret))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Конфиг, сохранённый панелью 0.4 (secret заменён), должен читаться без потерь.
    #[test]
    fn reads_real_v04_config() {
        let raw = include_str!("../tests/fixtures/panel-config-0.4.json");
        let c: PanelConfig = serde_json::from_str(raw).expect("0.4 config parses");
        assert_eq!(
            c.last_good_strategy.as_deref(),
            Some("general--fake-tls-auto-alt2-")
        );
        assert_eq!(
            c.tg_secret.as_deref(),
            Some("0123456789abcdef0123456789abcdef")
        );
        assert_eq!(c.tg_fake_tls_domain, None);
        let probe = c.last_probe.expect("last_probe kept");
        assert!(!probe.results.is_empty());
        assert!(!probe.aborted);
        let original: serde_json::Value = serde_json::from_str(raw).unwrap();
        let roundtrip = serde_json::to_value(PanelConfig {
            last_probe: None,
            ..serde_json::from_str(raw).unwrap()
        })
        .unwrap();
        for key in original.as_object().unwrap().keys() {
            if key != "last_probe" {
                assert_eq!(original[key], roundtrip[key], "field {key} changed");
            }
        }
    }

    #[test]
    fn defaults_match_previous_release() {
        let c = PanelConfig::default();
        assert!(c.auto_probe_on_start);
        assert!(c.auto_start_best);
        assert!(c.tg_auto_start);
        assert!(c.stop_bypass_on_exit);
        assert!(!c.stop_tg_on_exit);
        assert!(c.minimize_to_tray);
        assert_eq!(c.tg_host, "127.0.0.1");
        assert_eq!(c.tg_port, 1443);
        assert_eq!(c.tg_buf_kb, 256);
        assert_eq!(c.tg_pool_size, 4);
        assert!(!c.windows_autostart);
        assert!(c.watchdog_enabled);
        assert_eq!(c.health_check_minutes, 15);
    }

    #[test]
    fn reads_v04_config() {
        let raw = r#"{"last_good_strategy":"general--alt-","auto_probe_on_start":true,
            "auto_start_best":false,"tg_secret":"00112233445566778899aabbccddeeff",
            "tg_auto_start":true,"stop_bypass_on_exit":true,"stop_tg_on_exit":false,
            "minimize_to_tray":true,"tg_host":"127.0.0.1","tg_port":1443,
            "tg_fake_tls_domain":null,"tg_no_cfproxy":false,"tg_buf_kb":256,"tg_pool_size":4,
            "last_probe":{"best_id":"x","best_name":"X","results":[],"message":"m","tested_at":"1765000000"},
            "windows_autostart":false,"watchdog_enabled":true,"health_check_minutes":15}"#;
        let c: PanelConfig = serde_json::from_str(raw).unwrap();
        assert_eq!(c.last_good_strategy.as_deref(), Some("general--alt-"));
        assert!(!c.auto_start_best);
        assert_eq!(
            c.last_probe.unwrap().tested_at.as_deref(),
            Some("1765000000")
        );
    }

    #[test]
    fn corrupt_file_is_backed_up() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("panel-config.json");
        fs::write(&path, "{ not json").unwrap();
        let c = read_from_disk(&path);
        assert!(c.auto_probe_on_start);
        assert!(dir.path().join("panel-config.json.bad").exists());
    }

    #[test]
    fn atomic_write_replaces() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.json");
        write_atomic(&path, b"1").unwrap();
        write_atomic(&path, b"2").unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "2");
        assert!(!dir.path().join("a.tmp").exists());
    }

    #[test]
    fn secret_validation() {
        assert!(validate_secret("00112233445566778899aabbccddeeff").is_ok());
        assert!(validate_secret("xyz").is_err());
        assert!(validate_secret("00112233445566778899aabbccddeefg").is_err());
    }
}

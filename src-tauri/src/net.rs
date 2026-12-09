//! HTTP: GitHub releases и скачивание файлов.

use serde::Deserialize;
use std::io::Read;
use std::time::Duration;

pub const USER_AGENT: &str = concat!("zapret-panel/", env!("CARGO_PKG_VERSION"));

#[derive(Debug, Deserialize)]
pub struct GhRelease {
    pub tag_name: String,
    #[serde(default)]
    pub body: Option<String>,
    #[serde(default)]
    pub assets: Vec<GhAsset>,
}

#[derive(Debug, Deserialize)]
pub struct GhAsset {
    pub name: String,
    pub browser_download_url: String,
    #[serde(default)]
    pub size: u64,
}

pub fn client(timeout: Duration) -> Result<reqwest::blocking::Client, String> {
    reqwest::blocking::Client::builder()
        .user_agent(USER_AGENT)
        .connect_timeout(Duration::from_secs(15))
        .timeout(timeout)
        .build()
        .map_err(|e| e.to_string())
}

pub fn fetch_latest_release(repo: &str) -> Result<GhRelease, String> {
    let url = format!("https://api.github.com/repos/{repo}/releases/latest");
    let resp = client(Duration::from_secs(30))?
        .get(&url)
        .header("Accept", "application/vnd.github+json")
        .send()
        .map_err(|e| format!("GitHub ({repo}): {e}"))?;
    let status = resp.status();
    if status.as_u16() == 403 || status.as_u16() == 429 {
        return Err(format!(
            "GitHub ({repo}): превышен лимит запросов, попробуй позже"
        ));
    }
    if !status.is_success() {
        return Err(format!("GitHub ({repo}): HTTP {status}"));
    }
    resp.json::<GhRelease>()
        .map_err(|e| format!("GitHub ({repo}): не разобрать ответ: {e}"))
}

pub fn download_bytes(url: &str, timeout: Duration) -> Result<Vec<u8>, String> {
    let mut resp = client(timeout)?
        .get(url)
        .send()
        .map_err(|e| format!("Скачивание: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("Скачивание: HTTP {}", resp.status()));
    }
    let mut buf = Vec::new();
    resp.read_to_end(&mut buf)
        .map_err(|e| format!("Скачивание прервано: {e}"))?;
    Ok(buf)
}

/// Обрезать текст до `max` символов (не байт — UTF-8 безопасно).
pub fn truncate_chars(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        let mut out: String = s.chars().take(max).collect();
        out.push('…');
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn truncate_is_utf8_safe() {
        let s = "Изменения ".repeat(50);
        let t = truncate_chars(&s, 221);
        assert_eq!(t.chars().count(), 222);
        assert_eq!(truncate_chars("abc", 5), "abc");
    }
}

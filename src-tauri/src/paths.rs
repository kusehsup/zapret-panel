//! Где лежат данные панели.
//!
//! Раньше всё считалось от текущей рабочей папки (cwd). Это ломалось при
//! автозапуске из Планировщика (cwd = `C:\Windows\System32`) и при запуске
//! через ярлык с другой рабочей папкой. Теперь база — папка рядом с exe
//! (`<install>\vendor`), в dev-сборке — `vendor` в корне репозитория.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

static DATA_ROOT: OnceLock<PathBuf> = OnceLock::new();

fn exe_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| PathBuf::from("."))
}

fn resolve_data_root() -> PathBuf {
    let exe_dir = exe_dir();

    // Dev: exe лежит в src-tauri/target/<profile>/ — ищем vendor выше по дереву.
    if cfg!(debug_assertions) {
        for dir in exe_dir.ancestors().take(5) {
            let candidate = dir.join("vendor");
            if candidate.is_dir() {
                return candidate;
            }
        }
    }

    exe_dir.join("vendor")
}

/// Корень данных: `<папка exe>\vendor`.
pub fn data_root() -> &'static Path {
    DATA_ROOT.get_or_init(resolve_data_root)
}

pub fn zapret_dir() -> PathBuf {
    data_root().join("zapret")
}

pub fn tg_dir() -> PathBuf {
    data_root().join("tg-ws-proxy")
}

pub fn config_path() -> PathBuf {
    data_root().join("panel-config.json")
}

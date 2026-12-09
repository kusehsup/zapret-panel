use crate::winproc;
use std::time::Duration;

pub use winproc::is_elevated;

/// Аргумент нового (повышенного) экземпляра: дождаться выхода старого,
/// прежде чем занимать single-instance.
pub const RELAUNCH_WAIT_ARG: &str = "--relaunch-wait";

/// Перезапустить панель с правами администратора (UAC).
pub fn relaunch_as_admin() -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let cwd = exe
        .parent()
        .map(std::path::Path::to_path_buf)
        .unwrap_or_else(|| std::path::PathBuf::from("."));
    let params = format!("{RELAUNCH_WAIT_ARG} {}", std::process::id());
    winproc::shell_runas(&exe, &params, &cwd)
}

/// Вызывается в самом начале `run()`: если нас запустили через
/// [`relaunch_as_admin`], ждём, пока старый экземпляр завершится.
pub fn wait_for_previous_instance() {
    let args: Vec<String> = std::env::args().collect();
    let Some(pos) = args.iter().position(|a| a == RELAUNCH_WAIT_ARG) else {
        return;
    };
    if let Some(pid) = args.get(pos + 1).and_then(|p| p.parse::<u32>().ok()) {
        winproc::wait_pid_exit(pid, Duration::from_secs(10));
    }
}

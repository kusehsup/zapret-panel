use std::os::windows::process::CommandExt;
use std::process::Command;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const TASK_NAME: &str = "ZapretPanel";

fn exe_path() -> Result<String, String> {
    let path = std::env::current_exe().map_err(|e| e.to_string())?;
    Ok(path.to_string_lossy().into_owned())
}

fn run_schtasks(args: &[&str]) -> Result<std::process::Output, String> {
    let mut cmd = Command::new("schtasks");
    cmd.args(args)
        .stdin(std::process::Stdio::null())
        .creation_flags(CREATE_NO_WINDOW);
    cmd.output().map_err(|e| format!("schtasks: {e}"))
}

pub fn is_enabled() -> bool {
    run_schtasks(&["/Query", "/TN", TASK_NAME])
        .map(|o| o.status.success())
        .unwrap_or(false)
}

pub fn set_enabled(enabled: bool) -> Result<(), String> {
    if !enabled {
        if !is_enabled() {
            return Ok(());
        }
        let out = run_schtasks(&["/Delete", "/TN", TASK_NAME, "/F"])?;
        if out.status.success() {
            return Ok(());
        }
        let err = String::from_utf8_lossy(&out.stderr);
        return Err(format!("Не удалось отключить автозапуск: {err}"));
    }

    let exe = exe_path()?;
    // Quote path for schtasks /TR
    let tr = format!("\"{exe}\"");
    let out = run_schtasks(&[
        "/Create",
        "/F",
        "/TN",
        TASK_NAME,
        "/TR",
        &tr,
        "/SC",
        "ONLOGON",
        "/RL",
        "HIGHEST",
    ])?;
    if out.status.success() {
        return Ok(());
    }
    let err = String::from_utf8_lossy(&out.stderr);
    let stdout = String::from_utf8_lossy(&out.stdout);
    Err(format!(
        "Не удалось включить автозапуск: {} {}",
        err.trim(),
        stdout.trim()
    ))
}

/// Keep Task Scheduler in sync with saved preference.
pub fn sync_from_config(want: bool) -> Result<(), String> {
    if want == is_enabled() {
        return Ok(());
    }
    set_enabled(want)
}

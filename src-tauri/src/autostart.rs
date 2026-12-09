//! Автозапуск через Планировщик заданий (с наивысшими правами — zapret
//! требует администратора, а UAC при входе в систему не нужен).

use crate::winproc::hidden_command;
use std::process::{Output, Stdio};

const TASK_NAME: &str = "ZapretPanel";
/// Аргумент, с которым панель стартует из автозапуска (сразу в трей).
pub const AUTOSTART_ARG: &str = "--autostart";

fn run_schtasks(args: &[&str]) -> Result<Output, String> {
    hidden_command("schtasks")
        .args(args)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("schtasks: {e}"))
}

fn output_text(out: &Output) -> String {
    format!(
        "{} {}",
        String::from_utf8_lossy(&out.stderr).trim(),
        String::from_utf8_lossy(&out.stdout).trim()
    )
    .trim()
    .to_string()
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
        return if out.status.success() {
            Ok(())
        } else {
            Err(format!(
                "Не удалось отключить автозапуск: {}",
                output_text(&out)
            ))
        };
    }

    if !crate::winproc::is_elevated() {
        return Err("Чтобы включить автозапуск, перезапусти панель от администратора".into());
    }
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let tr = format!("\"{}\" {AUTOSTART_ARG}", exe.display());
    let out = run_schtasks(&[
        "/Create", "/F", "/TN", TASK_NAME, "/TR", &tr, "/SC", "ONLOGON", "/RL", "HIGHEST",
    ])?;
    if out.status.success() {
        Ok(())
    } else {
        Err(format!(
            "Не удалось включить автозапуск: {}",
            output_text(&out)
        ))
    }
}

/// Привести задание в соответствие с настройкой. Обновляет путь к exe, если
/// панель переустановили в другое место. Вызывать из фонового потока.
pub fn sync_from_config(want: bool) -> Result<(), String> {
    if want {
        // Пересоздаём всегда: путь/аргументы могли измениться (обновление с 0.4).
        if crate::winproc::is_elevated() {
            return set_enabled(true);
        }
        return Ok(());
    }
    if is_enabled() {
        set_enabled(false)
    } else {
        Ok(())
    }
}

pub fn launched_from_autostart() -> bool {
    std::env::args().any(|a| a == AUTOSTART_ARG)
}

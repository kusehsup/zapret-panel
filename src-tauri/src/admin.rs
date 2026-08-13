use std::process::Command;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// True if the current process token is elevated (admin).
pub fn is_elevated() -> bool {
    #[cfg(windows)]
    {
        // `net session` succeeds only for elevated admins.
        let mut cmd = Command::new("net");
        cmd.arg("session")
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null());
        cmd.creation_flags(CREATE_NO_WINDOW);
        matches!(cmd.status(), Ok(status) if status.success())
    }
    #[cfg(not(windows))]
    {
        false
    }
}

/// Relaunch the current executable with a UAC prompt, then exit.
pub fn relaunch_as_admin() -> Result<(), String> {
    #[cfg(windows)]
    {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let exe_str = exe.to_string_lossy().replace('\'', "''");

        // Preserve working directory so vendor/zapret resolves the same way.
        let cwd = std::env::current_dir()
            .unwrap_or_else(|_| exe.parent().unwrap_or(std::path::Path::new(".")).to_path_buf());
        let cwd_str = cwd.to_string_lossy().replace('\'', "''");

        let ps = format!(
            "Start-Process -FilePath '{exe_str}' -WorkingDirectory '{cwd_str}' -Verb RunAs -WindowStyle Hidden"
        );

        let mut cmd = Command::new("powershell");
        cmd.args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", &ps])
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::piped());
        cmd.creation_flags(CREATE_NO_WINDOW);

        let output = cmd
            .output()
            .map_err(|e| format!("Не удалось вызвать UAC: {e}"))?;
        if !output.status.success() {
            let err = String::from_utf8_lossy(&output.stderr);
            // User cancelled UAC → exit code often non-zero; keep message short.
            if err.to_ascii_lowercase().contains("canceled")
                || err.to_ascii_lowercase().contains("cancelled")
                || output.status.code() == Some(1223)
            {
                return Err("Запрос прав администратора отменён".into());
            }
            return Err(format!(
                "UAC не подтверждён: {}",
                err.trim().chars().take(180).collect::<String>()
            ));
        }
        Ok(())
    }
    #[cfg(not(windows))]
    {
        Err("Перезапуск от администратора поддерживается только на Windows".into())
    }
}

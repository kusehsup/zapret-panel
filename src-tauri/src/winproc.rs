//! Обёртки над WinAPI: процессы, права администратора, UAC, сообщения.
//!
//! Раньше здесь на каждый чих запускались `tasklist`, `taskkill`, `net session`
//! и PowerShell. Это медленно (сотни мс на вызов), а на главном потоке
//! вешало окно.

use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::process::CommandExt;
use std::process::Command;
use std::sync::OnceLock;
use std::time::Duration;

use windows_sys::Win32::Foundation::{
    CloseHandle, GetLastError, ERROR_CANCELLED, HANDLE, INVALID_HANDLE_VALUE, WAIT_OBJECT_0,
    WAIT_TIMEOUT,
};
use windows_sys::Win32::Security::{
    GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY,
};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows_sys::Win32::System::Threading::{
    GetCurrentProcess, OpenProcess, OpenProcessToken, TerminateProcess, WaitForSingleObject,
    PROCESS_SYNCHRONIZE, PROCESS_TERMINATE,
};
use windows_sys::Win32::UI::Shell::{ShellExecuteExW, SEE_MASK_NOASYNC, SHELLEXECUTEINFOW};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    MessageBoxW, MB_ICONERROR, MB_OK, MB_SETFOREGROUND, SW_SHOWNORMAL,
};

pub const CREATE_NO_WINDOW: u32 = 0x0800_0000;

fn wide(s: impl AsRef<OsStr>) -> Vec<u16> {
    s.as_ref().encode_wide().chain(std::iter::once(0)).collect()
}

struct OwnedHandle(HANDLE);

impl Drop for OwnedHandle {
    fn drop(&mut self) {
        if !self.0.is_null() && self.0 != INVALID_HANDLE_VALUE {
            unsafe { CloseHandle(self.0) };
        }
    }
}

/// Команда без окна консоли. Сбрасывает `NoDefaultCurrentDirectoryInExePath`,
/// иначе `cmd` не находит `.bat` в текущей папке.
pub fn hidden_command(program: impl AsRef<OsStr>) -> Command {
    let mut cmd = Command::new(program);
    cmd.creation_flags(CREATE_NO_WINDOW)
        .env_remove("NoDefaultCurrentDirectoryInExePath");
    cmd
}

fn query_elevated() -> bool {
    unsafe {
        let mut token: HANDLE = std::ptr::null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return false;
        }
        let token = OwnedHandle(token);
        let mut elevation = TOKEN_ELEVATION { TokenIsElevated: 0 };
        let mut len = 0u32;
        let ok = GetTokenInformation(
            token.0,
            TokenElevation,
            (&mut elevation as *mut TOKEN_ELEVATION).cast(),
            std::mem::size_of::<TOKEN_ELEVATION>() as u32,
            &mut len,
        );
        ok != 0 && elevation.TokenIsElevated != 0
    }
}

/// Процесс запущен с правами администратора. Не меняется за время жизни
/// процесса, поэтому кэшируется.
pub fn is_elevated() -> bool {
    static CACHE: OnceLock<bool> = OnceLock::new();
    *CACHE.get_or_init(query_elevated)
}

/// PID'ы процессов с указанными именами образа (без учёта регистра).
pub fn pids_by_name(names: &[&str]) -> Vec<u32> {
    let mut out = Vec::new();
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == INVALID_HANDLE_VALUE {
            return out;
        }
        let snap = OwnedHandle(snap);
        let mut entry: PROCESSENTRY32W = std::mem::zeroed();
        entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        if Process32FirstW(snap.0, &mut entry) == 0 {
            return out;
        }
        loop {
            let len = entry
                .szExeFile
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(entry.szExeFile.len());
            let exe = String::from_utf16_lossy(&entry.szExeFile[..len]);
            if names.iter().any(|n| n.eq_ignore_ascii_case(&exe)) {
                out.push(entry.th32ProcessID);
            }
            if Process32NextW(snap.0, &mut entry) == 0 {
                break;
            }
        }
    }
    out
}

pub fn any_running(names: &[&str]) -> bool {
    !pids_by_name(names).is_empty()
}

/// Завершить все процессы с этими именами и дождаться их выхода.
/// Возвращает число процессов, которые не удалось завершить (нет прав).
pub fn kill_by_name(names: &[&str], wait: Duration) -> usize {
    let mut failed = 0;
    for pid in pids_by_name(names) {
        unsafe {
            let h = OpenProcess(PROCESS_TERMINATE | PROCESS_SYNCHRONIZE, 0, pid);
            if h.is_null() {
                failed += 1;
                continue;
            }
            let h = OwnedHandle(h);
            if TerminateProcess(h.0, 1) == 0 {
                failed += 1;
                continue;
            }
            WaitForSingleObject(h.0, wait.as_millis() as u32);
        }
    }
    failed
}

/// Подождать завершения процесса по PID. `true`, если процесс завершился
/// (или его уже нет).
pub fn wait_pid_exit(pid: u32, timeout: Duration) -> bool {
    unsafe {
        let h = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid);
        if h.is_null() {
            return true;
        }
        let h = OwnedHandle(h);
        match WaitForSingleObject(h.0, timeout.as_millis() as u32) {
            WAIT_OBJECT_0 => true,
            WAIT_TIMEOUT => false,
            _ => true,
        }
    }
}

/// Запустить exe через UAC («runas»).
pub fn shell_runas(
    exe: &std::path::Path,
    params: &str,
    cwd: &std::path::Path,
) -> Result<(), String> {
    let verb = wide("runas");
    let file = wide(exe.as_os_str());
    let params = wide(params);
    let dir = wide(cwd.as_os_str());
    unsafe {
        let mut info: SHELLEXECUTEINFOW = std::mem::zeroed();
        info.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
        info.fMask = SEE_MASK_NOASYNC;
        info.lpVerb = verb.as_ptr();
        info.lpFile = file.as_ptr();
        info.lpParameters = params.as_ptr();
        info.lpDirectory = dir.as_ptr();
        info.nShow = SW_SHOWNORMAL;
        if ShellExecuteExW(&mut info) == 0 {
            let err = GetLastError();
            if err == ERROR_CANCELLED {
                return Err("Запрос прав администратора отменён".into());
            }
            return Err(format!(
                "Не удалось запросить права администратора (код {err})"
            ));
        }
    }
    Ok(())
}

/// Открыть файл/папку/URL обработчиком по умолчанию (ShellExecute "open").
pub fn shell_open(target: &OsStr) -> Result<(), String> {
    let verb = wide("open");
    let file = wide(target);
    unsafe {
        let mut info: SHELLEXECUTEINFOW = std::mem::zeroed();
        info.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
        info.fMask = SEE_MASK_NOASYNC;
        info.lpVerb = verb.as_ptr();
        info.lpFile = file.as_ptr();
        info.nShow = SW_SHOWNORMAL;
        if ShellExecuteExW(&mut info) == 0 {
            return Err(format!("Не удалось открыть (код {})", GetLastError()));
        }
    }
    Ok(())
}

/// Модальное окно с ошибкой — для случаев, когда UI ещё/уже недоступен.
pub fn error_box(title: &str, text: &str) {
    let title = wide(title);
    let text = wide(text);
    unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            text.as_ptr(),
            title.as_ptr(),
            MB_OK | MB_ICONERROR | MB_SETFOREGROUND,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_own_process() {
        let exe = std::env::current_exe().unwrap();
        let name = exe.file_name().unwrap().to_string_lossy().to_string();
        let pids = pids_by_name(&[&name]);
        assert!(pids.contains(&std::process::id()));
    }

    #[test]
    fn unknown_process_not_running() {
        assert!(!any_running(&["definitely-not-running-zp.exe"]));
    }
}

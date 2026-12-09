//! Push-события для UI: вместо опроса каждые 2 с бэкенд сам сообщает об
//! изменениях статуса. Watchdog раз в 5 с досылает изменения, случившиеся
//! «снаружи» (процесс упал, его убили).

use crate::process;
use crate::state::{status_from, BypassStatus, SharedState, TgStatus};
use crate::sync::lock;
use crate::tg;
use std::sync::Mutex;
use tauri::menu::MenuItem;
use tauri::{AppHandle, Emitter, Manager, Wry};

/// Пункт меню трея «Включить/выключить обход».
pub struct TrayToggle(pub MenuItem<Wry>);

type StatusKey = (bool, Option<String>, Option<u32>, String, bool);

#[derive(Default)]
struct Last {
    bypass: Option<StatusKey>,
    tg: Option<bool>,
}

static LAST: Mutex<Last> = Mutex::new(Last {
    bypass: None,
    tg: None,
});

fn key(s: &BypassStatus) -> StatusKey {
    (
        s.running,
        s.strategy.clone(),
        s.pid,
        s.message.clone(),
        s.probing,
    )
}

fn update_tray(app: &AppHandle, running: bool) {
    if let Some(item) = app.try_state::<TrayToggle>() {
        let _ = item.0.set_text(if running {
            "Выключить обход"
        } else {
            "Включить обход"
        });
    }
}

/// Текущий статус обхода.
pub fn bypass_status(state: &SharedState) -> BypassStatus {
    let mut guard = lock(state);
    process::sync_child(&mut guard.child);
    status_from(&guard)
}

/// Отправить статус обхода. `force` — даже если не изменился.
pub fn notify_bypass(app: &AppHandle, force: bool) {
    let Some(state) = app.try_state::<SharedState>() else {
        return;
    };
    let status = bypass_status(state.inner());
    let k = key(&status);
    {
        let mut last = lock(&LAST);
        if !force && last.bypass.as_ref() == Some(&k) {
            return;
        }
        last.bypass = Some(k);
    }
    update_tray(app, status.running);
    let _ = app.emit("bypass-status", status);
}

pub fn notify_tg(app: &AppHandle, force: bool) {
    let Some(state) = app.try_state::<SharedState>() else {
        return;
    };
    tg::sync_tg_child(state.inner());
    let running = tg::tg_running_cached();
    {
        let mut last = lock(&LAST);
        if !force && last.tg == Some(running) {
            return;
        }
        last.tg = Some(running);
    }
    let status: TgStatus = tg::status_now(None);
    let _ = app.emit("tg-status", status);
}

pub fn notify_all(app: &AppHandle) {
    notify_bypass(app, true);
    notify_tg(app, true);
}

use std::sync::{Mutex, MutexGuard};

/// Lock, переживающий «отравление» mutex: если какой-то поток запаниковал под
/// lock'ом, остальная панель продолжает работать, а не сыпет ошибками
/// `PoisonError` на каждую команду.
pub fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|poisoned| {
        log::warn!("mutex был отравлен паникой — восстанавливаю");
        poisoned.into_inner()
    })
}

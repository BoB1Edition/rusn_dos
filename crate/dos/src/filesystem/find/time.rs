// Ver: 1 File: crate/dos/src/filesystem/find/time.rs
//! Перевод SystemTime в DOS-дату/время через единый календарь.

use std::time::SystemTime;

/// Совместимость: UTC-вариант (используется там, где нет доступа к FileSystem).
pub fn system_time_to_dos_datetime(t: SystemTime) -> (u16, u16) {
    system_time_to_dos_datetime_tz(t, 0)
}

/// Q126=A: сдвиг часового пояса задаётся конфигом (пока полем FileSystem).
pub fn system_time_to_dos_datetime_tz(t: SystemTime, tz_offset_minutes: i32) -> (u16, u16) {
    let secs = match t.duration_since(std::time::UNIX_EPOCH) {
        Ok(d) => d.as_secs() as i64,
        Err(e) => -(e.duration().as_secs() as i64),
    } + (tz_offset_minutes as i64) * 60;
    crate::calendar::dos_datetime_from_unix(secs)
}

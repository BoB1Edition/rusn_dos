// Ver: 3 File: crate/dos/src/calendar.rs
//! Единый календарь DOS (Q200=A): гражданская дата ↔ unix-секунды ↔ формат DOS.
//! Потребители: filesystem/find.rs (даты файлов) и interrupts/dos/misc.rs (2Ah/2Ch).
//! Алгоритм Hinnant (пролептический григорианский), без хост-времени внутри.

/// Диапазон года, представимый в DOS-дате (7 бит, год-1980).
pub const DOS_YEAR_MIN: i64 = 1980;
pub const DOS_YEAR_MAX: i64 = 2107;
const DOS_EPOCH_SECS: i64 = 315_532_800; // 1980-01-01T00:00:00Z

const DOS_MAX_SECS: i64 = 4_354_819_199;

/// DOS-дата представима только в 1980..2107. Клампим на границе API,
/// чтобы дата и время брались из ОДНОГО момента (Б297).
#[inline]
pub fn clamp_to_dos_range(secs: i64) -> i64 {
    secs.clamp(DOS_EPOCH_SECS, DOS_MAX_SECS)
}


#[inline]
pub fn is_leap(y: i64) -> bool {
    (y % 4 == 0 && y % 100 != 0) || y % 400 == 0
}

/// Дни от 1970-01-01 (может быть отрицательным).
pub fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// (год, месяц, день) из дней от 1970-01-01.
pub fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// 0=Sun … 6=Sat. 1970-01-01 — четверг (4).
#[inline]
pub fn weekday_from_days(z: i64) -> u8 {
    (z + 4).rem_euclid(7) as u8
}

#[inline]
pub fn unix_secs_from_date(y: i64, m: i64, d: i64) -> i64 {
    days_from_civil(y, m, d) * 86_400
}

/// Разбор `YYYY-MM-DD` с полной проверкой (Б294). Владелец формата — здесь,
/// App::validate зовёт именно этот парсер (P13: словарь проверяет владелец).
pub fn parse_date(s: &str) -> Option<(i64, i64, i64)> {
    let t = s.trim();
    let b = t.as_bytes();
    if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
        return None;
    }
    if !b.iter().enumerate().all(|(i, c)| i == 4 || i == 7 || c.is_ascii_digit()) {
        return None;
    }
    let y: i64 = t[0..4].parse().ok()?;
    let m: i64 = t[5..7].parse().ok()?;
    let d: i64 = t[8..10].parse().ok()?;
    if !(DOS_YEAR_MIN..=DOS_YEAR_MAX).contains(&y) || !(1..=12).contains(&m) {
        return None;
    }
    let dim = [31, if is_leap(y) { 29 } else { 28 }, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    if d < 1 || d > dim[(m - 1) as usize] {
        return None;
    }
    Some((y, m, d))
}

#[inline]
pub fn dos_date(y: i64, m: i64, d: i64) -> u16 {
    (((y - DOS_YEAR_MIN) as u16) << 9) | ((m as u16) << 5) | (d as u16)
}

#[inline]
pub fn dos_time(h: i64, mi: i64, s: i64) -> u16 {
    ((h as u16) << 11) | ((mi as u16) << 5) | ((s / 2) as u16)
}

/// (date, time) в формате DOS с клампом к 1980..2107 — поведение find.rs сохранено.
pub fn dos_datetime_from_unix(secs: i64) -> (u16, u16) {
    if secs < DOS_EPOCH_SECS {
        return (dos_date(1980, 1, 1), dos_time(0, 0, 0));
    }
    let days = secs.div_euclid(86_400);
    let sod = secs.rem_euclid(86_400);
    let (y, m, d) = civil_from_days(days);
    if y > DOS_YEAR_MAX {
        return (dos_date(2107, 12, 31), dos_time(23, 59, 58));
    }
    (dos_date(y, m, d), dos_time(sod / 3600, (sod % 3600) / 60, sod % 60))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_dates_roundtrip() {
        for (y, m, d, days) in [
            (1970i64, 1i64, 1i64, 0i64),
            (1980, 1, 1, 3652),
            (2000, 2, 29, 11016),
            (2107, 12, 31, 50402),
        ] {
            assert_eq!(days_from_civil(y, m, d), days, "{y}-{m}-{d}");
            assert_eq!(civil_from_days(days), (y, m, d));
        }
    }

    #[test]
    fn weekday_matches_rbil() {
        assert_eq!(weekday_from_days(0), 4, "1970-01-01 = четверг");
        assert_eq!(weekday_from_days(days_from_civil(1980, 1, 1)), 2, "1980-01-01 = вторник");
    }

    #[test]
    fn parse_date_accepts_and_rejects() {
        assert_eq!(parse_date("1980-01-01"), Some((1980, 1, 1)));
        assert_eq!(parse_date(" 2000-02-29 "), Some((2000, 2, 29)));
        for bad in ["завтра", "1980-02-30", "2023-02-29", "1979-01-01",
                    "2108-01-01", "1980-13-01", "1980-00-10", "1980-01-00",
                    "19800101", "1980-1-1"] {
            assert!(parse_date(bad).is_none(), "должно быть отвергнуто: {bad}");
        }
    }

    #[test]
    fn dos_epoch_and_clamps() {
        assert_eq!(dos_datetime_from_unix(DOS_EPOCH_SECS), (dos_date(1980, 1, 1), 0));
        assert_eq!(dos_datetime_from_unix(0), (dos_date(1980, 1, 1), 0), "ниже эпохи → кламп");
        assert_eq!(dos_datetime_from_unix(i64::MAX / 2).0, dos_date(2107, 12, 31));
    }

    #[test]
    fn dos_packing() {
        assert_eq!(dos_date(1980, 1, 1), 0x0021);
        assert_eq!(dos_time(15, 6, 40), (15 << 11) | (6 << 5) | 20);
    }

    #[test]
    fn clamp_boundaries() {
        // ниже эпохи: 1979-12-31 23:00 → 1980-01-01 00:00:00
        let low = DOS_EPOCH_SECS - 3600;
        assert_eq!(clamp_to_dos_range(low), DOS_EPOCH_SECS);
        assert_eq!(dos_datetime_from_unix(clamp_to_dos_range(low)),
                   (dos_date(1980, 1, 1), 0));

        let high = DOS_MAX_SECS + 10_000;
        assert_eq!(clamp_to_dos_range(high), DOS_MAX_SECS);
        let (d, t) = dos_datetime_from_unix(clamp_to_dos_range(high));
        assert_eq!(d, dos_date(2107, 12, 31));
        assert_eq!(t, dos_time(23, 59, 58));

        let mid = DOS_EPOCH_SECS + 86_400;
        assert_eq!(clamp_to_dos_range(mid), mid);
    }
}
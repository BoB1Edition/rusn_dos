// Ver: 1 File: crate/dos/src/filesystem/find/tests.rs

use std::time::SystemTime;

use super::time::system_time_to_dos_datetime_tz;
use super::wildcard::{attr_ok, fcb_match, make_template, name_fcb};

/// Таблица истинности прямо из PROBE.OUT (DOSBox-X).
#[test]
fn dos_mask_truth_table_from_oracle() {
    let cases = [
        ("*.*", "A.TXT", true),
        ("*.*", "README", true),
        ("*", "README", true),
        ("*", "A.TXT", false),
        ("*.", "README", true),
        ("*.", "A.TXT", false),
        ("???.*", "A.TXT", true),
        ("???.*", "TEST.ASM", false),
        ("???.*", "README", false),
        ("READ*", "README", true),
        ("*.TXT", "A.TXT", true),
        ("*.TXT", "README", false),
    ];
    for (mask, name, want) in cases {
        assert_eq!(
            fcb_match(&name_fcb(name), &make_template(mask)),
            want,
            "{mask} vs {name}"
        );
    }
}

#[test]
fn attribute_mask_is_inclusive() {
    assert!(attr_ok(0x20, 0x00)); // archive проходит всегда
    assert!(attr_ok(0x01, 0x00)); // read-only тоже
    assert!(!attr_ok(0x10, 0x00)); // каталог — нет
    assert!(attr_ok(0x10, 0x10)); // запрошен — да
    assert!(attr_ok(0x20, 0x10)); // и файлы остаются
    assert!(!attr_ok(0x02, 0x00)); // hidden — нет
    assert!(attr_ok(0x02, 0x02));
    assert!(!attr_ok(0x20, 0x08)); // поиск метки тома не возвращает файлы
}

/// Календарь общий: известная дата и сдвиг пояса.
#[test]
fn dos_datetime_uses_shared_calendar() {
    let t = SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(315_532_800 + 3661);
    let (date, time) = system_time_to_dos_datetime_tz(t, 0);
    assert_eq!(date, crate::calendar::dos_date(1980, 1, 1));
    assert_eq!(time, crate::calendar::dos_time(1, 1, 1));
    let (_, shifted) = system_time_to_dos_datetime_tz(t, 60);
    assert_eq!((shifted >> 11) - (time >> 11), 1);
}

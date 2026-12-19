// Ver: 3 File: crate/bus/src/peripherals/video/core/tests.rs

use super::*;

const HZ: u32 = 66_000_000;
/// 6600 тактов = ровно 100_000 нс (без остатка).
const STEP: u64 = (HZ / 10_000) as u64;
/// 1_100_000 тактов ≈ кадр 16.6667 мс (с остатком — проверяет ns_acc).
const FRAME_CYCLES: u64 = (HZ / 60) as u64;

/// Б64: retrace — функция тактов, а не хост-времени (P4).
/// vblank = последние 1.4 мс кадра, т.е. с 15.267 мс.
#[test]
fn retrace_is_deterministic_from_cycles() {
    let mut a = VideoMemory::new();
    let mut b = VideoMemory::new();

    // 100 шагов = 10.0 мс — середина кадра, далеко от vblank.
    for _ in 0..100 {
        a.advance_cycles(STEP, HZ);
        b.advance_cycles(STEP, HZ);
    }
    assert_eq!(a.time_ns, 10_000_000);
    assert_eq!(a.time_ns, b.time_ns, "P4: одинаковые такты → одинаковое время");
    assert_eq!(a.input_status_1(), b.input_status_1());
    assert_eq!(a.input_status_1() & 0x08, 0, "10 мс < 15.267 мс → не vblank");

    // ещё 60 шагов = 16.0 мс — внутри окна vblank (15.267…16.667).
    for _ in 0..60 {
        a.advance_cycles(STEP, HZ);
    }
    assert_eq!(a.time_ns, 16_000_000);
    assert_ne!(a.input_status_1() & 0x08, 0, "16 мс → vertical retrace");
}

/// Мерцание переключается по тактам, без вызова blink_tick.
/// Точки взяты в СЕРЕДИНЕ половин периода (23 и 7), не на границе.
#[test]
fn blink_toggles_by_cycles() {
    let mut v = VideoMemory::new();
    assert!(v.blink_on, "после reset фаза ON");

    // 24 кадра → frames = 23, 23 % 32 = 23 → половина OFF (16..31).
    for _ in 0..24 {
        v.advance_cycles(FRAME_CYCLES, HZ);
    }
    assert!(!v.blink_on, "23-й кадр → фаза OFF");

    // ещё 16 кадров → frames = 39, 39 % 32 = 7 → снова ON.
    for _ in 0..16 {
        v.advance_cycles(FRAME_CYCLES, HZ);
    }
    assert!(v.blink_on, "полный период → фаза вернулась в ON");
}

/// ns_acc не теряет дробную часть: 3 кадра по 16_666_666.67 нс
/// дают ровно 50_000_000, а не 49_999_998.
#[test]
fn ns_accumulator_does_not_drift() {
    let mut v = VideoMemory::new();
    for _ in 0..3 {
        v.advance_cycles(FRAME_CYCLES, HZ);
    }
    assert_eq!(v.time_ns, 50_000_000, "остаток нс обязан переноситься");
}

#[test]
fn cycle_conversion_paths_agree_at_boundary() {
    let mut a = VideoMemory::new();
    let mut b = VideoMemory::new();
    a.advance_cycles((u32::MAX as u64) + 1, HZ); // u128-путь
    b.advance_cycles(u32::MAX as u64, HZ);       // u64-путь, два шага
    b.advance_cycles(1, HZ);
    assert_eq!(a.time_ns, b.time_ns);
    assert_eq!(a.ns_acc, b.ns_acc);
}

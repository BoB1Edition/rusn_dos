// Ver: 1 File: crate/x86/tests/cycles_test.rs
use bus::{Cpu, Machine};

mod common;

/// Счётчик стартует с нуля и растёт монотонно.
#[test]
fn cycles_start_at_zero_and_advance() {
    let (mut cpu, mut mb) = common::boot(&[0x90, 0x90, 0xF4]);
    assert_eq!(mb.cycles(), 0);
    cpu.step(&mut mb);
    let after_one = mb.cycles();
    assert!(after_one > 0, "NOP обязан стоить такты");
    common::run(&mut cpu, &mut mb, 16);
    assert!(mb.cycles() > after_one);
}

/// P4: одинаковый код → одинаковое число тактов, без хост-времени.
#[test]
fn cycles_are_deterministic() {
    let code = [0xB8, 0x34, 0x12, 0x40, 0x48, 0xF4]; // mov ax,1234; inc; dec; hlt
    let (mut a, mut ma) = common::boot(&code);
    let (mut b, mut mb) = common::boot(&code);
    common::run(&mut a, &mut ma, 32);
    common::run(&mut b, &mut mb, 32);
    assert!(ma.cycles() > 0);
    assert_eq!(ma.cycles(), mb.cycles());
}

/// Б206 + T0.1.1: цена REP пропорциональна числу итераций.
#[test]
fn rep_cost_is_proportional_to_iterations() {
    fn total(cx: u16) -> u64 {
        let (mut cpu, mut mb) = common::boot(&[0xF3, 0xA4, 0xF4]);
        for i in 0..8u8 {
            mb.write_mem_u8(0x200 + i as u32, i);
        }
        cpu.registers.set_si(0x200);
        cpu.registers.set_di(0x400);
        cpu.registers.set_cx(cx);
        common::run(&mut cpu, &mut mb, 64);
        mb.cycles()
    }

    // Стоимость одной итерации измеряем напрямую (cx=2 → есть REP-накладные).
    let (mut cpu, mut mb) = common::boot(&[0xF3, 0xA4, 0xF4]);
    mb.write_mem_u8(0x200, 1);
    cpu.registers.set_si(0x200);
    cpu.registers.set_di(0x400);
    cpu.registers.set_cx(2);
    cpu.step(&mut mb);
    let per_iteration = mb.cycles();
    assert!(per_iteration > 0);

    // total(1) = 1 итерация + HLT; total(8) = 8 итераций + HLT.
    assert_eq!(total(8) - total(1), 7 * per_iteration);
}

/// Б14: RDTSC отдаёт счётчик машины, а не ноль.
#[test]
fn rdtsc_reports_machine_cycles() {
    let (mut cpu, mut mb) = common::boot(&[0x90, 0x90, 0x0F, 0x31, 0xF4]);
    cpu.step(&mut mb);
    cpu.step(&mut mb);
    let before = mb.cycles();
    cpu.step(&mut mb); // RDTSC
    let t = ((cpu.registers.edx() as u64) << 32) | cpu.registers.eax() as u64;
    assert!(t > 0, "Б14: RDTSC не должен возвращать ноль");
    assert_eq!(t, before, "EDX:EAX = такты, накопленные ДО этой инструкции");
}

/// Б288: префикс обязан удорожать инструкцию при реальном исполнении,
/// а не только в изолированном вызове timing::instruction_cycles.
#[test]
fn prefixed_instruction_costs_more_in_step() {
    let (mut a, mut ma) = common::boot(&[0x90, 0xF4]);
    a.step(&mut ma);
    let plain = ma.cycles();

    // 66 90 = xchg eax,eax (NOP с операндным префиксом)
    let (mut b, mut mb) = common::boot(&[0x66, 0x90, 0xF4]);
    b.step(&mut mb);
    let prefixed = mb.cycles();

    assert!(prefixed > plain, "0x66 не добавил такты: {prefixed} vs {plain}");
}
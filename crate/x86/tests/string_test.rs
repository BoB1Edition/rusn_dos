// Ver: 5 File: crate/x86/tests/string_test.rs
use bus::{Cpu, Machine, Motherboard};
use x86::cpu::X86Cpu;
use x86::flags;

mod common;

fn boot(bytes: &[u8]) -> (X86Cpu, Motherboard) {
    common::boot_at(bytes, 0x100)
}

#[test]
fn movsb_and_rep_and_df() {
    let (mut cpu, mut board) = boot(&[0xA4, 0xF4]);
    board.write_mem_u8(0x200, 0x41);
    cpu.registers.set_si(0x200);
    cpu.registers.set_di(0x300);
    cpu.step(&mut board);
    assert_eq!(board.read_mem_u8(0x300), 0x41);
    assert_eq!(cpu.registers.si(), 0x201);
    assert_eq!(cpu.registers.di(), 0x301);

    let (mut cpu, mut board) = boot(&[0xF3, 0xA4, 0xF4]);
    for i in 0..4u8 {
        board.write_mem_u8(0x200 + i as u32, 0x10 + i);
    }
    cpu.registers.set_si(0x200);
    cpu.registers.set_di(0x400);
    cpu.registers.set_cx(4);
    common::run(&mut cpu, &mut board, 32);
    assert_eq!(cpu.registers.cx(), 0);
    assert_eq!(board.read_mem_u8(0x403), 0x13);
    assert_eq!(cpu.registers.si(), 0x204);

    let (mut cpu, mut board) = boot(&[0xA4, 0xF4]);
    board.write_mem_u8(0x210, 0x7E);
    cpu.registers.set_si(0x210);
    cpu.registers.set_di(0x220);
    cpu.registers.set_flags(flags::DF | 0x2);
    cpu.step(&mut board);
    assert_eq!(board.read_mem_u8(0x220), 0x7E);
    assert_eq!(cpu.registers.si(), 0x20F);
    assert_eq!(cpu.registers.di(), 0x21F);
}

#[test]
fn movsd_and_stos_lods() {
    let (mut cpu, mut board) = boot(&[0x66, 0xA5, 0xF4]);
    board.write_mem_u32(0x800, 0x1122_3344);
    cpu.registers.set_si(0x800);
    cpu.registers.set_di(0x900);
    cpu.step(&mut board);
    assert_eq!(board.read_mem_u32(0x900), 0x1122_3344);
    assert_eq!(cpu.registers.si(), 0x804);

    let (mut cpu, mut board) = boot(&[0xF3, 0xAA, 0xF4]);
    cpu.registers.set_al(0xAB);
    cpu.registers.set_di(0x500);
    cpu.registers.set_cx(3);
    common::run(&mut cpu, &mut board, 32);
    assert_eq!(board.read_mem_u8(0x500), 0xAB);
    assert_eq!(board.read_mem_u8(0x502), 0xAB);
    assert_eq!(cpu.registers.di(), 0x503);
    assert_eq!(cpu.registers.cx(), 0);

    let (mut cpu, mut board) = boot(&[0xAD, 0xF4]);
    board.write_mem_u16(0x600, 0xBEEF);
    cpu.registers.set_si(0x600);
    cpu.step(&mut board);
    assert_eq!(cpu.registers.ax(), 0xBEEF);
    assert_eq!(cpu.registers.si(), 0x602);
}

#[test]
fn cmps_repe_and_repne() {
    let (mut cpu, mut board) = boot(&[0xF3, 0xA6, 0xF4]);
    board.write_mem_u8(0x1000, 1);
    board.write_mem_u8(0x1001, 2);
    board.write_mem_u8(0x1002, 9);
    board.write_mem_u8(0x2000, 1);
    board.write_mem_u8(0x2001, 2);
    board.write_mem_u8(0x2002, 3);
    cpu.registers.set_si(0x1000);
    cpu.registers.set_di(0x2000);
    cpu.registers.set_cx(3);
    common::run(&mut cpu, &mut board, 32);
    assert_eq!(cpu.registers.cx(), 0);
    assert!(!flags::test_zf(cpu.registers.flags()));
    assert_eq!(cpu.registers.si(), 0x1003);

    let (mut cpu, mut board) = boot(&[0xF2, 0xAE, 0xF4]);
    board.write_mem_u8(0x300, 1);
    board.write_mem_u8(0x301, 2);
    board.write_mem_u8(0x302, 0x42);
    cpu.registers.set_al(0x42);
    cpu.registers.set_di(0x300);
    cpu.registers.set_cx(3);
    common::run(&mut cpu, &mut board, 32);
    assert!(flags::test_zf(cpu.registers.flags()));
    assert_eq!(cpu.registers.cx(), 0);
    assert_eq!(cpu.registers.di(), 0x303);
}

#[test]
fn rep_cx_zero_does_nothing() {
    let (mut cpu, mut board) = boot(&[0xF3, 0xA4, 0xF4]);
    cpu.registers.set_si(0x10);
    cpu.registers.set_di(0x20);
    cpu.registers.set_cx(0);
    cpu.step(&mut board);
    assert_eq!(cpu.registers.si(), 0x10);
    assert_eq!(cpu.registers.di(), 0x20);
    assert_eq!(cpu.registers.ip(), 0x102, "CX=0: IP за инструкцией, отката нет");
    assert!(!cpu.is_halted());
}

/// Б206: одна итерация за step(), IP откатан на префикс REP.
#[test]
fn rep_movsb_one_iteration_per_step() {
    let (mut cpu, mut board) = boot(&[0xF3, 0xA4, 0xF4]);
    for i in 0..3u8 {
        board.write_mem_u8(0x200 + i as u32, 0x10 + i);
    }
    cpu.registers.set_si(0x200);
    cpu.registers.set_di(0x400);
    cpu.registers.set_cx(3);

    cpu.step(&mut board);
    assert_eq!(cpu.registers.cx(), 2, "за один step — ровно одна итерация");
    assert_eq!(cpu.registers.si(), 0x201);
    assert_eq!(cpu.registers.di(), 0x401);
    assert_eq!(board.read_mem_u8(0x400), 0x10);
    assert_eq!(cpu.registers.ip(), 0x100, "IP обязан указывать на префикс F3");
    assert!(!cpu.is_halted());

    common::run(&mut cpu, &mut board, 32);
    assert_eq!(cpu.registers.cx(), 0);
    assert_eq!(cpu.registers.si(), 0x203);
    assert_eq!(board.read_mem_u8(0x402), 0x12);
    assert_eq!(cpu.registers.ip(), 0x103, "после REP IP за инструкцией, HLT исполнен");
}

/// REPE: досрочный выход по ZF=0 сохраняет CX и НЕ откатывает IP.
#[test]
fn repe_cmpsb_early_exit_keeps_cx_and_ip() {
    let (mut cpu, mut board) = boot(&[0xF3, 0xA6, 0xF4]);
    board.write_mem_u8(0x1000, 1);
    board.write_mem_u8(0x1001, 2);
    board.write_mem_u8(0x2000, 1);
    board.write_mem_u8(0x2001, 9); // расхождение на 2-м байте
    cpu.registers.set_si(0x1000);
    cpu.registers.set_di(0x2000);
    cpu.registers.set_cx(3);

    cpu.step(&mut board);
    assert_eq!(cpu.registers.cx(), 2);
    assert!(flags::test_zf(cpu.registers.flags()));
    assert_eq!(cpu.registers.ip(), 0x100);

    cpu.step(&mut board);
    assert_eq!(cpu.registers.cx(), 1, "CX не доедает до нуля при досрочном выходе");
    assert!(!flags::test_zf(cpu.registers.flags()));
    assert_eq!(cpu.registers.ip(), 0x102, "IP за инструкцией, отката нет");
    assert!(!cpu.is_halted(), "HLT ещё не исполнялся");
}

/// REPNE: досрочный выход по ZF=1 сохраняет CX и НЕ откатывает IP.
#[test]
fn repne_scasb_early_exit_keeps_cx_and_ip() {
    let (mut cpu, mut board) = boot(&[0xF2, 0xAE, 0xF4]);
    board.write_mem_u8(0x300, 1);
    board.write_mem_u8(0x301, 0x42); // совпадение на 2-м байте
    cpu.registers.set_al(0x42);
    cpu.registers.set_di(0x300);
    cpu.registers.set_cx(3);

    cpu.step(&mut board);
    assert_eq!(cpu.registers.cx(), 2);
    assert!(!flags::test_zf(cpu.registers.flags()));
    assert_eq!(cpu.registers.ip(), 0x100);

    cpu.step(&mut board);
    assert_eq!(cpu.registers.cx(), 1);
    assert!(flags::test_zf(cpu.registers.flags()));
    assert_eq!(cpu.registers.di(), 0x302);
    assert_eq!(cpu.registers.ip(), 0x102);
    assert!(!cpu.is_halted());
}

/// DF=1 и REP: направление сохраняется между итерациями.
#[test]
fn rep_stosb_df_one_iteration() {
    let (mut cpu, mut board) = boot(&[0xF3, 0xAA, 0xF4]);
    cpu.registers.set_al(0x5A);
    cpu.registers.set_di(0x500);
    cpu.registers.set_cx(2);
    cpu.registers.set_flags(flags::DF | 0x2);

    cpu.step(&mut board);
    assert_eq!(board.read_mem_u8(0x500), 0x5A);
    assert_eq!(cpu.registers.di(), 0x4FF);
    assert_eq!(cpu.registers.cx(), 1);
    assert_eq!(cpu.registers.ip(), 0x100);
    assert!(flags::test_df(cpu.registers.flags()), "DF не должен сбрасываться");

    cpu.step(&mut board);
    assert_eq!(board.read_mem_u8(0x4FF), 0x5A);
    assert_eq!(cpu.registers.di(), 0x4FE);
    assert_eq!(cpu.registers.cx(), 0);
    assert_eq!(cpu.registers.ip(), 0x102);
}

/// Префикс сегмента перечитывается каждую итерацию (IP откатан на префиксы).
#[test]
fn rep_movsb_rereads_segment_prefix() {
    // 2E F3 A4 F4 : CS override, REP MOVSB
    let (mut cpu, mut board) = boot(&[0x2E, 0xF3, 0xA4, 0xF4]);
    cpu.registers.set_ds(0);
    board.write_mem_u8(common::CODE_PHYS + 0x200, 0x77);
    board.write_mem_u8(common::CODE_PHYS + 0x201, 0x88);
    board.write_mem_u8(0x200, 0x11); // в DS этого быть не должно
    cpu.registers.set_si(0x200);
    cpu.registers.set_di(0x400);
    cpu.registers.set_cx(2);

    cpu.step(&mut board);
    assert_eq!(board.read_mem_u8(0x400), 0x77, "источник — CS, не DS");
    assert_eq!(cpu.registers.ip(), 0x100);

    cpu.step(&mut board);
    assert_eq!(board.read_mem_u8(0x401), 0x88, "префикс сохранён на 2-й итерации");
    assert_eq!(cpu.registers.cx(), 0);
}

/// 0x67: счётчик REP — ПОЛНЫЙ ECX (SDM), а не CX.
/// Верхнее слово значимо: CX==0 НЕ завершает REP.
/// Только 2 шага — чтобы ESI не вышел за FFFF (лимиты real mode — Б268, ⏸).
#[test]
fn rep_movsb_uses_full_ecx_with_address_size_prefix() {
    // 0x100: 67 F3 A4 | 0x103: F4
    let (mut cpu, mut board) = boot(&[0x67, 0xF3, 0xA4, 0xF4]);
    for i in 0..3u8 {
        board.write_mem_u8(0x200 + i as u32, 0x20 + i);
    }
    cpu.registers.set_esi(0x200);
    cpu.registers.set_edi(0x400);
    cpu.registers.set_ecx(0x0001_0002);

    cpu.step(&mut board);
    assert_eq!(cpu.registers.ecx(), 0x0001_0001, "декремент полного ECX");
    assert_eq!(cpu.registers.esi(), 0x201, "индекс — ESI, не SI");
    assert_eq!(cpu.registers.edi(), 0x401, "индекс — EDI, не DI");
    assert_eq!(board.read_mem_u8(0x400), 0x20);
    assert_eq!(cpu.registers.ip(), 0x100, "IP откатан на префикс 67");

    cpu.step(&mut board);
    assert_eq!(cpu.registers.ecx(), 0x0001_0000);
    assert_eq!(cpu.registers.cx(), 0, "младшее слово обнулилось...");
    assert_eq!(board.read_mem_u8(0x401), 0x21);
    assert_eq!(
        cpu.registers.ip(), 0x100,
        "...но REP продолжается: счётчик ECX != 0"
    );
    assert!(!cpu.is_halted(), "HLT на 0x103 ещё не достигнут");
}

/// 0x67 с ECX=2: обычное завершение по обнулению ECX.
#[test]
fn rep_movsb_address_size_completes_when_ecx_reaches_zero() {
    let (mut cpu, mut board) = boot(&[0x67, 0xF3, 0xA4, 0xF4]);
    board.write_mem_u8(0x200, 0xAA);
    board.write_mem_u8(0x201, 0xBB);
    cpu.registers.set_esi(0x200);
    cpu.registers.set_edi(0x400);
    cpu.registers.set_ecx(2);

    cpu.step(&mut board);
    assert_eq!(cpu.registers.ecx(), 1);
    assert_eq!(cpu.registers.ip(), 0x100);

    cpu.step(&mut board);
    assert_eq!(cpu.registers.ecx(), 0);
    assert_eq!(board.read_mem_u8(0x400), 0xAA);
    assert_eq!(board.read_mem_u8(0x401), 0xBB);
    assert_eq!(cpu.registers.esi(), 0x202);
    assert_eq!(cpu.registers.edi(), 0x402);
    assert_eq!(cpu.registers.ip(), 0x103, "3-байтная инструкция: IP за ней");
    assert!(!cpu.is_halted(), "HLT ещё не исполнялся");
}
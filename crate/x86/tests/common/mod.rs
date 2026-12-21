// Ver: 3 File: crate/x86/tests/common/mod.rs

#![allow(dead_code)]
//! Общая обвязка интеграционных тестов x86.
//!
//! Код кладётся в CODE_SEG (phys 0x8000) — ЗАВЕДОМО вне IVT (0x0000–0x03FF)
//! и вне всех адресов данных/стека, которые используют существующие тесты.
//! Благодаря этому IP-смещения и адреса данных в тестах менять не нужно.

use bus::{Cpu, Machine, Motherboard};
use x86::cpu::X86Cpu;

pub const CODE_SEG: u16 = 0x0800; // phys 0x8000
pub const CODE_PHYS: u32 = (CODE_SEG as u32) << 4;
pub const MEM_SIZE: usize = 1024 * 1024;

/// CS=CODE_SEG, IP=0, DS=ES=SS=0, SP=0x1000 (стек 0x0FFE вниз, вне кода и IVT).
pub fn boot(code: &[u8]) -> (X86Cpu, Motherboard) {
    boot_at(code, 0)
}

/// То же, но код начинается с произвольного IP-смещения внутри CODE_SEG.
pub fn boot_at(code: &[u8], ip: u16) -> (X86Cpu, Motherboard) {
    let mut mb = Motherboard::new(MEM_SIZE, x86::model::CpuModel::default().cpu_hz_nz());
    let mut cpu = X86Cpu::new();
    cpu.registers.set_cs(CODE_SEG);
    cpu.registers.set_ip(ip);
    cpu.registers.set_ds(0);
    cpu.registers.set_es(0);
    cpu.registers.set_ss(0);
    cpu.registers.set_sp(0x1000);
    cpu.registers.set_flags(x86::flags::IF | 0x02);
    emit(&mut mb, ip, code);
    (cpu, mb)
}

/// Дописывает байты в CODE_SEG:ip (для тестов с несколькими блоками кода).
pub fn emit(mb: &mut Motherboard, ip: u16, bytes: &[u8]) {
    let base = CODE_PHYS + ip as u32;
    for (i, b) in bytes.iter().enumerate() {
        mb.write_mem_u8(base + i as u32, *b);
    }
}

pub fn set_ivt(mb: &mut Motherboard, vector: u8, cs: u16, ip: u16) {
    let a = (vector as u32) * 4;
    mb.write_mem_u16(a, ip);
    mb.write_mem_u16(a + 2, cs);
}

/// (CS, IP) вектора — для проверки, что код его не затёр.
pub fn ivt(mb: &Motherboard, vector: u8) -> (u16, u16) {
    let a = (vector as u32) * 4;
    (mb.read_mem_u16(a + 2), mb.read_mem_u16(a))
}

/// Адрес вершины стека после push'ей.
pub fn frame_addr(cpu: &X86Cpu) -> u32 {
    ((cpu.registers.ss() as u32) << 4) + cpu.registers.sp() as u32
}

/// Кадр исключения: (IP, CS, FLAGS) — в таком порядке они лежат на стеке.
pub fn pushed_frame(mb: &Motherboard, cpu: &X86Cpu) -> (u16, u16, u16) {
    let f = frame_addr(cpu);
    (
        mb.read_mem_u16(f),
        mb.read_mem_u16(f + 2),
        mb.read_mem_u16(f + 4),
    )
}

/// Шагает до halt или лимита; возвращает число шагов.
pub fn run(cpu: &mut X86Cpu, mb: &mut Motherboard, max: usize) -> usize {
    let mut n = 0;
    while !cpu.is_halted() && n < max {
        cpu.step(mb);
        n += 1;
    }
    n
}
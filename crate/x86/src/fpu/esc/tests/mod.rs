// Ver: 4 File: crate/x86/src/fpu/esc/tests/mod.rs
//! Юнит-тесты диспетчера ESC, сгруппированные по опкодам.

mod d8;
mod d9;
mod dc;
mod dd;
mod misc;

use crate::cpu::X86Cpu;

pub(super) fn fresh_cpu() -> X86Cpu {
    let mut cpu = X86Cpu::new();
    cpu.registers.set_cs(0);
    cpu.registers.set_eip(0);
    cpu
}

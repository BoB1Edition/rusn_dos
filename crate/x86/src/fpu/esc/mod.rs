// Ver: 4 File: crate/x86/src/fpu/esc/mod.rs
//! Диспетчер ESC-опкодов x87 (D8h–DFh): проверка CR0.EM/TS (#NM), декод ModRM,
//! вызов операций по группам кодировок (каждая группа — отдельный подмодуль).

mod d8;
mod d9;
mod dc;
mod dd;
mod misc;
#[cfg(test)]
mod tests;

use crate::cpu::X86Cpu;
use crate::modrm::ModRm;
use bus::Machine;

pub const CR0_MP: u32 = 1 << 1;
pub const CR0_EM: u32 = 1 << 2;
pub const CR0_TS: u32 = 1 << 3;

pub fn execute_esc(cpu: &mut X86Cpu, machine: &mut dyn Machine, opcode: u8) {
    let em = cpu.cr0 & CR0_EM != 0;
    let ts = cpu.cr0 & CR0_TS != 0;

    if em || ts {
        log::error!(
            "FPU ESC {:02X} executed with CR0.EM={} CR0.TS={} -> #NM (Device Not Available)",
            opcode,
            em,
            ts
        );
        cpu.halted = true;
        return;
    }

    let es_before = cpu.fpu.status & crate::fpu::state::STAT_ES != 0;

    let modrm = ModRm::from_byte(cpu.fetch_u8(machine));
    let addr = if !modrm.is_register_mode() {
        Some(modrm.resolve_address(cpu, machine, cpu.prefixes.has_address_size))
    } else {
        None
    };

    match opcode {
        0xD8 => d8::dispatch_d8(cpu, machine, &modrm, addr),
        0xD9 => d9::dispatch_d9(cpu, machine, &modrm, addr),
        0xDA => misc::dispatch_da(cpu, machine, &modrm, addr),
        0xDB => misc::dispatch_db(cpu, machine, &modrm, addr),
        0xDC => dc::dispatch_dc(cpu, machine, &modrm, addr),
        0xDD => dd::dispatch_dd(cpu, machine, &modrm, addr),
        0xDE => misc::dispatch_de(cpu, machine, &modrm, addr),
        0xDF => misc::dispatch_df(cpu, machine, &modrm, addr),
        _ => unreachable!("execute_esc вызван для не-ESC опкода {:02X}", opcode),
    }

    let es_after = cpu.fpu.status & crate::fpu::state::STAT_ES != 0;
    if !es_before && es_after {
        log::error!(
            "=== UNMASKED FPU EXCEPTION ===\n\
            Status: {:04X} | Control: {:04X}\n\
            Location: CS:IP = {:04X}:{:04X}\n\
            Instruction bytes: {:02X?}\n\
            =================================",
            cpu.fpu.status,
            cpu.fpu.control,
            cpu.instruction_start_cs,
            cpu.instruction_start_ip,
            cpu.instruction_bytes
        );
        cpu.halted = true;
    }
}

fn not_impl(cpu: &mut X86Cpu, opcode: u8, modrm: &ModRm) {
    crate::stop::halt_modrm(
        cpu,
        emu_diag::StopKind::FpuEsc,
        format!("x87 {opcode:02X}h /{} ({})",
            modrm.reg_field,
            if modrm.is_register_mode() { "reg" } else { "mem" }),
        modrm,
    );
}

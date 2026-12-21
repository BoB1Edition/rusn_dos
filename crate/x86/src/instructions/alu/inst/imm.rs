// Ver: 1 File: crate/x86/src/instructions/alu/inst/imm.rs
//! Формы `AL/AX/EAX, imm` для ALU-инструкций.

use crate::cpu::X86Cpu;
use bus::Machine;

use super::super::core::{
    add8, add16, add32, adc8, adc16, adc32, sub8, sub16, sub32, sbb8, sbb16, sbb32,
};
use super::super::core::{
    apply_arith8, apply_arith16, apply_arith32, apply_logic8, apply_logic16, apply_logic32,
    carry,
};

// TEST
pub fn test_al_imm8(cpu: &mut X86Cpu, machine: &mut dyn Machine) {
    let imm = cpu.fetch_u8(machine);
    let r = cpu.registers.al() & imm;
    apply_logic8(cpu, r);
}

pub fn test_ax_imm16(cpu: &mut X86Cpu, machine: &mut dyn Machine) {
    let imm = cpu.fetch_u16(machine);
    let r = cpu.registers.ax() & imm;
    apply_logic16(cpu, r);
}

pub fn test_eax_imm32(cpu: &mut X86Cpu, machine: &mut dyn Machine) {
    let imm = cpu.fetch_u32(machine);
    let r = cpu.registers.eax() & imm;
    apply_logic32(cpu, r);
}

// ADD
pub fn add_al_imm8(cpu: &mut X86Cpu, machine: &mut dyn Machine) {
    let imm = cpu.fetch_u8(machine);
    let (r, cf, of, af) = add8(cpu.registers.al(), imm);
    apply_arith8(cpu, r, cf, of, af);
    cpu.registers.set_al(r);
}

pub fn add_ax_imm16(cpu: &mut X86Cpu, machine: &mut dyn Machine) {
    let imm = cpu.fetch_u16(machine);
    let (r, cf, of, af) = add16(cpu.registers.ax(), imm);
    apply_arith16(cpu, r, cf, of, af);
    cpu.registers.set_ax(r);
}

pub fn add_eax_imm32(cpu: &mut X86Cpu, machine: &mut dyn Machine) {
    let imm = cpu.fetch_u32(machine);
    let (r, cf, of, af) = add32(cpu.registers.eax(), imm);
    apply_arith32(cpu, r, cf, of, af);
    cpu.registers.set_eax(r);
}

// OR
pub fn or_al_imm8(cpu: &mut X86Cpu, machine: &mut dyn Machine) {
    let imm = cpu.fetch_u8(machine);
    let r = cpu.registers.al() | imm;
    apply_logic8(cpu, r);
    cpu.registers.set_al(r);
}

pub fn or_ax_imm16(cpu: &mut X86Cpu, machine: &mut dyn Machine) {
    let imm = cpu.fetch_u16(machine);
    let r = cpu.registers.ax() | imm;
    apply_logic16(cpu, r);
    cpu.registers.set_ax(r);
}

pub fn or_eax_imm32(cpu: &mut X86Cpu, machine: &mut dyn Machine) {
    let imm = cpu.fetch_u32(machine);
    let r = cpu.registers.eax() | imm;
    apply_logic32(cpu, r);
    cpu.registers.set_eax(r);
}

// ADC
pub fn adc_al_imm8(cpu: &mut X86Cpu, machine: &mut dyn Machine) {
    let imm = cpu.fetch_u8(machine);
    let (r, cf, of, af) = adc8(cpu.registers.al(), imm, carry(cpu));
    apply_arith8(cpu, r, cf, of, af);
    cpu.registers.set_al(r);
}

pub fn adc_ax_imm16(cpu: &mut X86Cpu, machine: &mut dyn Machine) {
    let imm = cpu.fetch_u16(machine);
    let (r, cf, of, af) = adc16(cpu.registers.ax(), imm, carry(cpu));
    apply_arith16(cpu, r, cf, of, af);
    cpu.registers.set_ax(r);
}

pub fn adc_eax_imm32(cpu: &mut X86Cpu, machine: &mut dyn Machine) {
    let imm = cpu.fetch_u32(machine);
    let (r, cf, of, af) = adc32(cpu.registers.eax(), imm, carry(cpu));
    apply_arith32(cpu, r, cf, of, af);
    cpu.registers.set_eax(r);
}

// SBB
pub fn sbb_al_imm8(cpu: &mut X86Cpu, machine: &mut dyn Machine) {
    let imm = cpu.fetch_u8(machine);
    let (r, cf, of, af) = sbb8(cpu.registers.al(), imm, carry(cpu));
    apply_arith8(cpu, r, cf, of, af);
    cpu.registers.set_al(r);
}

pub fn sbb_ax_imm16(cpu: &mut X86Cpu, machine: &mut dyn Machine) {
    let imm = cpu.fetch_u16(machine);
    let (r, cf, of, af) = sbb16(cpu.registers.ax(), imm, carry(cpu));
    apply_arith16(cpu, r, cf, of, af);
    cpu.registers.set_ax(r);
}

pub fn sbb_eax_imm32(cpu: &mut X86Cpu, machine: &mut dyn Machine) {
    let imm = cpu.fetch_u32(machine);
    let (r, cf, of, af) = sbb32(cpu.registers.eax(), imm, carry(cpu));
    apply_arith32(cpu, r, cf, of, af);
    cpu.registers.set_eax(r);
}

// AND
pub fn and_al_imm8(cpu: &mut X86Cpu, machine: &mut dyn Machine) {
    let imm = cpu.fetch_u8(machine);
    let r = cpu.registers.al() & imm;
    apply_logic8(cpu, r);
    cpu.registers.set_al(r);
}

pub fn and_ax_imm16(cpu: &mut X86Cpu, machine: &mut dyn Machine) {
    let imm = cpu.fetch_u16(machine);
    let r = cpu.registers.ax() & imm;
    apply_logic16(cpu, r);
    cpu.registers.set_ax(r);
}

pub fn and_eax_imm32(cpu: &mut X86Cpu, machine: &mut dyn Machine) {
    let imm = cpu.fetch_u32(machine);
    let r = cpu.registers.eax() & imm;
    apply_logic32(cpu, r);
    cpu.registers.set_eax(r);
}

// SUB
pub fn sub_al_imm8(cpu: &mut X86Cpu, machine: &mut dyn Machine) {
    let imm = cpu.fetch_u8(machine);
    let (r, cf, of, af) = sub8(cpu.registers.al(), imm);
    apply_arith8(cpu, r, cf, of, af);
    cpu.registers.set_al(r);
}

pub fn sub_ax_imm16(cpu: &mut X86Cpu, machine: &mut dyn Machine) {
    let imm = cpu.fetch_u16(machine);
    let (r, cf, of, af) = sub16(cpu.registers.ax(), imm);
    apply_arith16(cpu, r, cf, of, af);
    cpu.registers.set_ax(r);
}

pub fn sub_eax_imm32(cpu: &mut X86Cpu, machine: &mut dyn Machine) {
    let imm = cpu.fetch_u32(machine);
    let (r, cf, of, af) = sub32(cpu.registers.eax(), imm);
    apply_arith32(cpu, r, cf, of, af);
    cpu.registers.set_eax(r);
}

// XOR
pub fn xor_al_imm8(cpu: &mut X86Cpu, machine: &mut dyn Machine) {
    let imm = cpu.fetch_u8(machine);
    let r = cpu.registers.al() ^ imm;
    apply_logic8(cpu, r);
    cpu.registers.set_al(r);
}

pub fn xor_ax_imm16(cpu: &mut X86Cpu, machine: &mut dyn Machine) {
    let imm = cpu.fetch_u16(machine);
    let r = cpu.registers.ax() ^ imm;
    apply_logic16(cpu, r);
    cpu.registers.set_ax(r);
}

pub fn xor_eax_imm32(cpu: &mut X86Cpu, machine: &mut dyn Machine) {
    let imm = cpu.fetch_u32(machine);
    let r = cpu.registers.eax() ^ imm;
    apply_logic32(cpu, r);
    cpu.registers.set_eax(r);
}

// CMP
pub fn cmp_al_imm8(cpu: &mut X86Cpu, machine: &mut dyn Machine) {
    let imm = cpu.fetch_u8(machine);
    let (r, cf, of, af) = sub8(cpu.registers.al(), imm);
    apply_arith8(cpu, r, cf, of, af);
}

pub fn cmp_ax_imm16(cpu: &mut X86Cpu, machine: &mut dyn Machine) {
    let imm = cpu.fetch_u16(machine);
    let (r, cf, of, af) = sub16(cpu.registers.ax(), imm);
    apply_arith16(cpu, r, cf, of, af);
}

pub fn cmp_eax_imm32(cpu: &mut X86Cpu, machine: &mut dyn Machine) {
    let imm = cpu.fetch_u32(machine);
    let (r, cf, of, af) = sub32(cpu.registers.eax(), imm);
    apply_arith32(cpu, r, cf, of, af);
}

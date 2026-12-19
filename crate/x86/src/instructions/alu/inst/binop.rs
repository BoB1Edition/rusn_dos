// Ver: 1 File: crate/x86/src/instructions/alu/inst/binop.rs
//! Регистровые/memory формы ALU-инструкций через общий `binop_*`.

use crate::cpu::X86Cpu;
use bus::Machine;

use super::super::core::{Op, Width};
use super::super::eval::{binop_rm_r, binop_r_rm};

// TEST
pub fn test_rm8_r8(cpu: &mut X86Cpu, machine: &mut dyn Machine) {
    binop_rm_r(cpu, machine, Width::B8, Op::Test);
}

pub fn test_rm16_r16(cpu: &mut X86Cpu, machine: &mut dyn Machine) {
    binop_rm_r(cpu, machine, Width::B16, Op::Test);
}

pub fn test_rm32_r32(cpu: &mut X86Cpu, machine: &mut dyn Machine) {
    binop_rm_r(cpu, machine, Width::B32, Op::Test);
}

// ADD
pub fn add_rm8_r8(cpu: &mut X86Cpu, machine: &mut dyn Machine) {
    binop_rm_r(cpu, machine, Width::B8, Op::Add);
}

pub fn add_rm16_r16(cpu: &mut X86Cpu, machine: &mut dyn Machine) {
    binop_rm_r(cpu, machine, Width::B16, Op::Add);
}

pub fn add_rm32_r32(cpu: &mut X86Cpu, machine: &mut dyn Machine) {
    binop_rm_r(cpu, machine, Width::B32, Op::Add);
}

pub fn add_r8_rm8(cpu: &mut X86Cpu, machine: &mut dyn Machine) {
    binop_r_rm(cpu, machine, Width::B8, Op::Add);
}

pub fn add_r16_rm16(cpu: &mut X86Cpu, machine: &mut dyn Machine) {
    binop_r_rm(cpu, machine, Width::B16, Op::Add);
}

pub fn add_r32_rm32(cpu: &mut X86Cpu, machine: &mut dyn Machine) {
    binop_r_rm(cpu, machine, Width::B32, Op::Add);
}

// OR
pub fn or_rm8_r8(cpu: &mut X86Cpu, machine: &mut dyn Machine) {
    binop_rm_r(cpu, machine, Width::B8, Op::Or);
}

pub fn or_rm16_r16(cpu: &mut X86Cpu, machine: &mut dyn Machine) {
    binop_rm_r(cpu, machine, Width::B16, Op::Or);
}

pub fn or_rm32_r32(cpu: &mut X86Cpu, machine: &mut dyn Machine) {
    binop_rm_r(cpu, machine, Width::B32, Op::Or);
}

pub fn or_r8_rm8(cpu: &mut X86Cpu, machine: &mut dyn Machine) {
    binop_r_rm(cpu, machine, Width::B8, Op::Or);
}

pub fn or_r16_rm16(cpu: &mut X86Cpu, machine: &mut dyn Machine) {
    binop_r_rm(cpu, machine, Width::B16, Op::Or);
}

pub fn or_r32_rm32(cpu: &mut X86Cpu, machine: &mut dyn Machine) {
    binop_r_rm(cpu, machine, Width::B32, Op::Or);
}

// ADC
pub fn adc_rm8_r8(cpu: &mut X86Cpu, machine: &mut dyn Machine) {
    binop_rm_r(cpu, machine, Width::B8, Op::Adc);
}

pub fn adc_rm16_r16(cpu: &mut X86Cpu, machine: &mut dyn Machine) {
    binop_rm_r(cpu, machine, Width::B16, Op::Adc);
}

pub fn adc_rm32_r32(cpu: &mut X86Cpu, machine: &mut dyn Machine) {
    binop_rm_r(cpu, machine, Width::B32, Op::Adc);
}

pub fn adc_r8_rm8(cpu: &mut X86Cpu, machine: &mut dyn Machine) {
    binop_r_rm(cpu, machine, Width::B8, Op::Adc);
}

pub fn adc_r16_rm16(cpu: &mut X86Cpu, machine: &mut dyn Machine) {
    binop_r_rm(cpu, machine, Width::B16, Op::Adc);
}

pub fn adc_r32_rm32(cpu: &mut X86Cpu, machine: &mut dyn Machine) {
    binop_r_rm(cpu, machine, Width::B32, Op::Adc);
}

// SBB
pub fn sbb_rm8_r8(cpu: &mut X86Cpu, machine: &mut dyn Machine) {
    binop_rm_r(cpu, machine, Width::B8, Op::Sbb);
}

pub fn sbb_rm16_r16(cpu: &mut X86Cpu, machine: &mut dyn Machine) {
    binop_rm_r(cpu, machine, Width::B16, Op::Sbb);
}

pub fn sbb_rm32_r32(cpu: &mut X86Cpu, machine: &mut dyn Machine) {
    binop_rm_r(cpu, machine, Width::B32, Op::Sbb);
}

pub fn sbb_r8_rm8(cpu: &mut X86Cpu, machine: &mut dyn Machine) {
    binop_r_rm(cpu, machine, Width::B8, Op::Sbb);
}

pub fn sbb_r16_rm16(cpu: &mut X86Cpu, machine: &mut dyn Machine) {
    binop_r_rm(cpu, machine, Width::B16, Op::Sbb);
}

pub fn sbb_r32_rm32(cpu: &mut X86Cpu, machine: &mut dyn Machine) {
    binop_r_rm(cpu, machine, Width::B32, Op::Sbb);
}

// AND
pub fn and_rm8_r8(cpu: &mut X86Cpu, machine: &mut dyn Machine) {
    binop_rm_r(cpu, machine, Width::B8, Op::And);
}

pub fn and_rm16_r16(cpu: &mut X86Cpu, machine: &mut dyn Machine) {
    binop_rm_r(cpu, machine, Width::B16, Op::And);
}

pub fn and_rm32_r32(cpu: &mut X86Cpu, machine: &mut dyn Machine) {
    binop_rm_r(cpu, machine, Width::B32, Op::And);
}

pub fn and_r8_rm8(cpu: &mut X86Cpu, machine: &mut dyn Machine) {
    binop_r_rm(cpu, machine, Width::B8, Op::And);
}

pub fn and_r16_rm16(cpu: &mut X86Cpu, machine: &mut dyn Machine) {
    binop_r_rm(cpu, machine, Width::B16, Op::And);
}

pub fn and_r32_rm32(cpu: &mut X86Cpu, machine: &mut dyn Machine) {
    binop_r_rm(cpu, machine, Width::B32, Op::And);
}

// SUB
pub fn sub_rm8_r8(cpu: &mut X86Cpu, machine: &mut dyn Machine) {
    binop_rm_r(cpu, machine, Width::B8, Op::Sub);
}

pub fn sub_rm16_r16(cpu: &mut X86Cpu, machine: &mut dyn Machine) {
    binop_rm_r(cpu, machine, Width::B16, Op::Sub);
}

pub fn sub_rm32_r32(cpu: &mut X86Cpu, machine: &mut dyn Machine) {
    binop_rm_r(cpu, machine, Width::B32, Op::Sub);
}

pub fn sub_r8_rm8(cpu: &mut X86Cpu, machine: &mut dyn Machine) {
    binop_r_rm(cpu, machine, Width::B8, Op::Sub);
}

pub fn sub_r16_rm16(cpu: &mut X86Cpu, machine: &mut dyn Machine) {
    binop_r_rm(cpu, machine, Width::B16, Op::Sub);
}

pub fn sub_r32_rm32(cpu: &mut X86Cpu, machine: &mut dyn Machine) {
    binop_r_rm(cpu, machine, Width::B32, Op::Sub);
}

// XOR
pub fn xor_rm8_r8(cpu: &mut X86Cpu, machine: &mut dyn Machine) {
    binop_rm_r(cpu, machine, Width::B8, Op::Xor);
}

pub fn xor_rm16_r16(cpu: &mut X86Cpu, machine: &mut dyn Machine) {
    binop_rm_r(cpu, machine, Width::B16, Op::Xor);
}

pub fn xor_rm32_r32(cpu: &mut X86Cpu, machine: &mut dyn Machine) {
    binop_rm_r(cpu, machine, Width::B32, Op::Xor);
}

pub fn xor_r8_rm8(cpu: &mut X86Cpu, machine: &mut dyn Machine) {
    binop_r_rm(cpu, machine, Width::B8, Op::Xor);
}

pub fn xor_r16_rm16(cpu: &mut X86Cpu, machine: &mut dyn Machine) {
    binop_r_rm(cpu, machine, Width::B16, Op::Xor);
}

pub fn xor_r32_rm32(cpu: &mut X86Cpu, machine: &mut dyn Machine) {
    binop_r_rm(cpu, machine, Width::B32, Op::Xor);
}

// CMP
pub fn cmp_rm8_r8(cpu: &mut X86Cpu, machine: &mut dyn Machine) {
    binop_rm_r(cpu, machine, Width::B8, Op::Cmp);
}

pub fn cmp_rm16_r16(cpu: &mut X86Cpu, machine: &mut dyn Machine) {
    binop_rm_r(cpu, machine, Width::B16, Op::Cmp);
}

pub fn cmp_rm32_r32(cpu: &mut X86Cpu, machine: &mut dyn Machine) {
    binop_rm_r(cpu, machine, Width::B32, Op::Cmp);
}

pub fn cmp_r8_rm8(cpu: &mut X86Cpu, machine: &mut dyn Machine) {
    binop_r_rm(cpu, machine, Width::B8, Op::Cmp);
}

pub fn cmp_r16_rm16(cpu: &mut X86Cpu, machine: &mut dyn Machine) {
    binop_r_rm(cpu, machine, Width::B16, Op::Cmp);
}

pub fn cmp_r32_rm32(cpu: &mut X86Cpu, machine: &mut dyn Machine) {
    binop_r_rm(cpu, machine, Width::B32, Op::Cmp);
}

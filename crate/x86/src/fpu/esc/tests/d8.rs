// Ver: 4 File: crate/x86/src/fpu/esc/tests/d8.rs

use super::super::*;
use super::fresh_cpu;
use crate::fpu::F80;
use crate::model;
use bus::Motherboard;

#[test]
fn test_d8_fadd_st0_st1() {
    let mut cpu = fresh_cpu();
    let mut mb = Motherboard::new(0x40000, model::CpuModel::default().cpu_hz_nz());
    cpu.fpu.push(F80::one(false)).unwrap();
    cpu.fpu
        .push(F80::from_parts(false, 16384, 1u64 << 63))
        .unwrap();

    mb.write_mem_u8(0, 0xC1);
    execute_esc(&mut cpu, &mut mb, 0xD8);
    assert!(!cpu.halted);
    let result = cpu.fpu.st(0);
    assert_eq!(result.classify(), crate::fpu::f80::F80Class::Normal);
    assert_eq!(result.biased_exp(), 16384);
    assert_eq!(result.mant, 0xC000_0000_0000_0000);
}

#[test]
fn test_d8_fadd_m32() {
    let mut cpu = fresh_cpu();
    let mut mb = Motherboard::new(0x40000, model::CpuModel::default().cpu_hz_nz());
    cpu.registers.set_bx(0);
    cpu.registers.set_si(0);
    cpu.fpu.push(F80::one(false)).unwrap();
    mb.write_mem_u32(0x10, 0x4000_0000);
    mb.write_mem_u8(0, 0x40);
    mb.write_mem_u8(1, 0x10);

    execute_esc(&mut cpu, &mut mb, 0xD8);
    assert!(!cpu.halted);
    let result = cpu.fpu.st(0);
    assert_eq!(result.biased_exp(), 16384);
    assert_eq!(result.mant, 0xC000_0000_0000_0000);
}

#[test]
fn test_d8_fcom_st0_st1() {
    let mut cpu = fresh_cpu();
    let mut mb = Motherboard::new(0x40000, model::CpuModel::default().cpu_hz_nz());
    cpu.fpu.push(F80::one(false)).unwrap();
    cpu.fpu
        .push(F80::from_parts(false, 16384, 1u64 << 63))
        .unwrap();

    mb.write_mem_u8(0, 0xD1);
    execute_esc(&mut cpu, &mut mb, 0xD8);
    assert!(!cpu.halted);
    assert_eq!(cpu.fpu.status & crate::fpu::state::STAT_C3, 0);
    assert_eq!(cpu.fpu.status & crate::fpu::state::STAT_C2, 0);
    assert_eq!(cpu.fpu.status & crate::fpu::state::STAT_C1, 0);
    assert_eq!(cpu.fpu.status & crate::fpu::state::STAT_C0, 0);
    assert_eq!(cpu.fpu.top(), 6);
}

#[test]
fn test_d8_fcomp_st0_st1() {
    let mut cpu = fresh_cpu();
    let mut mb = Motherboard::new(0x40000, model::CpuModel::default().cpu_hz_nz());
    cpu.fpu
        .push(F80::from_parts(false, 16384, 1u64 << 63))
        .unwrap();
    cpu.fpu.push(F80::one(false)).unwrap();

    let top_before = cpu.fpu.top();
    mb.write_mem_u8(0, 0xD9);
    execute_esc(&mut cpu, &mut mb, 0xD8);
    assert!(!cpu.halted);
    assert_eq!(cpu.fpu.status & crate::fpu::state::STAT_C3, 0);
    assert_eq!(cpu.fpu.status & crate::fpu::state::STAT_C2, 0);
    assert_eq!(cpu.fpu.status & crate::fpu::state::STAT_C1, 0);
    assert_ne!(cpu.fpu.status & crate::fpu::state::STAT_C0, 0);
    assert_eq!(cpu.fpu.top(), (top_before + 1) & 7);
}

#[test]
fn test_d8_fsub_st0_st1() {
    let mut cpu = fresh_cpu();
    let mut mb = Motherboard::new(0x40000, model::CpuModel::default().cpu_hz_nz());
    cpu.fpu.push(F80::one(false)).unwrap();
    cpu.fpu
        .push(F80::from_parts(false, 16384, 0xC000_0000_0000_0000))
        .unwrap();

    mb.write_mem_u8(0, 0xE1);
    execute_esc(&mut cpu, &mut mb, 0xD8);
    assert!(!cpu.halted);
    let result = cpu.fpu.st(0);
    assert_eq!(result.biased_exp(), 16384);
    assert_eq!(result.mant, 1u64 << 63);
}

#[test]
fn test_d8_fdiv_st0_st1() {
    let mut cpu = fresh_cpu();
    let mut mb = Motherboard::new(0x40000, model::CpuModel::default().cpu_hz_nz());
    cpu.fpu
        .push(F80::from_parts(false, 16384, 1u64 << 63))
        .unwrap();
    cpu.fpu
        .push(F80::from_parts(false, 16385, 1u64 << 63))
        .unwrap();

    mb.write_mem_u8(0, 0xF1);
    execute_esc(&mut cpu, &mut mb, 0xD8);
    assert!(!cpu.halted);
    let result = cpu.fpu.st(0);
    assert_eq!(result.biased_exp(), 16384);
    assert_eq!(result.mant, 1u64 << 63);
}

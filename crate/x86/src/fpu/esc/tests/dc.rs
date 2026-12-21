// Ver: 4 File: crate/x86/src/fpu/esc/tests/dc.rs

use super::super::*;
use super::fresh_cpu;
use crate::fpu::F80;
use crate::model;
use bus::Motherboard;

#[test]
fn test_dc_fadd_st1_st0() {
    let mut cpu = fresh_cpu();
    let mut mb = Motherboard::new(0x40000, model::CpuModel::default().cpu_hz_nz());
    cpu.fpu
        .push(F80::from_parts(false, 16384, 1u64 << 63))
        .unwrap();
    cpu.fpu.push(F80::one(false)).unwrap();

    mb.write_mem_u8(0, 0xC1);
    execute_esc(&mut cpu, &mut mb, 0xDC);
    assert!(!cpu.halted);

    let st0 = cpu.fpu.st(0);
    let st1 = cpu.fpu.st(1);
    assert_eq!(st0.biased_exp(), 16383);
    assert_eq!(st0.mant, 1u64 << 63);
    assert_eq!(st1.biased_exp(), 16384);
    assert_eq!(st1.mant, 0xC000_0000_0000_0000);
}

#[test]
fn test_dc_fadd_m64() {
    let mut cpu = fresh_cpu();
    let mut mb = Motherboard::new(0x40000, model::CpuModel::default().cpu_hz_nz());
    cpu.registers.set_bx(0);
    cpu.registers.set_si(0);

    cpu.fpu.push(F80::one(false)).unwrap();

    mb.write_mem_u32(0x10, 0x0000_0000);
    mb.write_mem_u32(0x14, 0x4000_0000);
    mb.write_mem_u8(0, 0x40);
    mb.write_mem_u8(1, 0x10);

    execute_esc(&mut cpu, &mut mb, 0xDC);
    assert!(!cpu.halted);
    let result = cpu.fpu.st(0);
    assert_eq!(result.biased_exp(), 16384);
    assert_eq!(result.mant, 0xC000_0000_0000_0000);
}

#[test]
fn test_dc_fcom_st0_st1() {
    let mut cpu = fresh_cpu();
    let mut mb = Motherboard::new(0x40000, model::CpuModel::default().cpu_hz_nz());
    cpu.fpu
        .push(F80::from_parts(false, 16384, 1u64 << 63))
        .unwrap();
    cpu.fpu.push(F80::one(false)).unwrap();

    mb.write_mem_u8(0, 0xD1);
    execute_esc(&mut cpu, &mut mb, 0xDC);
    assert!(!cpu.halted);

    assert_eq!(cpu.fpu.status & crate::fpu::state::STAT_C3, 0);
    assert_eq!(cpu.fpu.status & crate::fpu::state::STAT_C2, 0);
    assert_eq!(cpu.fpu.status & crate::fpu::state::STAT_C1, 0);
    assert_ne!(cpu.fpu.status & crate::fpu::state::STAT_C0, 0);

    assert_eq!(cpu.fpu.top(), 6);
}

#[test]
fn test_dc_fsub_st1_st0() {
    let mut cpu = fresh_cpu();
    let mut mb = Motherboard::new(0x40000, model::CpuModel::default().cpu_hz_nz());
    cpu.fpu
        .push(F80::from_parts(false, 16384, 0xC000_0000_0000_0000))
        .unwrap();
    cpu.fpu.push(F80::one(false)).unwrap();
    mb.write_mem_u8(0, 0xE9);
    execute_esc(&mut cpu, &mut mb, 0xDC);
    assert!(!cpu.halted);
    let st1 = cpu.fpu.st(1);
    assert!(!st1.sign(), "FSUB: 3.0 - 1.0 должен быть положительным");
    assert_eq!(st1.biased_exp(), 16384);
    assert_eq!(st1.mant, 1u64 << 63);
}

#[test]
fn test_dc_fdiv_st1_st0() {
    let mut cpu = fresh_cpu();
    let mut mb = Motherboard::new(0x40000, model::CpuModel::default().cpu_hz_nz());
    cpu.fpu
        .push(F80::from_parts(false, 16385, 1u64 << 63))
        .unwrap();
    cpu.fpu
        .push(F80::from_parts(false, 16384, 1u64 << 63))
        .unwrap();
    mb.write_mem_u8(0, 0xF9);
    execute_esc(&mut cpu, &mut mb, 0xDC);
    assert!(!cpu.halted);
    let st1 = cpu.fpu.st(1);
    assert!(!st1.sign(), "FDIV: 4.0 / 2.0 должен быть положительным");
    assert_eq!(st1.biased_exp(), 16384);
    assert_eq!(st1.mant, 1u64 << 63);
}

#[test]
fn test_dc_fsubr_st1_st0() {
    let mut cpu = fresh_cpu();
    let mut mb = Motherboard::new(0x40000, model::CpuModel::default().cpu_hz_nz());
    cpu.fpu
        .push(F80::from_parts(false, 16384, 0xC000_0000_0000_0000))
        .unwrap();
    cpu.fpu.push(F80::one(false)).unwrap();
    mb.write_mem_u8(0, 0xE1);
    execute_esc(&mut cpu, &mut mb, 0xDC);
    assert!(!cpu.halted);
    let st1 = cpu.fpu.st(1);
    assert!(st1.sign(), "FSUBR: 1.0 - 3.0 должен быть отрицательным");
    assert_eq!(st1.biased_exp(), 16384);
    assert_eq!(st1.mant, 1u64 << 63);
}

#[test]
fn test_dc_fdivr_st1_st0() {
    let mut cpu = fresh_cpu();
    let mut mb = Motherboard::new(0x40000, model::CpuModel::default().cpu_hz_nz());
    cpu.fpu
        .push(F80::from_parts(false, 16385, 1u64 << 63))
        .unwrap();
    cpu.fpu
        .push(F80::from_parts(false, 16384, 1u64 << 63))
        .unwrap();
    mb.write_mem_u8(0, 0xF1);
    execute_esc(&mut cpu, &mut mb, 0xDC);
    assert!(!cpu.halted);
    let st1 = cpu.fpu.st(1);
    assert!(!st1.sign(), "FDIVR: 2.0 / 4.0 должен быть положительным");
    assert_eq!(st1.biased_exp(), 16382);
    assert_eq!(st1.mant, 1u64 << 63);
}

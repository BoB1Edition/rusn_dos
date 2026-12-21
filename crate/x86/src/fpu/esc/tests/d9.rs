// Ver: 4 File: crate/x86/src/fpu/esc/tests/d9.rs

use super::super::*;
use super::fresh_cpu;
use crate::fpu::F80;
use crate::model;
use bus::Motherboard;

#[test]
fn test_d9_fld_m32() {
    let mut cpu = fresh_cpu();
    let mut mb = Motherboard::new(0x40000, model::CpuModel::default().cpu_hz_nz());
    cpu.registers.set_bx(0);
    cpu.registers.set_si(0);
    mb.write_mem_u32(0x10, 0x4000_0000);
    mb.write_mem_u8(0, 0x40);
    mb.write_mem_u8(1, 0x10);
    execute_esc(&mut cpu, &mut mb, 0xD9);
    assert!(!cpu.halted);
    assert_eq!(cpu.fpu.st(0).biased_exp(), 16384);
    assert_eq!(cpu.fpu.st(0).mant, 1u64 << 63);
}

#[test]
fn test_d9_fld_st1() {
    let mut cpu = fresh_cpu();
    let mut mb = Motherboard::new(0x40000, model::CpuModel::default().cpu_hz_nz());
    cpu.fpu
        .push(F80::from_parts(false, 16384, 1u64 << 63))
        .unwrap();
    let top_before = cpu.fpu.top();
    mb.write_mem_u8(0, 0xC0);
    execute_esc(&mut cpu, &mut mb, 0xD9);
    assert!(!cpu.halted);
    assert_eq!(cpu.fpu.top(), (top_before + 7) & 7);
    assert_eq!(cpu.fpu.st(0), F80::from_parts(false, 16384, 1u64 << 63));
    assert_eq!(cpu.fpu.st(1), F80::from_parts(false, 16384, 1u64 << 63));
}

#[test]
fn test_d9_fxch_st1() {
    let mut cpu = fresh_cpu();
    let mut mb = Motherboard::new(0x40000, model::CpuModel::default().cpu_hz_nz());
    cpu.fpu
        .push(F80::from_parts(false, 16384, 1u64 << 63))
        .unwrap();
    cpu.fpu.push(F80::one(false)).unwrap();
    mb.write_mem_u8(0, 0xC9);
    execute_esc(&mut cpu, &mut mb, 0xD9);
    assert!(!cpu.halted);
    assert_eq!(cpu.fpu.st(0), F80::from_parts(false, 16384, 1u64 << 63));
    assert_eq!(cpu.fpu.st(1), F80::one(false));
}

#[test]
fn test_d9_fchs() {
    let mut cpu = fresh_cpu();
    let mut mb = Motherboard::new(0x40000, model::CpuModel::default().cpu_hz_nz());
    cpu.fpu.push(F80::one(false)).unwrap();
    mb.write_mem_u8(0, 0xE0);
    execute_esc(&mut cpu, &mut mb, 0xD9);
    assert!(!cpu.halted);
    assert_eq!(cpu.fpu.st(0), F80::one(true));
}

#[test]
fn test_d9_fabs() {
    let mut cpu = fresh_cpu();
    let mut mb = Motherboard::new(0x40000, model::CpuModel::default().cpu_hz_nz());
    cpu.fpu.push(F80::one(true)).unwrap();
    mb.write_mem_u8(0, 0xE1);
    execute_esc(&mut cpu, &mut mb, 0xD9);
    assert!(!cpu.halted);
    assert_eq!(cpu.fpu.st(0), F80::one(false));
}

#[test]
fn test_d9_fld1() {
    let mut cpu = fresh_cpu();
    let mut mb = Motherboard::new(0x40000, model::CpuModel::default().cpu_hz_nz());
    mb.write_mem_u8(0, 0xE8);
    execute_esc(&mut cpu, &mut mb, 0xD9);
    assert!(!cpu.halted);
    assert_eq!(cpu.fpu.st(0), F80::one(false));
}

#[test]
fn test_d9_fldz() {
    let mut cpu = fresh_cpu();
    let mut mb = Motherboard::new(0x40000, model::CpuModel::default().cpu_hz_nz());
    mb.write_mem_u8(0, 0xEE);
    execute_esc(&mut cpu, &mut mb, 0xD9);
    assert!(!cpu.halted);
    assert_eq!(cpu.fpu.st(0).classify(), crate::fpu::f80::F80Class::Zero);
}

#[test]
fn test_d9_fldpi() {
    let mut cpu = fresh_cpu();
    let mut mb = Motherboard::new(0x40000, model::CpuModel::default().cpu_hz_nz());
    mb.write_mem_u8(0, 0xEB);
    execute_esc(&mut cpu, &mut mb, 0xD9);
    assert!(!cpu.halted);
    assert_eq!(cpu.fpu.st(0).biased_exp(), 0x4000);
    assert_eq!(cpu.fpu.st(0).mant, 0xC90F_DAA2_2168_C235);
}

#[test]
fn test_d9_fsqrt() {
    let mut cpu = fresh_cpu();
    let mut mb = Motherboard::new(0x40000, model::CpuModel::default().cpu_hz_nz());
    cpu.fpu
        .push(F80::from_parts(false, 16385, 1u64 << 63))
        .unwrap();
    mb.write_mem_u8(0, 0xFA);
    execute_esc(&mut cpu, &mut mb, 0xD9);
    assert!(!cpu.halted);
    assert_eq!(cpu.fpu.st(0).biased_exp(), 16384);
    assert_eq!(cpu.fpu.st(0).mant, 1u64 << 63);
}

#[test]
fn test_d9_frndint() {
    let mut cpu = fresh_cpu();
    let mut mb = Motherboard::new(0x40000, model::CpuModel::default().cpu_hz_nz());
    cpu.fpu.push(F80::one(false)).unwrap();
    cpu.fpu.pop().unwrap();
    cpu.fpu
        .push(F80::from_parts(false, 16384, 0xA000_0000_0000_0000))
        .unwrap();
    mb.write_mem_u8(0, 0xFC);
    execute_esc(&mut cpu, &mut mb, 0xD9);
    assert!(!cpu.halted);
    assert_eq!(cpu.fpu.st(0).biased_exp(), 16384);
    assert_eq!(cpu.fpu.st(0).mant, 1u64 << 63);
}

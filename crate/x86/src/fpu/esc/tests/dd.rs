// Ver: 4 File: crate/x86/src/fpu/esc/tests/dd.rs

use super::super::*;
use super::fresh_cpu;
use crate::fpu::F80;
use crate::model;
use bus::Motherboard;

#[test]
fn test_fnstsw_m16_memory() {
    let mut cpu = fresh_cpu();
    let mut mb = Motherboard::new(0x40000, model::CpuModel::default().cpu_hz_nz());
    cpu.registers.set_bx(0);
    cpu.registers.set_si(0);
    cpu.fpu.status = 0x0034;
    mb.write_mem_u8(0, 0x78);
    mb.write_mem_u8(1, 0x10);
    execute_esc(&mut cpu, &mut mb, 0xDD);
    assert!(!cpu.halted);
    assert_eq!(mb.read_mem_u16(0x10), 0x0034);
    assert_eq!(cpu.registers.eip(), 2);
}

#[test]
fn test_dd_ffree_st1() {
    let mut cpu = fresh_cpu();
    let mut mb = Motherboard::new(0x40000, model::CpuModel::default().cpu_hz_nz());

    cpu.fpu
        .push(F80::from_parts(false, 16384, 1u64 << 63))
        .unwrap();
    cpu.fpu.push(F80::one(false)).unwrap();

    let top_before = cpu.fpu.top();

    mb.write_mem_u8(0, 0xC1);
    execute_esc(&mut cpu, &mut mb, 0xDD);

    assert!(!cpu.halted);
    assert_eq!(cpu.fpu.top(), top_before);
    assert_eq!(cpu.fpu.st_tag(1), crate::fpu::state::Tag::Empty);
}

#[test]
fn test_dd_fst_st1() {
    let mut cpu = fresh_cpu();
    let mut mb = Motherboard::new(0x40000, model::CpuModel::default().cpu_hz_nz());

    cpu.fpu
        .push(F80::from_parts(false, 16384, 1u64 << 63))
        .unwrap();
    cpu.fpu.push(F80::one(false)).unwrap();

    let top_before = cpu.fpu.top();

    mb.write_mem_u8(0, 0xD1);
    execute_esc(&mut cpu, &mut mb, 0xDD);

    assert!(!cpu.halted);
    assert_eq!(cpu.fpu.top(), top_before);

    assert_eq!(cpu.fpu.st(0), F80::one(false));
    assert_eq!(cpu.fpu.st(1), F80::one(false));
}

#[test]
fn test_dd_fstp_st1() {
    let mut cpu = fresh_cpu();
    let mut mb = Motherboard::new(0x40000, model::CpuModel::default().cpu_hz_nz());

    cpu.fpu
        .push(F80::from_parts(false, 16384, 1u64 << 63))
        .unwrap();
    cpu.fpu.push(F80::one(false)).unwrap();

    let top_before = cpu.fpu.top();

    mb.write_mem_u8(0, 0xD9);
    execute_esc(&mut cpu, &mut mb, 0xDD);

    assert!(!cpu.halted);
    assert_eq!(cpu.fpu.top(), (top_before + 1) & 7);
    assert_eq!(cpu.fpu.st(0), F80::one(false));
}

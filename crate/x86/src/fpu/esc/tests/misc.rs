// Ver: 4 File: crate/x86/src/fpu/esc/tests/misc.rs

use super::super::*;
use super::fresh_cpu;
use crate::fpu::F80;
use crate::fpu::state::CTRL_DEFAULT;
use crate::model;
use bus::Motherboard;

#[test]
fn test_em_blocks_esc() {
    let mut cpu = fresh_cpu();
    let mut mb = Motherboard::new(0x40000, model::CpuModel::default().cpu_hz_nz());
    cpu.cr0 = CR0_EM;
    execute_esc(&mut cpu, &mut mb, 0xD9);
    // WRONG-BEHAVIOR Б234 / F4: должен быть #NM (вектор 7), а не halted.
    assert!(cpu.halted, "CR0.EM must block FPU ESC");
    assert_eq!(cpu.registers.eip(), 0);
    assert_eq!(cpu.fpu.control, CTRL_DEFAULT);
}

#[test]
fn test_ts_blocks_esc_db() {
    let mut cpu = fresh_cpu();
    let mut mb = Motherboard::new(0x40000, model::CpuModel::default().cpu_hz_nz());
    cpu.cr0 = CR0_TS;
    execute_esc(&mut cpu, &mut mb, 0xDB);
    // WRONG-BEHAVIOR Б234 / F4: должен быть #NM, а не halted.
    assert!(cpu.halted, "CR0.TS must block FPU ESC");
    assert_eq!(cpu.registers.eip(), 0);
}

#[test]
fn test_d9_ts_blocks_esc() {
    let mut cpu = fresh_cpu();
    let mut mb = Motherboard::new(0x40000, model::CpuModel::default().cpu_hz_nz());
    cpu.cr0 = CR0_TS;
    mb.write_mem_u8(0, 0xE0);
    execute_esc(&mut cpu, &mut mb, 0xD9);
    // WRONG-BEHAVIOR Б234 / F4: должен быть #NM, а не halted.
    assert!(cpu.halted, "D9 must block on CR0.TS");
    assert_eq!(cpu.registers.eip(), 0, "ModRM не должен читаться");
    assert_eq!(cpu.fpu.control, CTRL_DEFAULT);
}

#[test]
fn test_fldcw_memory() {
    let mut cpu = fresh_cpu();
    let mut mb = Motherboard::new(0x40000, model::CpuModel::default().cpu_hz_nz());
    cpu.registers.set_bx(0);
    cpu.registers.set_si(0);
    mb.write_mem_u16(0x10, 0x1234);
    mb.write_mem_u8(0, 0x68);
    mb.write_mem_u8(1, 0x10);
    execute_esc(&mut cpu, &mut mb, 0xD9);
    assert!(!cpu.halted);
    assert_eq!(cpu.fpu.control, 0x1234);
    assert_eq!(cpu.registers.eip(), 2, "ModRM + disp8");
}

#[test]
fn test_fnstcw_memory() {
    let mut cpu = fresh_cpu();
    let mut mb = Motherboard::new(0x40000, model::CpuModel::default().cpu_hz_nz());
    cpu.registers.set_bx(0);
    cpu.registers.set_si(0);
    cpu.fpu.control = 0xABCD;
    mb.write_mem_u8(0, 0x78);
    mb.write_mem_u8(1, 0x10);
    execute_esc(&mut cpu, &mut mb, 0xD9);
    assert!(!cpu.halted);
    assert_eq!(mb.read_mem_u16(0x10), 0xABCD);
    assert_eq!(cpu.registers.eip(), 2);
}

#[test]
fn test_fninit_db_e3() {
    let mut cpu = fresh_cpu();
    let mut mb = Motherboard::new(0x40000, model::CpuModel::default().cpu_hz_nz());
    cpu.fpu.push(F80::one(false)).unwrap();
    cpu.fpu.status = 0xFFFF;
    cpu.fpu.control = 0;
    mb.write_mem_u8(0, 0xE3);
    execute_esc(&mut cpu, &mut mb, 0xDB);
    assert!(!cpu.halted, "FNINIT должен выполниться");
    assert_eq!(cpu.fpu.status, 0);
    assert_eq!(cpu.fpu.control, CTRL_DEFAULT);
    assert_eq!(cpu.fpu.top(), 0);
    assert_eq!(cpu.registers.eip(), 1);
}

#[test]
fn test_fnstsw_ax_df_e0() {
    use crate::fpu::state::{STAT_C0, STAT_PE};
    let mut cpu = fresh_cpu();
    let mut mb = Motherboard::new(0x40000, model::CpuModel::default().cpu_hz_nz());
    let status = STAT_C0 | STAT_PE | (3u16 << 11);
    cpu.fpu.status = status;
    mb.write_mem_u8(0, 0xE0);
    execute_esc(&mut cpu, &mut mb, 0xDF);
    assert!(!cpu.halted, "FNSTSW AX не должен вызывать halt");
    assert_eq!(cpu.registers.ax(), status);
    assert_eq!(cpu.fpu.status, status);
    assert_eq!(cpu.registers.eip(), 1);
}

// Ver: 6 File: crate/x86/src/instructions/group/f6f7.rs

use crate::cpu::X86Cpu;
use crate::flags;
use crate::modrm::ModRm;
use bus::Machine;

use super::util::{div_checked, idiv_checked, mul_flags, write8, write16, write32};

pub fn group_f6(cpu: &mut X86Cpu, machine: &mut dyn Machine) {
    let modrm = ModRm::from_byte(cpu.fetch_u8(machine));
    let (value, addr) = if modrm.is_register_mode() {
        (cpu.read_reg8(modrm.rm_field), None)
    } else {
        let addr = modrm.resolve_address(cpu, machine, cpu.prefixes.has_address_size);
        (machine.read_mem_u8(addr), Some(addr))
    };
    match modrm.reg_field {
        0 | 1 => {
            let imm = cpu.fetch_u8(machine);
            let result = value & imm;
            cpu.registers.set_flags(flags::compute_logical_flags_u8(
                cpu.registers.flags(),
                result,
            ));
        }
        2 => write8(cpu, machine, modrm, addr, !value),
        3 => {
            let result = 0u8.wrapping_sub(value);
            let cf = value != 0;
            let of = value == 0x80;
            let af = (value & 0x0F) != 0;
            cpu.registers.set_flags(flags::compute_flags_u8(
                cpu.registers.flags(),
                result,
                cf,
                of,
                af,
                false,
            ));
            write8(cpu, machine, modrm, addr, result);
        }
        4 => {
            let r = cpu.registers.al() as u16 * value as u16;
            cpu.registers.set_ax(r);
            mul_flags(cpu, r > 0xFF);
        }
        5 => {
            let r = (cpu.registers.al() as i8 as i16) * (value as i8 as i16);
            cpu.registers.set_ax(r as u16);
            mul_flags(cpu, r as i8 as i16 != r);
        }
        6 => match div_checked(cpu.registers.ax() as u64, value as u64, 0xFF) {
            Some((q, r)) => {
                cpu.registers.set_al(q as u8);
                cpu.registers.set_ah(r as u8);
            }
            None => crate::instructions::system::fault(cpu, machine, 0),
        },
        7 => match idiv_checked(
            cpu.registers.ax() as i16 as i64,
            value as i8 as i64,
            i8::MIN as i64,
            i8::MAX as i64,
        ) {
            Some((q, r)) => {
                cpu.registers.set_al(q as u8);
                cpu.registers.set_ah(r as u8);
            }
            None => crate::instructions::system::fault(cpu, machine, 0),
        },
        _ => unreachable!(),
    }
}

pub fn group_f7(cpu: &mut X86Cpu, machine: &mut dyn Machine) {
    let modrm = ModRm::from_byte(cpu.fetch_u8(machine));
    if cpu.prefixes.has_operand_size {
        group_f7_32(cpu, machine, modrm);
    } else {
        group_f7_16(cpu, machine, modrm);
    }
}

fn group_f7_16(cpu: &mut X86Cpu, machine: &mut dyn Machine, modrm: ModRm) {
    let (value, addr) = if modrm.is_register_mode() {
        (cpu.read_reg16(modrm.rm_field), None)
    } else {
        let addr = modrm.resolve_address(cpu, machine, cpu.prefixes.has_address_size);
        (machine.read_mem_u16(addr), Some(addr))
    };
    match modrm.reg_field {
        0 | 1 => {
            let imm = cpu.fetch_u16(machine);
            let result = value & imm;
            cpu.registers.set_flags(flags::compute_logical_flags_u16(
                cpu.registers.flags(),
                result,
            ));
        }
        2 => write16(cpu, machine, modrm, addr, !value),
        3 => {
            let result = 0u16.wrapping_sub(value);
            let cf = value != 0;
            let of = value == 0x8000;
            let af = (value & 0x0F) != 0;
            cpu.registers.set_flags(flags::compute_flags_u16(
                cpu.registers.flags(),
                result,
                cf,
                of,
                af,
                false,
            ));
            write16(cpu, machine, modrm, addr, result);
        }
        4 => {
            let r = cpu.registers.ax() as u32 * value as u32;
            cpu.registers.set_ax(r as u16);
            cpu.registers.set_dx((r >> 16) as u16);
            mul_flags(cpu, r > 0xFFFF);
        }
        5 => {
            let r = (cpu.registers.ax() as i16 as i32) * (value as i16 as i32);
            cpu.registers.set_ax(r as u16);
            cpu.registers.set_dx((r >> 16) as u16);
            mul_flags(cpu, r as i16 as i32 != r);
        }
        6 => {
            let dividend = (((cpu.registers.dx() as u32) << 16) | cpu.registers.ax() as u32) as u64;
            match div_checked(dividend, value as u64, 0xFFFF) {
                Some((q, r)) => {
                    cpu.registers.set_ax(q as u16);
                    cpu.registers.set_dx(r as u16);
                }
                None => crate::instructions::system::fault(cpu, machine, 0),
            }
        }
        7 => {
            let dividend =
                (((cpu.registers.dx() as u32) << 16) | cpu.registers.ax() as u32) as i32 as i64;
            match idiv_checked(
                dividend,
                value as i16 as i64,
                i16::MIN as i64,
                i16::MAX as i64,
            ) {
                Some((q, r)) => {
                    cpu.registers.set_ax(q as u16);
                    cpu.registers.set_dx(r as u16);
                }
                None => crate::instructions::system::fault(cpu, machine, 0),
            }
        }
        _ => unreachable!(),
    }
}

fn group_f7_32(cpu: &mut X86Cpu, machine: &mut dyn Machine, modrm: ModRm) {
    let (value, addr) = if modrm.is_register_mode() {
        (cpu.read_reg32(modrm.rm_field), None)
    } else {
        let addr = modrm.resolve_address(cpu, machine, cpu.prefixes.has_address_size);
        (machine.read_mem_u32(addr), Some(addr))
    };
    match modrm.reg_field {
        0 | 1 => {
            let imm = cpu.fetch_u32(machine);
            let result = value & imm;
            cpu.registers.set_flags(flags::compute_logical_flags_u32(
                cpu.registers.flags(),
                result,
            ));
        }
        2 => write32(cpu, machine, modrm, addr, !value),
        3 => {
            let result = 0u32.wrapping_sub(value);
            let cf = value != 0;
            let of = value == 0x8000_0000;
            let af = (value & 0x0F) != 0;
            cpu.registers.set_flags(flags::compute_flags_u32(
                cpu.registers.flags(),
                result,
                cf,
                of,
                af,
                false,
            ));
            write32(cpu, machine, modrm, addr, result);
        }
        4 => {
            let r = cpu.registers.eax() as u64 * value as u64;
            cpu.registers.set_eax(r as u32);
            cpu.registers.set_edx((r >> 32) as u32);
            mul_flags(cpu, r > 0xFFFF_FFFF);
        }
        5 => {
            let r = (cpu.registers.eax() as i32 as i64) * (value as i32 as i64);
            cpu.registers.set_eax(r as u32);
            cpu.registers.set_edx((r >> 32) as u32);
            mul_flags(cpu, r as i32 as i64 != r);
        }
        6 => {
            let dividend = ((cpu.registers.edx() as u64) << 32) | cpu.registers.eax() as u64;
            match div_checked(dividend, value as u64, 0xFFFF_FFFF) {
                Some((q, r)) => {
                    cpu.registers.set_eax(q as u32);
                    cpu.registers.set_edx(r as u32);
                }
                None => crate::instructions::system::fault(cpu, machine, 0),
            }
        }
        7 => {
            let dividend =
                (((cpu.registers.edx() as u64) << 32) | cpu.registers.eax() as u64) as i64;
            match idiv_checked(
                dividend,
                value as i32 as i64,
                i32::MIN as i64,
                i32::MAX as i64,
            ) {
                Some((q, r)) => {
                    cpu.registers.set_eax(q as u32);
                    cpu.registers.set_edx(r as u32);
                }
                None => crate::instructions::system::fault(cpu, machine, 0),
            }
        }
        _ => unreachable!(),
    }
}

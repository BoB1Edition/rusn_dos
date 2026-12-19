// Ver: 6 File: crate/x86/src/instructions/group/ff.rs

use crate::cpu::X86Cpu;
use crate::flags;
use crate::instructions::stack;
use crate::modrm::ModRm;
use bus::Machine;

use super::util::{read16, read32, write8, write16, write32};

pub fn group_fe(cpu: &mut X86Cpu, machine: &mut dyn Machine) {
    let modrm = ModRm::from_byte(cpu.fetch_u8(machine));
    let (value, addr) = if modrm.is_register_mode() {
        (cpu.read_reg8(modrm.rm_field), None)
    } else {
        let addr = modrm.resolve_address(cpu, machine, cpu.prefixes.has_address_size);
        (machine.read_mem_u8(addr), Some(addr))
    };
    let old_cf = cpu.registers.flags() & flags::CF;
    match modrm.reg_field {
        0 => {
            let result = value.wrapping_add(1);
            let of = value == 0x7F;
            let af = (value & 0x0F) == 0x0F;
            let mut f =
                flags::compute_flags_u8(cpu.registers.flags(), result, false, of, af, false);
            f = (f & !flags::CF) | old_cf;
            cpu.registers.set_flags(f);
            write8(cpu, machine, modrm, addr, result);
        }
        1 => {
            let result = value.wrapping_sub(1);
            let of = value == 0x80;
            let af = (value & 0x0F) == 0;
            let mut f =
                flags::compute_flags_u8(cpu.registers.flags(), result, false, of, af, false);
            f = (f & !flags::CF) | old_cf;
            cpu.registers.set_flags(f);
            write8(cpu, machine, modrm, addr, result);
        }
        _ => {
            log::error!("FE /{} undefined", modrm.reg_field);
            cpu.halted = true;
        }
    }
}

pub fn group_ff(cpu: &mut X86Cpu, machine: &mut dyn Machine) {
    let modrm = ModRm::from_byte(cpu.fetch_u8(machine));
    match modrm.reg_field {
        0 | 1 => incdec_wide(cpu, machine, modrm, modrm.reg_field == 0),
        2 => call_near(cpu, machine, modrm),
        3 => call_far(cpu, machine, modrm),
        4 => jmp_near(cpu, machine, modrm),
        5 => jmp_far(cpu, machine, modrm),
        6 => push_rm(cpu, machine, modrm),
        _ => {
            log::error!("FF /7 undefined");
            cpu.halted = true;
        }
    }
}

fn incdec_wide(cpu: &mut X86Cpu, machine: &mut dyn Machine, modrm: ModRm, inc: bool) {
    let old_cf = cpu.registers.flags() & flags::CF;
    if cpu.prefixes.has_operand_size {
        let (value, addr) = read32(cpu, machine, modrm);
        let result = if inc {
            value.wrapping_add(1)
        } else {
            value.wrapping_sub(1)
        };
        let of = if inc {
            value == 0x7FFF_FFFF
        } else {
            value == 0x8000_0000
        };
        let af = if inc {
            (value & 0x0F) == 0x0F
        } else {
            (value & 0x0F) == 0
        };
        let mut f = flags::compute_flags_u32(cpu.registers.flags(), result, false, of, af, false);
        f = (f & !flags::CF) | old_cf;
        cpu.registers.set_flags(f);
        write32(cpu, machine, modrm, addr, result);
    } else {
        let (value, addr) = read16(cpu, machine, modrm);
        let result = if inc {
            value.wrapping_add(1)
        } else {
            value.wrapping_sub(1)
        };
        let of = if inc {
            value == 0x7FFF
        } else {
            value == 0x8000
        };
        let af = if inc {
            (value & 0x0F) == 0x0F
        } else {
            (value & 0x0F) == 0
        };
        let mut f = flags::compute_flags_u16(cpu.registers.flags(), result, false, of, af, false);
        f = (f & !flags::CF) | old_cf;
        cpu.registers.set_flags(f);
        write16(cpu, machine, modrm, addr, result);
    }
}

fn call_near(cpu: &mut X86Cpu, machine: &mut dyn Machine, modrm: ModRm) {
    if cpu.prefixes.has_operand_size {
        let (target, _) = read32(cpu, machine, modrm);
        let ret = cpu.registers.eip();
        stack::push32(cpu, machine, ret);
        cpu.registers.set_eip(target);
    } else {
        let (target, _) = read16(cpu, machine, modrm);
        let ret = cpu.registers.ip();
        stack::push16(cpu, machine, ret);
        cpu.registers.set_ip(target);
    }
}

fn call_far(cpu: &mut X86Cpu, machine: &mut dyn Machine, modrm: ModRm) {
    if modrm.is_register_mode() {
        cpu.halted = true;
        return;
    }
    let addr = modrm.resolve_address(cpu, machine, cpu.prefixes.has_address_size);

    if cpu.prefixes.has_operand_size {
        // 32-битный режим: читаем 32-битный EIP и 16-битный CS из памяти
        let eip = machine.read_mem_u32(addr);
        let cs = machine.read_mem_u16(addr.wrapping_add(4));
        let ret_cs = cpu.registers.cs();
        let ret_eip = cpu.registers.eip();

        stack::push16(cpu, machine, ret_cs);
        stack::push32(cpu, machine, ret_eip);

        cpu.registers.set_cs(cs);
        cpu.registers.set_eip(eip);
    } else {
        // 16-битный режим
        let ip = machine.read_mem_u16(addr);
        let cs = machine.read_mem_u16(addr.wrapping_add(2));
        let ret_cs = cpu.registers.cs();
        let ret_ip = cpu.registers.ip();

        stack::push16(cpu, machine, ret_cs);
        stack::push16(cpu, machine, ret_ip);

        cpu.registers.set_cs(cs);
        cpu.registers.set_ip(ip);
    }
}

fn jmp_near(cpu: &mut X86Cpu, machine: &mut dyn Machine, modrm: ModRm) {
    if cpu.prefixes.has_operand_size {
        let (target, _) = read32(cpu, machine, modrm);
        cpu.registers.set_eip(target);
    } else {
        let (target, _) = read16(cpu, machine, modrm);
        cpu.registers.set_ip(target);
    }
}

fn jmp_far(cpu: &mut X86Cpu, machine: &mut dyn Machine, modrm: ModRm) {
    if modrm.is_register_mode() {
        cpu.halted = true;
        return;
    }
    let addr = modrm.resolve_address(cpu, machine, cpu.prefixes.has_address_size);

    if cpu.prefixes.has_operand_size {
        // 32-битный режим
        let eip = machine.read_mem_u32(addr);
        let cs = machine.read_mem_u16(addr.wrapping_add(4));
        cpu.registers.set_eip(eip);
        cpu.registers.set_cs(cs);
    } else {
        // 16-битный режим
        let ip = machine.read_mem_u16(addr);
        let cs = machine.read_mem_u16(addr.wrapping_add(2));
        cpu.registers.set_ip(ip);
        cpu.registers.set_cs(cs);
    }
}

fn push_rm(cpu: &mut X86Cpu, machine: &mut dyn Machine, modrm: ModRm) {
    if cpu.prefixes.has_operand_size {
        let (value, _) = read32(cpu, machine, modrm);
        stack::push32(cpu, machine, value);
    } else {
        let (value, _) = read16(cpu, machine, modrm);
        stack::push16(cpu, machine, value);
    }
}

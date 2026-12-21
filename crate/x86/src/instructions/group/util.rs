// Ver: 6 File: crate/x86/src/instructions/group/util.rs

use crate::cpu::X86Cpu;
use crate::flags;
use crate::modrm::ModRm;
use bus::Machine;

pub(super) fn mul_flags(cpu: &mut X86Cpu, overflow: bool) {
    let mut f = cpu.registers.flags();
    if overflow {
        f |= flags::CF | flags::OF;
    } else {
        f &= !(flags::CF | flags::OF);
    }
    cpu.registers.set_flags(f);
}

pub(super) fn write8(cpu: &mut X86Cpu, machine: &mut dyn Machine, modrm: ModRm, addr: Option<u32>, v: u8) {
    if let Some(addr) = addr {
        machine.write_mem_u8(addr, v);
    } else {
        cpu.write_reg8(modrm.rm_field, v);
    }
}
pub(super) fn write16(
    cpu: &mut X86Cpu,
    machine: &mut dyn Machine,
    modrm: ModRm,
    addr: Option<u32>,
    v: u16,
) {
    if let Some(addr) = addr {
        machine.write_mem_u16(addr, v);
    } else {
        cpu.write_reg16(modrm.rm_field, v);
    }
}
pub(super) fn write32(
    cpu: &mut X86Cpu,
    machine: &mut dyn Machine,
    modrm: ModRm,
    addr: Option<u32>,
    v: u32,
) {
    if let Some(addr) = addr {
        machine.write_mem_u32(addr, v);
    } else {
        cpu.write_reg32(modrm.rm_field, v);
    }
}
pub(super) fn read16(cpu: &mut X86Cpu, machine: &mut dyn Machine, modrm: ModRm) -> (u16, Option<u32>) {
    if modrm.is_register_mode() {
        (cpu.read_reg16(modrm.rm_field), None)
    } else {
        let addr = modrm.resolve_address(cpu, machine, cpu.prefixes.has_address_size);
        (machine.read_mem_u16(addr), Some(addr))
    }
}
pub(super) fn read32(cpu: &mut X86Cpu, machine: &mut dyn Machine, modrm: ModRm) -> (u32, Option<u32>) {
    if modrm.is_register_mode() {
        (cpu.read_reg32(modrm.rm_field), None)
    } else {
        let addr = modrm.resolve_address(cpu, machine, cpu.prefixes.has_address_size);
        (machine.read_mem_u32(addr), Some(addr))
    }
}

#[inline]
pub(super) fn idiv_checked(dividend: i64, divisor: i64, q_min: i64, q_max: i64) -> Option<(i64, i64)> {
    let q = dividend.checked_div(divisor)?;
    let r = dividend.checked_rem(divisor)?;
    if q < q_min || q > q_max {
        return None;
    }
    Some((q, r))
}

#[inline]
pub(super) fn div_checked(dividend: u64, divisor: u64, q_max: u64) -> Option<(u64, u64)> {
    let q = dividend.checked_div(divisor)?;
    if q > q_max {
        return None;
    }
    Some((q, dividend % divisor))
}

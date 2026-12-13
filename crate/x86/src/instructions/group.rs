// Ver: 6 File: ./crate/x86/src/instructions/group.rs
use crate::cpu::X86Cpu;
use crate::flags;
use crate::instructions::stack;
use crate::modrm::ModRm;
use bus::Machine;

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

fn mul_flags(cpu: &mut X86Cpu, overflow: bool) {
    let mut f = cpu.registers.flags();
    if overflow {
        f |= flags::CF | flags::OF;
    } else {
        f &= !(flags::CF | flags::OF);
    }
    cpu.registers.set_flags(f);
}

fn write8(cpu: &mut X86Cpu, machine: &mut dyn Machine, modrm: ModRm, addr: Option<u32>, v: u8) {
    if let Some(addr) = addr {
        machine.write_mem_u8(addr, v);
    } else {
        cpu.write_reg8(modrm.rm_field, v);
    }
}
fn write16(cpu: &mut X86Cpu, machine: &mut dyn Machine, modrm: ModRm, addr: Option<u32>, v: u16) {
    if let Some(addr) = addr {
        machine.write_mem_u16(addr, v);
    } else {
        cpu.write_reg16(modrm.rm_field, v);
    }
}
fn write32(cpu: &mut X86Cpu, machine: &mut dyn Machine, modrm: ModRm, addr: Option<u32>, v: u32) {
    if let Some(addr) = addr {
        machine.write_mem_u32(addr, v);
    } else {
        cpu.write_reg32(modrm.rm_field, v);
    }
}
fn read16(cpu: &mut X86Cpu, machine: &mut dyn Machine, modrm: ModRm) -> (u16, Option<u32>) {
    if modrm.is_register_mode() {
        (cpu.read_reg16(modrm.rm_field), None)
    } else {
        let addr = modrm.resolve_address(cpu, machine, cpu.prefixes.has_address_size);
        (machine.read_mem_u16(addr), Some(addr))
    }
}
fn read32(cpu: &mut X86Cpu, machine: &mut dyn Machine, modrm: ModRm) -> (u32, Option<u32>) {
    if modrm.is_register_mode() {
        (cpu.read_reg32(modrm.rm_field), None)
    } else {
        let addr = modrm.resolve_address(cpu, machine, cpu.prefixes.has_address_size);
        (machine.read_mem_u32(addr), Some(addr))
    }
}

#[inline]
fn idiv_checked(dividend: i64, divisor: i64, q_min: i64, q_max: i64) -> Option<(i64, i64)> {
    let q = dividend.checked_div(divisor)?;
    let r = dividend.checked_rem(divisor)?;
    if q < q_min || q > q_max {
        return None;
    }
    Some((q, r))
}

#[inline]
fn div_checked(dividend: u64, divisor: u64, q_max: u64) -> Option<(u64, u64)> {
    let q = dividend.checked_div(divisor)?;
    if q > q_max {
        return None;
    }
    Some((q, dividend % divisor))
}

#[cfg(test)]
mod tests {
    use crate::model;

use super::*;
    use bus::{Cpu, Motherboard};

    // Код кладём по физическому 0x1000 (CS=0100:0000).
    // НЕ по адресу 0 — там IVT, иначе тест сам затирает свой вектор.
    const CODE_SEG: u16 = 0x0100;
    const CODE_PHYS: u32 = (CODE_SEG as u32) << 4; // 0x1000
    const DE_CS: u16 = 0xF000;
    const DE_IP: u16 = 0x0200;

    fn setup() -> (X86Cpu, Motherboard) {
        let mut cpu = X86Cpu::new();
        let mut mb = Motherboard::new(0x40000, model::CpuModel::default().cpu_hz_nz());
        cpu.registers.set_cs(CODE_SEG);
        cpu.registers.set_ip(0);
        cpu.registers.set_ss(0x1000); // стек: 0x10000..0x10FFE, код не задевает
        cpu.registers.set_sp(0x1000);
        mb.write_mem_u16(0x0000, DE_IP);
        mb.write_mem_u16(0x0002, DE_CS);
        (cpu, mb)
    }

    fn emit(mb: &mut Motherboard, bytes: &[u8]) {
        for (i, &b) in bytes.iter().enumerate() {
            mb.write_mem_u8(CODE_PHYS + i as u32, b);
        }
        // страховка от повторения прошлой ошибки
        assert_eq!(mb.read_mem_u16(0x0000), DE_IP, "IVT[0].ip затёрт кодом");
        assert_eq!(mb.read_mem_u16(0x0002), DE_CS, "IVT[0].cs затёрт кодом");
    }

    fn assert_de(cpu: &X86Cpu, sp_before: u16) {
        assert_eq!(cpu.registers.cs(), DE_CS, "#DE: CS из IVT[0]");
        assert_eq!(cpu.registers.ip(), DE_IP, "#DE: IP из IVT[0]");
        assert_eq!(
            cpu.registers.sp(),
            sp_before.wrapping_sub(6),
            "должен быть положен кадр FLAGS/CS/IP"
        );
        assert!(!cpu.halted, "#DE — исключение, а не останов эмулятора");
    }

    // ---------- 8-битная форма (F6 /7) ----------

    #[test]
    fn idiv8_min_div_minus_one_raises_de() {
        let (mut cpu, mut mb) = setup();
        emit(&mut mb, &[0xF6, 0xFB]); // mod=11 reg=7 rm=3 (BL)
        cpu.registers.set_ax(0x8000); // -32768
        cpu.registers.set_bl(0xFF); // -1
        let sp = cpu.registers.sp();
        cpu.step(&mut mb);
        assert_de(&cpu, sp);
    }

    #[test]
    fn idiv8_quotient_out_of_range_raises_de() {
        let (mut cpu, mut mb) = setup();
        emit(&mut mb, &[0xF6, 0xFB]);
        cpu.registers.set_ax(0x0080); // +128
        cpu.registers.set_bl(0x01); // / 1 -> не влезает в i8
        let sp = cpu.registers.sp();
        cpu.step(&mut mb);
        assert_de(&cpu, sp);
    }

    #[test]
    fn idiv8_by_zero_raises_de() {
        let (mut cpu, mut mb) = setup();
        emit(&mut mb, &[0xF6, 0xFB]);
        cpu.registers.set_ax(0x0001);
        cpu.registers.set_bl(0x00);
        let sp = cpu.registers.sp();
        cpu.step(&mut mb);
        assert_de(&cpu, sp);
    }

    // ---------- 16-битная форма (F7 /7) ----------

    #[test]
    fn idiv16_min_div_minus_one_raises_de() {
        let (mut cpu, mut mb) = setup();
        emit(&mut mb, &[0xF7, 0xF9]); // rm=1 (CX)
        cpu.registers.set_dx(0x8000);
        cpu.registers.set_ax(0x0000); // DX:AX = i32::MIN
        cpu.registers.set_cx(0xFFFF); // -1
        let sp = cpu.registers.sp();
        cpu.step(&mut mb);
        assert_de(&cpu, sp);
    }

    #[test]
    fn idiv16_quotient_out_of_range_raises_de() {
        let (mut cpu, mut mb) = setup();
        emit(&mut mb, &[0xF7, 0xF9]);
        cpu.registers.set_dx(0x0000);
        cpu.registers.set_ax(0x8000); // 32768
        cpu.registers.set_cx(0x0001);
        let sp = cpu.registers.sp();
        cpu.step(&mut mb);
        assert_de(&cpu, sp);
    }

    // ---------- 32-битная форма (66 F7 /7) ----------

    #[test]
    fn idiv32_min_div_minus_one_raises_de() {
        let (mut cpu, mut mb) = setup();
        emit(&mut mb, &[0x66, 0xF7, 0xF9]);
        cpu.registers.set_edx(0x8000_0000);
        cpu.registers.set_eax(0x0000_0000);
        cpu.registers.set_ecx(0xFFFF_FFFF);
        let sp = cpu.registers.sp();
        cpu.step(&mut mb);
        assert_de(&cpu, sp);
    }

    // ---------- контроль: корректное деление не попадает под проверки ----------

    #[test]
    fn idiv16_minus_two_div_minus_one_ok() {
        let (mut cpu, mut mb) = setup();
        emit(&mut mb, &[0xF7, 0xF9]);
        cpu.registers.set_dx(0xFFFF);
        cpu.registers.set_ax(0xFFFE); // -2
        cpu.registers.set_cx(0xFFFF); // -1
        cpu.step(&mut mb);
        assert_eq!(cpu.registers.ax(), 2, "частное");
        assert_eq!(cpu.registers.dx(), 0, "остаток");
        assert_eq!(cpu.registers.cs(), CODE_SEG);
        assert_eq!(cpu.registers.ip(), 2);
        assert!(!cpu.halted);
    }

    #[test]
    fn idiv8_minus_hundred_div_seven_ok() {
        let (mut cpu, mut mb) = setup();
        emit(&mut mb, &[0xF6, 0xFB]);
        cpu.registers.set_ax(0xFF9C); // -100
        cpu.registers.set_bl(0x07); // 7
        cpu.step(&mut mb);
        assert_eq!(cpu.registers.al(), 0xF2, "частное -14");
        assert_eq!(cpu.registers.ah(), 0xFE, "остаток -2");
        assert_eq!(cpu.registers.cs(), CODE_SEG);
        assert_eq!(cpu.registers.ip(), 2);
        assert!(!cpu.halted);
    }
    #[test]
    fn div8_by_zero_raises_de() {
        let (mut cpu, mut mb) = setup();
        emit(&mut mb, &[0xF6, 0xF3]); // mod=11 reg=6 rm=3 (BL)
        cpu.registers.set_ax(0x0001);
        cpu.registers.set_bl(0x00);
        let sp = cpu.registers.sp();
        cpu.step(&mut mb);
        assert_de(&cpu, sp);
    }

    #[test]
    fn div16_quotient_out_of_range_raises_de() {
        let (mut cpu, mut mb) = setup();
        emit(&mut mb, &[0xF7, 0xF1]); // reg=6 rm=1 (CX)
        cpu.registers.set_dx(0x0001);
        cpu.registers.set_ax(0x0000); // 65536 / 1 -> не влезает в u16
        cpu.registers.set_cx(0x0001);
        let sp = cpu.registers.sp();
        cpu.step(&mut mb);
        assert_de(&cpu, sp);
    }

    #[test]
    fn div32_ok_and_flags_untouched() {
        let (mut cpu, mut mb) = setup();
        emit(&mut mb, &[0x66, 0xF7, 0xF1]);
        cpu.registers.set_edx(0x0000_0000);
        cpu.registers.set_eax(0x0000_0064); // 100
        cpu.registers.set_ecx(0x0000_0007); // /7
        cpu.step(&mut mb);
        assert_eq!(cpu.registers.eax(), 14);
        assert_eq!(cpu.registers.edx(), 2);
        assert_eq!(cpu.registers.cs(), CODE_SEG);
        assert_eq!(cpu.registers.ip(), 3);
        assert!(!cpu.halted);
    }
    
    #[test]
    fn de_pushes_faulting_instruction_address() {
        let (mut cpu, mut mb) = setup();
        emit(&mut mb, &[0xF7, 0xF9]); // idiv cx
        cpu.registers.set_dx(0x0000);
        cpu.registers.set_ax(0x8000);
        cpu.registers.set_cx(0x0001); // частное не влезает -> #DE
        let ss = cpu.registers.ss();
        cpu.step(&mut mb);
        let frame = (ss as u32) * 16 + cpu.registers.sp() as u32;
        assert_eq!(mb.read_mem_u16(frame), 0x0000, "IP = начало инструкции");
        assert_eq!(mb.read_mem_u16(frame + 2), CODE_SEG, "CS = сегмент инструкции");
    }
}

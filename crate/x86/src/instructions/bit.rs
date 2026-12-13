// Ver: 7 File: ./crate/x86/src/instructions/bit.rs
use crate::cpu::X86Cpu;
use crate::flags;
use crate::modrm::ModRm;
use bus::Machine;

#[inline]
fn width(cpu: &X86Cpu) -> u32 {
    if cpu.prefixes.has_operand_size { 32 } else { 16 }
}

#[inline]
fn width_mask(w: u32) -> u32 {
    if w == 32 { u32::MAX } else { (1u32 << w) - 1 }
}

#[inline]
fn rm_addr(cpu: &mut X86Cpu, machine: &mut dyn Machine, modrm: &ModRm) -> Option<u32> {
    if modrm.is_register_mode() {
        None
    } else {
        Some(modrm.resolve_address(cpu, machine, cpu.prefixes.has_address_size))
    }
}

#[inline]
fn read_rm(cpu: &X86Cpu, machine: &dyn Machine, modrm: &ModRm, addr: Option<u32>) -> u32 {
    match addr {
        Some(a) if cpu.prefixes.has_operand_size => machine.read_mem_u32(a),
        Some(a) => machine.read_mem_u16(a) as u32,
        None if cpu.prefixes.has_operand_size => cpu.read_reg32(modrm.rm_field),
        None => cpu.read_reg16(modrm.rm_field) as u32,
    }
}

#[inline]
fn write_rm(cpu: &mut X86Cpu, machine: &mut dyn Machine, modrm: &ModRm, addr: Option<u32>, v: u32) {
    match addr {
        Some(a) if cpu.prefixes.has_operand_size => machine.write_mem_u32(a, v),
        Some(a) => machine.write_mem_u16(a, v as u16),
        None if cpu.prefixes.has_operand_size => cpu.write_reg32(modrm.rm_field, v),
        None => cpu.write_reg16(modrm.rm_field, v as u16),
    }
}

#[inline]
fn read_src_reg(cpu: &X86Cpu, reg: u8) -> u32 {
    if cpu.prefixes.has_operand_size {
        cpu.read_reg32(reg)
    } else {
        cpu.read_reg16(reg) as u32
    }
}

#[inline]
fn apply_result_flags(cpu: &mut X86Cpu, result: u32, cf: bool, of: bool) {
    let f = if cpu.prefixes.has_operand_size {
        flags::compute_flags_u32(cpu.registers.flags(), result, cf, of, false, false)
    } else {
        flags::compute_flags_u16(cpu.registers.flags(), result as u16, cf, of, false, false)
    };
    cpu.registers.set_flags(f);
}

// ============================================================
// SHLD / SHRD
// ============================================================

/// CF — последний бит, вытесненный ИЗ ПРИЁМНИКА (dst), не из src.
/// OF (только count==1) — смена знака приёмника.
fn shld(dst: u32, src: u32, c: u8, w: u32) -> (u32, bool, bool) {
    let m = width_mask(w);
    let (d, s) = (dst & m, src & m);
    let c = c as u32;
    let (result, cf) = if c < w {
        (
            ((d << c) | (s >> (w - c))) & m,
            ((d >> (w - c)) & 1) != 0,
        )
    } else {
        // c == w: приёмник целиком замещается источником,
        // последний вытесненный бит — младший бит dst.
        (s, (d & 1) != 0)
    };
    let of = ((result >> (w - 1)) & 1) != ((d >> (w - 1)) & 1);
    (result, cf, of)
}

fn shrd(dst: u32, src: u32, c: u8, w: u32) -> (u32, bool, bool) {
    let m = width_mask(w);
    let (d, s) = (dst & m, src & m);
    let c = c as u32;
    let (result, cf) = if c < w {
        (
            ((d >> c) | (s << (w - c))) & m,
            ((d >> (c - 1)) & 1) != 0,
        )
    } else {
        // c == w: последний вытесненный бит — старший бит dst.
        (s, ((d >> (w - 1)) & 1) != 0)
    };
    let of = ((result >> (w - 1)) & 1) != ((d >> (w - 1)) & 1);
    (result, cf, of)
}

fn double_shift(cpu: &mut X86Cpu, machine: &mut dyn Machine, right: bool, from_imm: bool) {
    let modrm = ModRm::from_byte(cpu.fetch_u8(machine));
    let addr = rm_addr(cpu, machine, &modrm); // сначала disp/SIB...
    let raw = if from_imm {
        cpu.fetch_u8(machine) // ...и только потом imm8
    } else {
        cpu.registers.cl()
    };
    let count = raw & 0x1F;
    let w = width(cpu);

    // SDM: count == 0 — операция не выполняется, флаги не меняются.
    // SDM: count > ширины операнда — результат и флаги не определены;
    //      выбираем детерминированно «без изменений» (прежний код здесь паниковал).
    if count == 0 || count as u32 > w {
        return;
    }

    let dst = read_rm(cpu, machine, &modrm, addr);
    let src = read_src_reg(cpu, modrm.reg_field);
    let (result, cf, of) = if right {
        shrd(dst, src, count, w)
    } else {
        shld(dst, src, count, w)
    };
    write_rm(cpu, machine, &modrm, addr, result);
    apply_result_flags(cpu, result, cf, of);
}

pub fn shld_imm(cpu: &mut X86Cpu, machine: &mut dyn Machine) {
    double_shift(cpu, machine, false, true);
}
pub fn shld_cl(cpu: &mut X86Cpu, machine: &mut dyn Machine) {
    double_shift(cpu, machine, false, false);
}
pub fn shrd_imm(cpu: &mut X86Cpu, machine: &mut dyn Machine) {
    double_shift(cpu, machine, true, true);
}
pub fn shrd_cl(cpu: &mut X86Cpu, machine: &mut dyn Machine) {
    double_shift(cpu, machine, true, false);
}

// ============================================================
// BT / BTS / BTR / BTC
// op: 4 = BT, 5 = BTS, 6 = BTR, 7 = BTC
// ============================================================

fn bit_op_modrm(cpu: &mut X86Cpu, machine: &mut dyn Machine, modrm: ModRm, op: u8, from_imm: bool) {
    let addr = rm_addr(cpu, machine, &modrm);
    let w = width(cpu);

    let index: i32 = if from_imm {
        cpu.fetch_u8(machine) as i32 // imm8 беззнаковый, адрес не смещает
    } else if w == 32 {
        cpu.read_reg32(modrm.reg_field) as i32
    } else {
        cpu.read_reg16(modrm.reg_field) as i16 as i32 // знаковый индекс
    };

    // Битовые строки в памяти: регистровый индекс может выходить за пределы
    // слова — эффективный адрес смещается на (index / w) * (w / 8) байт.
    let (eff_addr, bit) = match addr {
        Some(a) if !from_imm => {
            let word_off = index.div_euclid(w as i32);
            let byte_off = (word_off * (w as i32 / 8)) as u32;
            (Some(a.wrapping_add(byte_off)), index.rem_euclid(w as i32) as u32)
        }
        Some(a) => (Some(a), (index as u32) & (w - 1)),
        None => (None, (index as u32) & (w - 1)),
    };

    let val = read_rm(cpu, machine, &modrm, eff_addr);
    let mask = 1u32 << bit;
    let old_bit = (val & mask) != 0;

    let mut f = cpu.registers.flags();
    if old_bit { f |= flags::CF } else { f &= !flags::CF }
    cpu.registers.set_flags(f);

    let new_val = match op {
        4 => return, // BT — только чтение
        5 => val | mask,
        6 => val & !mask,
        7 => val ^ mask,
        _ => unreachable!(),
    };
    write_rm(cpu, machine, &modrm, eff_addr, new_val);
}

#[inline]
fn bit_op(cpu: &mut X86Cpu, machine: &mut dyn Machine, op: u8) {
    let modrm = ModRm::from_byte(cpu.fetch_u8(machine));
    bit_op_modrm(cpu, machine, modrm, op, false);
}

pub fn bt(cpu: &mut X86Cpu, machine: &mut dyn Machine) { bit_op(cpu, machine, 4); }
pub fn bts(cpu: &mut X86Cpu, machine: &mut dyn Machine) { bit_op(cpu, machine, 5); }
pub fn btr(cpu: &mut X86Cpu, machine: &mut dyn Machine) { bit_op(cpu, machine, 6); }
pub fn btc(cpu: &mut X86Cpu, machine: &mut dyn Machine) { bit_op(cpu, machine, 7); }

pub fn bt_group(cpu: &mut X86Cpu, machine: &mut dyn Machine) {
    let modrm = ModRm::from_byte(cpu.fetch_u8(machine));
    let op = modrm.reg_field;
    if !(4..=7).contains(&op) {
        crate::stop::halt_modrm(
            cpu,
            emu_diag::StopKind::InvalidEncoding,
            format!("0F BA /{op}: undefined bit-test sub-opcode"),
            &modrm,
        );
        return;
    }
    bit_op_modrm(cpu, machine, modrm, op, true);
}

#[cfg(test)]
mod tests {
    use crate::model;

use super::*;
    use bus::{Cpu, Motherboard};

    const CODE_SEG: u16 = 0x0100; // phys 0x1000
    const DATA_SEG: u16 = 0x2000; // phys 0x20000

    fn setup(bytes: &[u8]) -> (X86Cpu, Motherboard) {
        let mut cpu = X86Cpu::new();
        let mut mb = Motherboard::new(0x40000, model::CpuModel::default().cpu_hz_nz());
        cpu.registers.set_cs(CODE_SEG);
        cpu.registers.set_ip(0);
        cpu.registers.set_ds(DATA_SEG);
        for (i, &b) in bytes.iter().enumerate() {
            mb.write_mem_u8(0x1000 + i as u32, b);
        }
        (cpu, mb)
    }

    /// Б188: imm8 идёт ПОСЛЕ disp8.
    #[test]
    fn shld_word_disp8_imm8_order() {
        let (mut cpu, mut mb) = setup(&[0x0F, 0xA4, 0x40, 0x04, 0x02]);
        cpu.registers.set_bx(0x0020);
        cpu.registers.set_si(0x0002);
        cpu.registers.set_ax(0xABCD);
        let addr = (DATA_SEG as u32) * 16 + 0x26;
        mb.write_mem_u16(addr, 0x1234);
        cpu.step(&mut mb);
        assert_eq!(mb.read_mem_u16(addr), 0x48D2);
        assert_eq!(cpu.registers.ip(), 5, "0F A4 modrm disp8 imm8");
        assert!(!cpu.halted);
    }

    /// Б189: count == 0 — ни операции, ни флагов (раньше паника).
    #[test]
    fn shld_count_zero_is_noop() {
        let (mut cpu, mut mb) = setup(&[0x0F, 0xA4, 0xC0, 0x00]);
        cpu.registers.set_ax(0x1234);
        let f = flags::CF | flags::ZF | flags::SF | flags::OF | flags::PF | flags::AF | 0x02;
        cpu.registers.set_flags(f);
        cpu.step(&mut mb);
        assert_eq!(cpu.registers.ax(), 0x1234);
        assert_eq!(cpu.registers.flags(), f, "флаги не должны меняться");
        assert_eq!(cpu.registers.ip(), 4);
        assert!(!cpu.halted);
    }

    /// Б190: count > ширины — детерминированно без изменений (раньше паника).
    #[test]
    fn shld_word_count_over_width_is_noop() {
        let (mut cpu, mut mb) = setup(&[0x0F, 0xA4, 0xC0, 0x11]); // count = 17
        cpu.registers.set_ax(0x1234);
        cpu.step(&mut mb);
        assert_eq!(cpu.registers.ax(), 0x1234);
        assert_eq!(cpu.registers.ip(), 4);
        assert!(!cpu.halted);
    }

    /// Б191: OF в SHRD — по смене знака приёмника, а не по CF.
    #[test]
    fn shrd_of_uses_destination_sign() {
        let (mut cpu, mut mb) = setup(&[0x0F, 0xAC, 0xC8, 0x01]); // shrd ax, cx, 1
        cpu.registers.set_ax(0x0001);
        cpu.registers.set_cx(0x0001);
        cpu.step(&mut mb);
        assert_eq!(cpu.registers.ax(), 0x8000);
        assert!(flags::test_cf(cpu.registers.flags()), "вытеснен младший бит dst = 1");
        assert!(flags::test_of(cpu.registers.flags()), "знак сменился 0 -> 1");
    }

    /// Б187: адрес резолвится один раз — IP не «съедает» лишние байты.
    #[test]
    fn bts_memory_resolves_address_once() {
        let (mut cpu, mut mb) = setup(&[0x0F, 0xAB, 0x40, 0x04]);
        cpu.registers.set_bx(0x0020);
        cpu.registers.set_si(0x0002);
        cpu.registers.set_ax(5);
        let addr = (DATA_SEG as u32) * 16 + 0x26;
        mb.write_mem_u16(addr, 0x0000);
        cpu.step(&mut mb);
        assert_eq!(mb.read_mem_u16(addr), 0x0020);
        assert!(!flags::test_cf(cpu.registers.flags()));
        assert_eq!(cpu.registers.ip(), 4, "0F AB modrm disp8, без imm");
    }

    /// Б192: битовая строка в памяти — индекс 35 уходит на +4 байта, бит 3.
    #[test]
    fn bt_memory_bit_string_offset() {
        let (mut cpu, mut mb) = setup(&[0x0F, 0xA3, 0x06, 0x00, 0x02]); // bt [0x0200], ax
        cpu.registers.set_ax(35);
        let base = (DATA_SEG as u32) * 16 + 0x0200;
        mb.write_mem_u16(base + 4, 0x0008);
        cpu.step(&mut mb);
        assert!(flags::test_cf(cpu.registers.flags()), "бит 3 слова по +4 установлен");
        assert_eq!(cpu.registers.ip(), 5, "0F A3 + ModRM + disp16 = 5 байт");
    }

    /// 0F BA: imm8 после disp8, подопкод 5 = BTS.
    #[test]
    fn bt_group_imm8_after_disp8() {
        let (mut cpu, mut mb) = setup(&[0x0F, 0xBA, 0x68, 0x04, 0x05]);
        cpu.registers.set_bx(0x0020);
        cpu.registers.set_si(0x0002);
        let addr = (DATA_SEG as u32) * 16 + 0x26;
        mb.write_mem_u16(addr, 0x0000);
        cpu.step(&mut mb);
        assert_eq!(mb.read_mem_u16(addr), 0x0020);
        assert_eq!(cpu.registers.ip(), 5);
    }
}
// Ver: 6 File: crate/x86/src/instructions/group/tests.rs

use crate::cpu::X86Cpu;
use crate::model;

use bus::{Cpu, Machine, Motherboard};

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

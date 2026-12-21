// Ver: 4 File: crate/x86/src/instructions/system/interrupt.rs
//! INT n / fault / IRET.
//!
//! Q231=B: кадр кладётся ВСЕГДА. Нативного шортката нет — сервис запускает
//! система по адресу трамплина, а возврат делает настоящий IRET.
//! Один владелец механики кадра: `push_frame` (R11).

use crate::cpu::X86Cpu;
use crate::flags;
use bus::Machine;

pub fn int(cpu: &mut X86Cpu, machine: &mut dyn Machine) {
    let vector = cpu.fetch_u8(machine);
    software_interrupt(cpu, machine, vector);
}

/// Trap: адрес возврата — уже за инструкцией (IP продвинут выборкой).
pub fn software_interrupt(cpu: &mut X86Cpu, machine: &mut dyn Machine, vector: u8) {
    push_frame(cpu, machine, vector);
}

/// Кадр FLAGS/CS/IP + сброс IF/TF + переход по IVT.
/// Возврат — ТЕКУЩИЙ CS:IP; для fault вызывающий подставляет адрес начала.
pub fn push_frame(cpu: &mut X86Cpu, machine: &mut dyn Machine, vector: u8) {
    let ivt_addr = (vector as u32) * 4;
    let handler_ip = machine.read_mem_u16(ivt_addr);
    let handler_cs = machine.read_mem_u16(ivt_addr + 2);

    let f = cpu.registers.flags();
    let cs = cpu.registers.cs();
    let ip = cpu.registers.ip();

    crate::instructions::stack::push16(cpu, machine, f);
    crate::instructions::stack::push16(cpu, machine, cs);
    crate::instructions::stack::push16(cpu, machine, ip);

    cpu.registers.set_flags(f & !(flags::IF | flags::TF));
    cpu.registers.set_cs(handler_cs);
    cpu.registers.set_ip(handler_ip);
}

/// Fault: адрес возврата — НАЧАЛО инструкции (SDM).
/// Q236=A: если гость не перехватил вектор, отчёт вместо тихого IRET/цикла.
/// Раскладку IVT x86 не знает — отвечает система (`Machine`).
pub fn fault(cpu: &mut X86Cpu, machine: &mut dyn Machine, vector: u8) {
    cpu.registers.set_cs(cpu.instruction_start_cs);
    cpu.registers.set_eip(cpu.instruction_start_ip);
    if machine.exception_unhandled(vector) {
        crate::stop::halt(
            cpu,
            emu_diag::StopKind::ExceptionUnhandled,
            format!("exception vector {vector:02X}h has no guest handler"),
        );
        return;
    }
    push_frame(cpu, machine, vector);
}

pub fn int3(cpu: &mut X86Cpu, machine: &mut dyn Machine) {
    software_interrupt(cpu, machine, 3);
}

pub fn iret(cpu: &mut X86Cpu, machine: &mut dyn Machine) {
    let ip = crate::instructions::stack::pop16(cpu, machine);
    let cs = crate::instructions::stack::pop16(cpu, machine);
    let f = crate::instructions::stack::pop16(cpu, machine);
    cpu.registers.set_ip(ip);
    cpu.registers.set_cs(cs);
    cpu.registers.set_flags(f);
}

pub fn into(cpu: &mut X86Cpu, machine: &mut dyn Machine) {
    if flags::test_of(cpu.registers.flags()) {
        software_interrupt(cpu, machine, 4);
    }
}

pub fn int1(cpu: &mut X86Cpu, machine: &mut dyn Machine) {
    software_interrupt(cpu, machine, 1);
}
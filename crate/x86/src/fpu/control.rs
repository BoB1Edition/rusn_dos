// Ver: 3 File: crate/x86/src/fpu/control.rs
use bus::Machine;

use crate::cpu::X86Cpu;

pub fn fninit(cpu: &mut X86Cpu) {
    cpu.fpu.finit();
}

pub fn finit(cpu: &mut X86Cpu) {
    cpu.fpu.finit();
}

pub fn fldcw(cpu: &mut X86Cpu, machine: &mut dyn Machine, addr: u32) {
    cpu.fpu.control = machine.read_mem_u16(addr);
}

pub fn fnstcw(cpu: &mut X86Cpu, machine: &mut dyn Machine, addr: u32) {
    machine.write_mem_u16(addr, cpu.fpu.control);
}

pub fn fnstsw_ax(cpu: &mut X86Cpu) {
    cpu.registers.set_ax(cpu.fpu.status);
}

pub fn fnstsw_m16(cpu: &mut X86Cpu, machine: &mut dyn Machine, addr: u32) {
    machine.write_mem_u16(addr, cpu.fpu.status);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{fpu::state::CTRL_DEFAULT, model};
    use bus::Motherboard;

    #[test]
    fn test_fninit_resets() {
        let mut cpu = X86Cpu::new();
        cpu.fpu.status = 0xFFFF;
        cpu.fpu.control = 0;
        fninit(&mut cpu);
        assert_eq!(cpu.fpu.status, 0);
        assert_eq!(cpu.fpu.control, CTRL_DEFAULT);
        assert_eq!(cpu.fpu.top(), 0);
    }

    #[test]
    fn test_fldcw_fnstcw_roundtrip() {
        let mut cpu = X86Cpu::new();
        let mut mb = Motherboard::new(0x40000, model::CpuModel::default().cpu_hz_nz());
        mb.write_mem_u16(0x10, 0x1234);
        // WRONG-BEHAVIOR Б228 / F1: 0x1234 содержит зарезервированный бит 12 (IC);
        // после маскирования CW значение изменится — тест переписать.
        fldcw(&mut cpu, &mut mb, 0x10);
        assert_eq!(cpu.fpu.control, 0x1234);
        fnstcw(&mut cpu, &mut mb, 0x20);
        assert_eq!(mb.read_mem_u16(0x20), 0x1234);
    }

    #[test]
    fn test_fnstsw_ax() {
        let mut cpu = X86Cpu::new();
        cpu.fpu.status = 0xABCD;
        fnstsw_ax(&mut cpu);
        assert_eq!(cpu.registers.ax(), 0xABCD);
    }

    #[test]
    fn test_fnstsw_m16() {
        let mut cpu = X86Cpu::new();
        let mut mb = Motherboard::new(0x40000, model::CpuModel::default().cpu_hz_nz());
        cpu.fpu.status = 0x1234;
        fnstsw_m16(&mut cpu, &mut mb, 0x30);
        assert_eq!(mb.read_mem_u16(0x30), 0x1234);
    }
}
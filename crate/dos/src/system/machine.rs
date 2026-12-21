// Ver: 23 File: crate/dos/src/system/machine.rs

use bus::{Machine, Motherboard};

use crate::ivt;

use super::DosSystem;

pub(super) struct CpuBus<'a> {
    pub(super) mem: &'a mut Motherboard,
}

impl Machine for CpuBus<'_> {
    fn cycles(&self) -> u64 {
        self.mem.cycles()
    }
    fn add_cycles(&mut self, n: u64) {
        self.mem.add_cycles(n);
    }
    fn read_mem_u8(&self, addr: u32) -> u8 {
        self.mem.read_mem_u8(addr)
    }
    fn write_mem_u8(&mut self, addr: u32, val: u8) {
        self.mem.write_mem_u8(addr, val);
    }
    fn in_port(&mut self, port: u16) -> u8 {
        self.mem.in_port(port)
    }
    fn out_port(&mut self, port: u16, val: u8) {
        self.mem.out_port(port, val);
    }
    fn trigger_irq(&mut self, irq_line: u8) {
        self.mem.trigger_irq(irq_line);
    }
    fn is_halted(&self) -> bool {
        self.mem.is_halted()
    }
    fn halt(&mut self) {
        self.mem.halt();
    }

    fn exception_unhandled(&self, vector: u8) -> bool {
        ivt::is_exception(vector) && ivt::is_default(self.mem, vector)
    }
}

impl Machine for DosSystem {
    fn exception_unhandled(&self, vector: u8) -> bool {
        ivt::is_exception(vector) && ivt::is_default(&self.machine, vector)
    }

    fn cycles(&self) -> u64 {
        self.machine.cycles()
    }
    fn add_cycles(&mut self, n: u64) {
        self.machine.add_cycles(n);
    }
    fn read_mem_u8(&self, addr: u32) -> u8 {
        self.machine.read_mem_u8(addr)
    }
    fn write_mem_u8(&mut self, addr: u32, val: u8) {
        self.machine.write_mem_u8(addr, val);
    }
    fn in_port(&mut self, port: u16) -> u8 {
        self.machine.in_port(port)
    }
    fn out_port(&mut self, port: u16, val: u8) {
        self.machine.out_port(port, val);
    }
    fn trigger_irq(&mut self, irq_line: u8) {
        self.machine.trigger_irq(irq_line);
    }
    fn is_halted(&self) -> bool {
        self.cpu.halted
    }
    fn halt(&mut self) {
        self.cpu.mark_stopped();
    }
}

impl DosSystem {
    pub fn is_halted(&self) -> bool {
        self.cpu.halted
    }

    pub fn is_stopped(&self) -> bool {
        self.cpu.is_stopped()
    }
}

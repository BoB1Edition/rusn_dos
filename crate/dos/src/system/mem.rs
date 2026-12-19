// Ver: 23 File: crate/dos/src/system/mem.rs

use bus::Machine;

use super::DosSystem;

impl DosSystem {
    #[inline(always)]
    pub fn get_dta_addr(&self) -> u32 {
        ((self.dta_segment as u32) << 4) + self.dta_offset as u32
    }

    #[inline(always)]
    pub fn phys(segment: u16, offset: u16) -> u32 {
        ((segment as u32) << 4).wrapping_add(offset as u32)
    }

    #[inline(always)]
    pub fn read_u8(&self, segment: u16, offset: u16) -> u8 {
        self.machine.read_mem_u8(Self::phys(segment, offset))
    }

    #[inline(always)]
    pub fn read_u16(&self, segment: u16, offset: u16) -> u16 {
        self.machine.read_mem_u16(Self::phys(segment, offset))
    }

    #[inline(always)]
    pub fn write_u8(&mut self, segment: u16, offset: u16, value: u8) {
        self.machine
            .write_mem_u8(Self::phys(segment, offset), value);
    }

    #[inline(always)]
    pub fn write_u16(&mut self, segment: u16, offset: u16, value: u16) {
        self.machine
            .write_mem_u16(Self::phys(segment, offset), value);
    }

    #[inline(always)]
    pub fn read_phys_u8(&self, addr: u32) -> u8 {
        self.machine.read_mem_u8(addr)
    }

    #[inline(always)]
    pub fn read_phys_u16(&self, addr: u32) -> u16 {
        self.machine.read_mem_u16(addr)
    }

    #[inline(always)]
    pub fn read_phys_u32(&self, addr: u32) -> u32 {
        self.machine.read_mem_u32(addr)
    }

    #[inline(always)]
    pub fn write_phys_u8(&mut self, addr: u32, value: u8) {
        self.machine.write_mem_u8(addr, value);
    }

    #[inline(always)]
    pub fn write_phys_u16(&mut self, addr: u32, value: u16) {
        self.machine.write_mem_u16(addr, value);
    }

    #[inline(always)]
    pub fn write_phys_u32(&mut self, addr: u32, value: u32) {
        self.machine.write_mem_u32(addr, value);
    }
}

// Ver: 3 File: crate/bus/src/peripherals/video/core/crtc.rs

use super::super::types::VideoMode;
use super::VideoMemory;

impl VideoMemory {
    pub fn start_address(&self) -> usize {
        let lo = self.crtc_regs[0x0D] as usize;
        let hi = (self.crtc_regs[0x0C] as usize) << 8;
        let b16 = (((self.crtc_regs[0x07] >> 5) & 1) as usize) << 16;
        hi | lo | b16
    }

    pub fn offset_bytes(&self) -> usize {
        (self.crtc_regs[0x13] as usize) * 4
    }
    pub fn text_line_cells(&self) -> usize {
        match self.offset_bytes() / 2 {
            0 => 80,
            n => n,
        }
    }

    pub fn cursor_address(&self) -> usize {
        let lo = self.crtc_regs[0x0F] as usize;
        let hi = (self.crtc_regs[0x0E] as usize) << 8;
        let b16 = (((self.crtc_regs[0x07] >> 6) & 1) as usize) << 16;
        hi | lo | b16
    }
    pub fn cursor_enabled(&self) -> bool {
        (self.crtc_regs[0x0A] & 0x20) == 0
    }
    pub fn cursor_scan_start(&self) -> usize {
        (self.crtc_regs[0x0A] & 0x1F) as usize
    }
    pub fn cursor_scan_end(&self) -> usize {
        (self.crtc_regs[0x0B] & 0x1F) as usize
    }

    pub fn set_cursor_cell(&mut self, cell: usize) {
        let addr = cell * 2;
        self.crtc_regs[0x0E] = ((addr >> 8) & 0xFF) as u8;
        self.crtc_regs[0x0F] = (addr & 0xFF) as u8;
        if addr & 0x10000 != 0 {
            self.crtc_regs[0x07] |= 0x40;
        } else {
            self.crtc_regs[0x07] &= !0x40;
        }
    }

    pub fn sync_cursor_from_crtc(&mut self) {
        if self.mode != VideoMode::Text80x25 {
            return;
        }
        let line = self.text_line_cells();
        let cell = self.cursor_address() / 2;
        self.cursor_row = ((cell / line) as u8).min(24);
        self.cursor_col = ((cell % line) as u8).min(79);
    }
}

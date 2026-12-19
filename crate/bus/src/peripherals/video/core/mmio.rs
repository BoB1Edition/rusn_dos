// Ver: 3 File: crate/bus/src/peripherals/video/core/mmio.rs

use super::super::types::VideoMode;
use super::VideoMemory;

const TEXT_BASE: u32 = 0x18000;
const TEXT_SIZE: u32 = 0x8000;

impl VideoMemory {
    pub fn read_mmio(&self, offset: u32) -> u8 {
        if self.vbe_mode.is_some() && offset < 0x10000 {
            return self.window_read(offset as usize);
        }
        if self.mode.planar_dims().is_some() {
            return self.planar_read(offset);
        }
        match self.mode {
            VideoMode::Text80x25 => {
                if offset < TEXT_BASE || offset >= TEXT_BASE + TEXT_SIZE {
                    return 0;
                }
                let local = offset - TEXT_BASE;
                let idx = (local / 2) as usize;
                let word = self.text_buffer[idx];
                if local % 2 == 0 {
                    (word & 0xFF) as u8
                } else {
                    ((word >> 8) & 0xFF) as u8
                }
            }
            VideoMode::Mode13h => {
                let idx = offset as usize;
                if idx < self.frame_buffer.len() {
                    self.frame_buffer[idx]
                } else {
                    0
                }
            }
            _ => 0,
        }
    }

    pub fn write_mmio(&mut self, offset: u32, value: u8) {
        if self.vbe_mode.is_some() && offset < 0x10000 {
            self.window_write(offset as usize, value);
            return;
        }
        if self.mode.planar_dims().is_some() {
            self.planar_write(offset, value);
            self.dirty = true;
            return;
        }
        match self.mode {
            VideoMode::Text80x25 => {
                if offset < TEXT_BASE || offset >= TEXT_BASE + TEXT_SIZE {
                    return;
                }
                let local = offset - TEXT_BASE;
                let idx = (local / 2) as usize;
                let word = self.text_buffer[idx];
                self.text_buffer[idx] = if local % 2 == 0 {
                    (word & 0xFF00) | (value as u16)
                } else {
                    (word & 0x00FF) | ((value as u16) << 8)
                };
                self.dirty = true;
            }
            VideoMode::Mode13h => {
                let idx = offset as usize;
                if idx < self.frame_buffer.len() {
                    self.frame_buffer[idx] = value;
                    self.dirty = true;
                }
            }
            _ => {}
        }
    }
}

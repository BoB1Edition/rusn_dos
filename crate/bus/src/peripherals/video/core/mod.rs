// Ver: 3 File: crate/bus/src/peripherals/video/core/mod.rs
//! Видеопамять/контроллер VGA: структура состояния, инициализация, режимы.
//! Методы разбиты по группам: timing (retrace/blink), mode (set_mode/текст),
//! crtc (регистры CRTC/курсор), mmio (A0000–BFFFF), palette (DAC).

mod timing;
mod mode;
mod crtc;
mod mmio;
mod palette;
#[cfg(test)]
mod tests;

use std::cell::Cell;

use super::dac::{ac_defaults, default_dac_palette};
use super::types::{VideoMode, VbeMode};

#[derive(Debug)]
pub struct VideoMemory {
    pub mode: VideoMode,
    pub frame_buffer: [u8; 320 * 200],
    pub dirty: bool,
    pub cursor_row: u8,
    pub cursor_col: u8,
    pub(crate) time_ns: u64,
    pub(crate) ns_acc: u64,
    pub attr_flip_flop: bool,
    pub dac: [[u8; 3]; 256],
    pub dac_pixel_mask: u8,
    pub(crate) dac_write_index: u8,
    pub(crate) dac_read_index: u8,
    pub(crate) dac_cycle: u8,
    pub(crate) dac_mode_read: bool,
    pub planes: Box<[[u8; 0x10000]; 4]>,
    pub seq_index: u8,
    pub seq_regs: [u8; 5],
    pub grc_index: u8,
    pub grc_regs: [u8; 9],
    pub(crate) latches: Cell<[u8; 4]>,
    pub crtc_index: u8,
    pub crtc_regs: [u8; 0x19],
    pub text_buffer: Box<[u16; 0x4000]>,
    pub ac_index: u8,
    pub ac_regs: [u8; 0x15],
    pub vbe_mode: Option<VbeMode>,
    pub vbe_lfb: Box<[u8; Self::VBE_LFB_SIZE]>,
    pub vbe_rom: Box<[u8; 0x200]>,
    pub vbe_bank: usize,
    pub blink_on: bool,
}

impl VideoMemory {
    pub const VBE_ROM_BASE: u32 = 0xFE000;
    pub const VBE_ROM_SIZE: usize = 0x200;
    pub const VBE_OEM_PTR: u32 = (0xF000 << 16) | 0xE000;
    pub const VBE_MODE_LIST_PTR: u32 = (0xF000 << 16) | 0xE100;
    pub const VBE_OEM_STRING: &[u8] = b"RustDOS VBE 2.0\0";
    pub const VBE_MODE_LIST: [u16; 5] = [0x101, 0x103, 0x105, 0x112, 0xFFFF];
    pub const VBE_LFB_BASE: u32 = 0xE000_0000;
    pub const VBE_LFB_SIZE: usize = 1024 * 768;

    pub fn new() -> Self {
        let mut v = Self {
            mode: VideoMode::Text80x25,
            text_buffer: Box::new([0x0720; 0x4000]),
            crtc_index: 0,
            crtc_regs: [0u8; 0x19],
            frame_buffer: [0u8; 320 * 200],
            dirty: false,
            cursor_row: 0,
            cursor_col: 0,
            time_ns: 0,
            ns_acc: 0,
            attr_flip_flop: false,
            dac: default_dac_palette(),
            dac_pixel_mask: 0xFF,
            dac_write_index: 0,
            dac_read_index: 0,
            dac_cycle: 0,
            dac_mode_read: false,
            planes: Box::new([[0u8; 0x10000]; 4]),
            seq_index: 0,
            seq_regs: [0x01, 0x0F, 0x0F, 0x00, 0x02],
            grc_index: 0,
            grc_regs: [0, 0, 0, 0, 0, 0, 0, 0, 0xFF],
            latches: Cell::new([0u8; 4]),
            ac_index: 0,
            ac_regs: ac_defaults(VideoMode::Text80x25),
            vbe_mode: None,
            vbe_lfb: Box::new([0u8; Self::VBE_LFB_SIZE]),
            vbe_rom: Box::new([0u8; 512]),
            vbe_bank: 0,
            blink_on: true,
        };
        v.crtc_defaults();
        v.vbe_rom[0..Self::VBE_OEM_STRING.len()].copy_from_slice(Self::VBE_OEM_STRING);
        for (i, &m) in Self::VBE_MODE_LIST.iter().enumerate() {
            let off = 0x100 + i * 2;
            v.vbe_rom[off] = (m & 0xFF) as u8;
            v.vbe_rom[off + 1] = (m >> 8) as u8;
        }
        v
    }
}

impl Default for VideoMemory {
    fn default() -> Self {
        Self::new()
    }
}

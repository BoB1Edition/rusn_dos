// Ver: 3 File: crate/bus/src/peripherals/video/core/mode.rs

use super::super::dac::ac_defaults;
use super::super::types::VideoMode;
use super::VideoMemory;

impl VideoMemory {
    pub(crate) fn crtc_defaults(&mut self) {
        self.crtc_index = 0;
        self.crtc_regs = [0u8; 0x19];
        let (offset, cols, rows) = match self.mode {
            VideoMode::Text80x25 => (40, 80, 25),
            VideoMode::Mode0Dh => (10, 40, 200),
            VideoMode::Mode13h => (20, 40, 200),
            VideoMode::Mode0Eh => (20, 80, 200),
            VideoMode::Mode10h => (20, 80, 350),
            VideoMode::Mode12h => (20, 80, 480),
        };
        self.crtc_regs[0x13] = offset;
        self.crtc_regs[0x01] = (cols - 1) as u8;
        let ve = rows - 1;
        self.crtc_regs[0x12] = (ve & 0xFF) as u8;
        if ve & 0x100 != 0 {
            self.crtc_regs[0x07] |= 0x02;
        } else {
            self.crtc_regs[0x07] &= !0x02;
        }
        self.crtc_regs[0x0A] = 0x06;
        self.crtc_regs[0x0B] = 0x07;
    }

    pub fn set_mode(&mut self, mode: VideoMode) {
        self.mode = mode;
        match mode {
            VideoMode::Text80x25 => self.text_buffer = Box::new([0x0720; 0x4000]),
            VideoMode::Mode13h => self.frame_buffer = [0u8; 320 * 200],
            _ => {
                for p in self.planes.iter_mut() {
                    p.fill(0);
                }
                self.seq_index = 0;
                self.seq_regs = [0x01, 0x0F, 0x0F, 0x00, 0x02];
                self.grc_index = 0;
                self.grc_regs = [0, 0, 0, 0, 0, 0, 0, 0, 0xFF];
                self.latches.set([0u8; 4]);
            }
        }
        self.vbe_mode = None;
        self.crtc_defaults();
        self.ac_regs = ac_defaults(mode);
        self.ac_index = 0;
        self.attr_flip_flop = false;
        self.cursor_row = 0;
        self.cursor_col = 0;
        self.dirty = true;
        self.reset_dac();
    }

    pub fn set_mode_u8(&mut self, mode: u8) -> bool {
        match mode & 0x7F {
            0x03 => {
                self.set_mode(VideoMode::Text80x25);
                true
            }
            0x13 => {
                self.set_mode(VideoMode::Mode13h);
                true
            }
            0x0D => {
                self.set_mode(VideoMode::Mode0Dh);
                true
            }
            0x0E => {
                self.set_mode(VideoMode::Mode0Eh);
                true
            }
            0x10 => {
                self.set_mode(VideoMode::Mode10h);
                true
            }
            0x12 => {
                self.set_mode(VideoMode::Mode12h);
                true
            }
            _ => {
                log::warn!("Unsupported video mode {:02X}h", mode);
                false
            }
        }
    }

    pub fn scroll_up(&mut self) {
        for row in 0..24 {
            for col in 0..80 {
                self.text_buffer[row * 80 + col] = self.text_buffer[(row + 1) * 80 + col];
            }
        }
        for col in 0..80 {
            self.text_buffer[24 * 80 + col] = 0x0720;
        }
        self.dirty = true;
    }

    pub fn write_tty(&mut self, ch: u8, attr: u8) {
        if self.mode != VideoMode::Text80x25 {
            log::debug!("INT 10h/0E in Mode13h: char {:#02x}", ch);
            return;
        }

        match ch {
            0x07 => {}
            0x08 => {
                if self.cursor_col > 0 {
                    self.cursor_col -= 1;
                }
            }
            0x0A => {
                self.cursor_row += 1;
                if self.cursor_row >= 25 {
                    self.scroll_up();
                    self.cursor_row = 24;
                }
            }
            0x0D => {
                self.cursor_col = 0;
            }
            _ => {
                let idx = self.cursor_row as usize * 80 + self.cursor_col as usize;
                self.text_buffer[idx] = ((attr as u16) << 8) | (ch as u16);
                self.cursor_col += 1;
                if self.cursor_col >= 80 {
                    self.cursor_col = 0;
                    self.cursor_row += 1;
                    if self.cursor_row >= 25 {
                        self.scroll_up();
                        self.cursor_row = 24;
                    }
                }
            }
        }
        let line = self.text_line_cells();
        self.set_cursor_cell(self.cursor_row as usize * line + self.cursor_col as usize);
        self.dirty = true;
    }

    pub fn scroll_window(
        &mut self,
        top: usize,
        left: usize,
        bottom: usize,
        right: usize,
        lines: usize,
        attr: u8,
        up: bool,
    ) {
        let top = top.min(24);
        let bottom = bottom.min(24);
        let left = left.min(79);
        let right = right.min(79);
        if bottom < top || right < left {
            return;
        }
        let fill = ((attr as u16) << 8) | 0x20;
        let height = bottom - top + 1;

        if lines == 0 || lines >= height {
            for r in top..=bottom {
                for c in left..=right {
                    self.text_buffer[r * 80 + c] = fill;
                }
            }
        } else if up {
            for r in top..=bottom {
                for c in left..=right {
                    let src = if r + lines <= bottom {
                        self.text_buffer[(r + lines) * 80 + c]
                    } else {
                        fill
                    };
                    self.text_buffer[r * 80 + c] = src;
                }
            }
        } else {
            for r in (top..=bottom).rev() {
                for c in left..=right {
                    let src = if r >= top + lines {
                        self.text_buffer[(r - lines) * 80 + c]
                    } else {
                        fill
                    };
                    self.text_buffer[r * 80 + c] = src;
                }
            }
        }
        self.dirty = true;
    }

    pub fn write_cell_repeat(&mut self, ch: u8, attr: Option<u8>, count: usize) {
        let base = self.cursor_row as usize * 80 + self.cursor_col as usize;
        for i in 0..count {
            let pos = base + i;
            if pos >= 80 * 25 {
                break;
            }
            let old = self.text_buffer[pos];
            self.text_buffer[pos] = match attr {
                Some(a) => ((a as u16) << 8) | ch as u16,
                None => (old & 0xFF00) | ch as u16,
            };
        }
        self.dirty = true;
    }
}

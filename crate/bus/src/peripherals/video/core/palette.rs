// Ver: 3 File: crate/bus/src/peripherals/video/core/palette.rs

use super::super::dac::{default_dac_palette, six_to_eight};
use super::VideoMemory;

impl VideoMemory {
    pub fn reset_dac(&mut self) {
        self.dac = default_dac_palette();
        self.dac_pixel_mask = 0xFF;
        self.dac_write_index = 0;
        self.dac_read_index = 0;
        self.dac_cycle = 0;
        self.dac_mode_read = false;
        self.dirty = true;
    }

    pub fn palette_rgb8(&self) -> [[u8; 3]; 256] {
        let mut out = [[0u8; 3]; 256];
        for (i, e) in self.dac.iter().enumerate() {
            out[i] = [six_to_eight(e[0]), six_to_eight(e[1]), six_to_eight(e[2])];
        }
        out
    }
}

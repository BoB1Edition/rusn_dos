// Ver: 23 File: crate/dos/src/system/render.rs

use bus::peripherals::video::{VideoMode, letterbox43, scale_into_rect};
use bus::Display;

use super::DosSystem;

impl DosSystem {
    pub fn take_frame(&mut self) -> Option<(Vec<u32>, usize, usize)> {
        if !self.machine.video.dirty {
            return None;
        }
        self.machine.video.dirty = false;
        let pal = self.machine.video.palette_rgb8();
        let (buffer, w, h) = match (self.machine.video.vbe_mode, self.machine.video.mode) {
            (Some(vbe), _) => {
                let buf = self.machine.video.render_vbe(vbe, &pal);
                let (w, h) = vbe.dims();
                (buf, w, h)
            }
            (None, VideoMode::Text80x25) => (self.machine.video.render_text(&pal), 640, 400),
            (None, VideoMode::Mode13h) => (self.machine.video.render_mode13(&pal), 320, 200),
            (None, m) => {
                let (w, h) = m.planar_dims().unwrap_or((320, 200));
                let buf = self.machine.video.render_planar(w, h, &pal);
                (buf, w, h)
            }
        };
        Some((buffer, w, h))
    }

    pub fn render(&mut self, display: &mut dyn Display) {
        let frame = self.take_frame();
        if let Some((buffer, w, h)) = frame {
            let (dw, dh) = display.size();
            if self.scale_buf.len() != dw * dh {
                self.scale_buf.resize(dw * dh, 0);
            }
            let (ox, oy, rw, rh) = letterbox43(dw, dh);
            scale_into_rect(&buffer, w, h, &mut self.scale_buf, dw, dh, ox, oy, rw, rh);
            display.update(&self.scale_buf, dw, dh);
        }
    }
}

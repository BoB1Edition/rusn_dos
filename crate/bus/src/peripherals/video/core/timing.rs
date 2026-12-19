// Ver: 3 File: crate/bus/src/peripherals/video/core/timing.rs

use super::super::types::VideoMode;
use super::VideoMemory;

impl VideoMemory {
    pub(crate) const FRAME_NS: u128 = 16_666_667;
    const VBLANK_NS: u128 = 1_400_000;
    const HFRAME_NS: u128 = 63_500;
    const HBLANK_NS: u128 = 11_000;

    pub fn advance_cycles(&mut self, cycles: u64, cpu_hz: u32) {
        if cycles <= u32::MAX as u64 {
            let num = self.ns_acc + cycles * 1_000_000_000u64;
            self.time_ns = self.time_ns.wrapping_add(num / (cpu_hz as u64));
            self.ns_acc = num % (cpu_hz as u64);
        } else {
            let hz = cpu_hz as u128;
            let num = self.ns_acc as u128 + (cycles as u128) * 1_000_000_000u128;
            self.time_ns = self.time_ns.wrapping_add((num / hz) as u64);
            self.ns_acc = (num % hz) as u64;
        }
        let on = self.blink_phase_on();
        if on != self.blink_on {
            self.blink_on = on;
            if self.blink_enabled() && self.mode == VideoMode::Text80x25 {
                self.dirty = true;
            }
        }
    }

    pub fn input_status_1(&mut self) -> u8 {
        self.attr_flip_flop = false;
        let t = self.time_ns as u128;
        let vblank = t % Self::FRAME_NS >= Self::FRAME_NS - Self::VBLANK_NS;
        let hblank = t % Self::HFRAME_NS >= Self::HFRAME_NS - Self::HBLANK_NS;
        let mut status = 0u8;
        if hblank || vblank { status |= 0x01; }
        if vblank { status |= 0x08; }
        status
    }
}

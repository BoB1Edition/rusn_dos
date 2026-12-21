// Ver: 8 File: crate/bus/src/motherboard.rs

use crate::peripherals::pit::PIT_HZ;
use crate::peripherals::{keyboard::Keyboard, pic::Pic, pit::Pit, video::VideoMemory};
use crate::{Machine, Memory, Peripheral};
use std::num::NonZeroU32;

pub struct Motherboard {
    pub memory: Memory,
    pub keyboard: Keyboard,
    pub video: VideoMemory,
    pub pic: Pic,
    pub pit: Pit,
    pub halted: bool,
    pub a20_enabled: bool,
    pub a20_command_pending: bool,
    cycles: u64,
    cpu_hz: NonZeroU32,
    pit_acc: u64,
}

impl Motherboard {
    pub fn new(memory_size: usize, cpu_hz: NonZeroU32) -> Self {
        Self {
            memory: Memory::new(memory_size),
            keyboard: Keyboard::new(),
            video: VideoMemory::new(),
            pic: Pic::new(),
            pit: Pit::new(),
            halted: false,
            a20_enabled: false,
            a20_command_pending: false,
            cycles: 0,
            cpu_hz,
            pit_acc: 0,
        }
    }

    #[inline(always)]
    pub fn cpu_hz(&self) -> u32 {
        self.cpu_hz.get()
    }

    #[inline(always)]
    fn apply_a20_mask(&self, addr: u32) -> u32 {
        if !self.a20_enabled && addr < 0x11_0000 {
            addr & 0xFFFFF
        } else {
            addr
        }
    }
}

impl Machine for Motherboard {
    #[inline(always)]
    fn cycles(&self) -> u64 {
        self.cycles
    }

    #[inline(always)]
    fn add_cycles(&mut self, n: u64) {
        self.cycles = self.cycles.wrapping_add(n);
        let hz = self.cpu_hz.get();
        // Б296: u64-путь для реальных шагов. u128-деление вызывало __udivti3
        // (~27% сэмплов). Результат побитно тот же: num помещается в u64.
        let ticks = if n <= u32::MAX as u64 {
            // n * PIT_HZ ≤ 4.3e9 * 1.2e6 ≈ 5.1e15 << u64::MAX
            let num = self.pit_acc + n * (PIT_HZ as u64);
            let t = num / (hz as u64);
            self.pit_acc = num % (hz as u64);
            t
        } else {
            let num = self.pit_acc as u128 + (n as u128) * (PIT_HZ as u128);
            let t = (num / (hz as u128)) as u64;
            self.pit_acc = (num % (hz as u128)) as u64;
            t
        };
        if ticks != 0 && self.pit.advance(ticks) != 0 {
            self.pic.trigger_irq(0);
        }
        self.video.advance_cycles(n, hz);
    }

    fn read_mem_u8(&self, addr: u32) -> u8 {
        let masked = self.apply_a20_mask(addr);
        if masked >= 0xA0000 && masked < 0xC0000 {
            let offset = masked - 0xA0000;
            return self.video.read_mmio(offset);
        }
        // ✅ VBE ROM (OEM-строка, список режимов)
        if masked >= VideoMemory::VBE_ROM_BASE
            && masked < VideoMemory::VBE_ROM_BASE + VideoMemory::VBE_ROM_SIZE as u32
        {
            let off = (masked - VideoMemory::VBE_ROM_BASE) as usize;
            return self.video.vbe_rom[off];
        }
        // ✅ ВЕРНУТЬ: VBE Linear Frame Buffer
        if masked >= VideoMemory::VBE_LFB_BASE
            && masked < VideoMemory::VBE_LFB_BASE + VideoMemory::VBE_LFB_SIZE as u32
        {
            return self
                .video
                .read_lfb((masked - VideoMemory::VBE_LFB_BASE) as usize);
        }
        self.memory.read_u8(masked)
    }

    fn write_mem_u8(&mut self, addr: u32, val: u8) {
        let masked = self.apply_a20_mask(addr);
        if masked >= 0xA0000 && masked < 0xC0000 {
            let offset = masked - 0xA0000;
            self.video.write_mmio(offset, val);
            return;
        }
        // ✅ ФАЗА 7: VBE LFB
        if masked >= VideoMemory::VBE_ROM_BASE
            && masked < VideoMemory::VBE_ROM_BASE + VideoMemory::VBE_ROM_SIZE as u32
        {
            let off = (masked - VideoMemory::VBE_ROM_BASE) as usize;
            self.video.vbe_rom[off] = val;
            return; // write
        }
        if masked >= VideoMemory::VBE_LFB_BASE
            && masked < VideoMemory::VBE_LFB_BASE + VideoMemory::VBE_LFB_SIZE as u32
        {
            let off = (masked - VideoMemory::VBE_LFB_BASE) as usize;
            return self.video.write_lfb(off, val);
        }
        self.memory.write_u8(masked, val);
    }

    fn in_port(&mut self, port: u16) -> u8 {
        match port {
            0x60 | 0x64 => self.keyboard.port_read(port),
            0x20 | 0x21 | 0xA0 | 0xA1 => self.pic.port_read(port),
            0x40..=0x43 => self.pit.port_read(port),
            0x3C0 | 0x3C1 | 0x3C2 | 0x3C4 | 0x3C5 | 0x3C6 | 0x3C7 | 0x3C8 | 0x3C9 | 0x3CE
            | 0x3CF | 0x3DA | 0x3D4 | 0x3D5 => self.video.port_read(port),
            0x92 => {
                if self.a20_enabled {
                    0x02
                } else {
                    0x00
                }
            }
            _ => {
                log::trace!("IN port {:#04x} not implemented", port);
                0
            }
        }
    }

    fn out_port(&mut self, port: u16, val: u8) {
        match port {
            0x60 => {
                if self.a20_command_pending {
                    self.a20_enabled = (val & 0x02) != 0;
                    self.a20_command_pending = false;
                } else {
                    self.keyboard.port_write(port, val);
                }
            }
            0x64 => {
                if val == 0xD1 {
                    self.a20_command_pending = true;
                }
                self.keyboard.port_write(port, val);
            }
            0x20 | 0x21 | 0xA0 | 0xA1 => self.pic.port_write(port, val),
            0x40..=0x43 => self.pit.port_write(port, val),
            0x3C0 | 0x3C1 | 0x3C2 | 0x3C4 | 0x3C5 | 0x3C6 | 0x3C7 | 0x3C8 | 0x3C9 | 0x3CE
            | 0x3CF | 0x3DA | 0x3D4 | 0x3D5 => self.video.port_write(port, val),
            0x92 => {
                self.a20_enabled = (val & 0x02) != 0;
            }
            _ => {
                log::trace!("OUT port {:#04x} = {:#04x} not impl", port, val);
            }
        }
    }

    fn trigger_irq(&mut self, irq_line: u8) {
        self.pic.trigger_irq(irq_line);
    }

    fn is_halted(&self) -> bool {
        self.halted
    }

    fn halt(&mut self) {
        self.halted = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::num::NonZeroU32;

    fn mb() -> Motherboard {
        Motherboard::new(0x40000, NonZeroU32::new(66_000_000).unwrap())
    }

    /// Б298: такты CPU двигают retrace через add_cycles, а не напрямую.
    #[test]
    fn cycles_drive_video_retrace() {
        let mut m = mb();
        m.add_cycles(660_000); // 10 мс — вне vblank (порог 15.267 мс)
        assert_eq!(m.in_port(0x3DA) & 0x08, 0);
        m.add_cycles(396_000); // 16 мс — внутри окна vblank
        assert_ne!(m.in_port(0x3DA) & 0x08, 0);
    }

    /// Б298: такты CPU → PIT → IRR IRQ0 (доставка через PIC — W6).
    #[test]
    fn cycles_drive_pit_irq0() {
        let mut m = mb();
        m.add_cycles(3_000_000); // 54 235 тиков < 65536
        assert_eq!(m.pic.master_irr() & 1, 0);
        m.add_cycles(1_000_000); // 72 314 тиков ≥ 65536 → фронт
        assert_ne!(m.pic.master_irr() & 1, 0);
    }

    #[test]
    fn pit_conversion_paths_agree_at_boundary() {
        let mut a = mb();
        let mut b = mb();
        a.add_cycles((u32::MAX as u64) + 1);
        b.add_cycles(u32::MAX as u64);
        b.add_cycles(1);
        assert_eq!(a.cycles(), b.cycles());
        assert_eq!(a.pit_acc, b.pit_acc);
        assert_eq!(a.pit.channel(0), b.pit.channel(0));
    }
}

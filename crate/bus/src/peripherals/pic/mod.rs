// Ver: 5 File: crate/bus/src/peripherals/pic/mod.rs
//! Intel 8259A ×2, каскад (T0.2.1). Slave на IRQ2 мастера.
//!
//! Состояние ПОСЛЕ BIOS POST (Q209=A): базы 08h/70h, 8086-режим, cascade,
//! edge-triggered, master mask F8h, slave mask FFh. POST мы не исполняем —
//! стартуем из его результата, как init_ivt / BDA / PIT ch0.
//!
//! Базы фиксированы (Q210=A): от них зависит раскладка IVT.
//! Упрощения (Б305, T4.3): level-triggered хранится, но линии не отслеживаются;
//! SFNM хранится, но вложенность slave не моделируется.

mod cascade;
mod ports;
#[cfg(test)]
mod tests;

pub const MASTER_BASE: u8 = 0x08;
pub const SLAVE_BASE: u8 = 0x70;
pub const CASCADE_IRQ: u8 = 2;

#[derive(Debug, Clone)]
struct Chip {
    base: u8,
    mask: u8,
    irr: u8,
    isr: u8,
    /// OCW3 RIS: читать ISR вместо IRR.
    read_isr: bool,
    poll_next: bool,
    /// 0 = обычный режим; 2/3/4 = ожидаем ICW2/ICW3/ICW4.
    icw_step: u8,
    need_icw4: bool,
    single: bool,
    level: bool,
    auto_eoi: bool,
    rotate_auto: bool,
    sfnm: bool,
    smm: bool,
    /// Линия с НАИМЕНЬШИМ приоритетом (rotate). 7 = IRQ0 старший.
    lowest: u8,
    /// ICW3: master — маска линий со slave; slave — свой ID.
    icw3: u8,
}

impl Chip {
    fn new(base: u8, mask: u8) -> Self {
        Self {
            base,
            mask,
            irr: 0,
            isr: 0,
            read_isr: false,
            poll_next: false,
            icw_step: 0,
            need_icw4: false,
            single: false,
            level: false,
            auto_eoi: false,
            rotate_auto: false,
            sfnm: false,
            smm: false,
            lowest: 7,
            icw3: 0,
        }
    }

    #[inline]
    fn pending(&self) -> u8 {
        self.irr & !self.mask
    }

    /// В special-mask-mode замаскированные линии обслуживания не блокируют.
    #[inline]
    fn blocking(&self) -> u8 {
        if self.smm {
            self.isr & !self.mask
        } else {
            self.isr
        }
    }

    /// Старшая по приоритету линия из набора (порядок задаёт `lowest`).
    fn highest(&self, bits: u8) -> Option<u8> {
        for i in 0..8u8 {
            let line = (self.lowest + 1 + i) & 7;
            if bits & (1 << line) != 0 {
                return Some(line);
            }
        }
        None
    }

    /// Линия, которую можно признать сейчас, БЕЗ изменения состояния.
    /// Равный приоритет тоже блокирует: IRQ не вытесняет сам себя.
    fn peek(&self) -> Option<u8> {
        let line = self.highest(self.pending())?;
        let block = self.blocking();
        for i in 0..8u8 {
            let l = (self.lowest + 1 + i) & 7;
            if block & (1 << l) != 0 {
                return None;
            }
            if l == line {
                break;
            }
        }
        Some(line)
    }

    /// Фиксирует линию: IRR↓, ISR↑ (кроме AEOI), возвращает ВЕКТОР.
    fn take(&mut self, line: u8) -> u8 {
        self.irr &= !(1 << line);
        if !self.auto_eoi {
            self.isr |= 1 << line;
        } else if self.rotate_auto {
            self.lowest = line;
        }
        (self.base & 0xF8) | line
    }

    fn ack(&mut self) -> Option<u8> {
        let line = self.peek()?;
        Some(self.take(line))
    }

    fn eoi(&mut self, line: Option<u8>, rotate: bool) {
        if let Some(l) = line {
            self.isr &= !(1 << l);
            if rotate {
                self.lowest = l;
            }
        }
    }

    fn write_cmd(&mut self, val: u8) {
        if val & 0x10 != 0 {
            // ICW1: сброс последовательности и состояния.
            self.need_icw4 = val & 0x01 != 0;
            self.single = val & 0x02 != 0;
            self.level = val & 0x08 != 0;
            self.icw_step = 2;
            self.mask = 0;
            self.irr = 0;
            self.isr = 0;
            self.lowest = 7;
            self.smm = false;
            self.read_isr = false;
            self.poll_next = false;
            self.auto_eoi = false;
            self.rotate_auto = false;
            self.sfnm = false;
            return;
        }
        if val & 0x08 != 0 {
            // OCW3
            if val & 0x02 != 0 {
                self.read_isr = val & 0x01 != 0;
            }
            if val & 0x40 != 0 {
                self.smm = val & 0x20 != 0;
            }
            if val & 0x04 != 0 {
                self.poll_next = true;
            }
            return;
        }
        // OCW2: R SL EOI
        let level = val & 7;
        match val >> 5 {
            0 => self.rotate_auto = false,
            1 => self.eoi(self.highest(self.isr), false),
            2 => {}
            3 => self.eoi(Some(level), false),
            4 => self.rotate_auto = true,
            5 => self.eoi(self.highest(self.isr), true),
            6 => self.lowest = level,
            7 => self.eoi(Some(level), true),
            _ => {}
        }
    }

    fn write_data(&mut self, val: u8) {
        match self.icw_step {
            2 => {
                self.base = val & 0xF8;
                self.icw_step = if self.single {
                    if self.need_icw4 { 4 } else { 0 }
                } else {
                    3
                };
            }
            3 => {
                self.icw3 = val;
                self.icw_step = if self.need_icw4 { 4 } else { 0 };
            }
            4 => {
                self.auto_eoi = val & 0x02 != 0;
                self.sfnm = val & 0x10 != 0;
                self.icw_step = 0;
            }
            _ => self.mask = val, // OCW1
        }
    }

    fn read_cmd(&mut self) -> u8 {
        if self.poll_next {
            self.poll_next = false;
            return match self.peek() {
                Some(l) => {
                    self.take(l);
                    0x80 | l
                }
                None => 0,
            };
        }
        if self.read_isr { self.isr } else { self.irr }
    }
}

#[derive(Debug)]
pub struct Pic {
    master: Chip,
    slave: Chip,
}

impl Pic {
    pub fn new() -> Self {
        let mut master = Chip::new(MASTER_BASE, 0xF8);
        master.icw3 = 1 << CASCADE_IRQ;
        let mut slave = Chip::new(SLAVE_BASE, 0xFF);
        slave.icw3 = CASCADE_IRQ;
        Self { master, slave }
    }

    // Проекции состояния — для тестов и диагностики.
    pub fn master_irr(&self) -> u8 {
        self.master.irr
    }
    pub fn master_isr(&self) -> u8 {
        self.master.isr
    }
    pub fn master_mask(&self) -> u8 {
        self.master.mask
    }
    pub fn slave_irr(&self) -> u8 {
        self.slave.irr
    }
    pub fn slave_isr(&self) -> u8 {
        self.slave.isr
    }
    pub fn slave_mask(&self) -> u8 {
        self.slave.mask
    }
}

impl Default for Pic {
    fn default() -> Self {
        Self::new()
    }
}

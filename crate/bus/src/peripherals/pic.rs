// Ver: 5 File: crate/bus/src/peripherals/pic.rs
//! Intel 8259A ×2, каскад (T0.2.1). Slave на IRQ2 мастера.
//!
//! Состояние ПОСЛЕ BIOS POST (Q209=A): базы 08h/70h, 8086-режим, cascade,
//! edge-triggered, master mask F8h, slave mask FFh. POST мы не исполняем —
//! стартуем из его результата, как init_ivt / BDA / PIT ch0.
//!
//! Базы фиксированы (Q210=A): от них зависит раскладка IVT.
//! Упрощения (Б305, T4.3): level-triggered хранится, но линии не отслеживаются;
//! SFNM хранится, но вложенность slave не моделируется.

use crate::peripheral::Peripheral;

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

    pub fn trigger_irq(&mut self, irq: u8) {
        match irq {
            0..=7 => self.master.irr |= 1 << irq,
            8..=15 => {
                self.slave.irr |= 1 << (irq - 8);
                self.master.irr |= 1 << CASCADE_IRQ;
            }
            _ => {}
        }
    }

    /// Дешёвая проверка для арбитража; блокировку по ISR учитывает acknowledge.
    #[inline]
    pub fn has_pending(&self) -> bool {
        self.master.pending() != 0
    }

    #[inline]
    fn reassert_cascade(&mut self) {
        if self.slave.pending() != 0 {
            self.master.irr |= 1 << CASCADE_IRQ;
        }
    }

    pub fn pending_vector(&self) -> Option<u8> {
        let line = self.master.peek()?;
        if line == CASCADE_IRQ {
            if let Some(sl) = self.slave.peek() {
                return Some((self.slave.base & 0xF8) | sl);
            }
            if self.slave.pending() != 0 {
                return None; // slave занят обслуживанием — запрос жив
            }
            return Some((self.master.base & 0xF8) | 7); // истинный spurious
        }
        Some((self.master.base & 0xF8) | line)
    }

    pub fn acknowledge(&mut self) -> Option<u8> {
        let v = self.ack_inner();
        self.reassert_cascade();
        v
    }

    pub fn ack_inner(&mut self) -> Option<u8> {
        let line = self.master.peek()?;
        if line == CASCADE_IRQ {
            if let Some(v) = self.slave.ack() {
                self.master.take(CASCADE_IRQ);
                return Some(v);
            }
            // Б306: slave занят обслуживанием — запрос НЕ теряем, признаем позже.
            if self.slave.pending() != 0 {
                return None;
            }
            // Истинный spurious: линия поднялась, но запрос уже снят/замаскирован.
            self.master.irr &= !(1 << CASCADE_IRQ);
            return Some((self.master.base & 0xF8) | 7);
        }
        Some(self.master.take(line))
    }
}

impl Default for Pic {
    fn default() -> Self {
        Self::new()
    }
}

impl Peripheral for Pic {
    fn port_read(&mut self, port: u16) -> u8 {
        match port {
            0x20 => self.master.read_cmd(),
            0x21 => self.master.mask,
            0xA0 => self.slave.read_cmd(),
            0xA1 => self.slave.mask,
            _ => 0,
        }
    }

    fn port_write(&mut self, port: u16, val: u8) {
        match port {
            0x20 => self.master.write_cmd(val),
            0x21 => self.master.write_data(val),
            0xA0 => {
                self.slave.write_cmd(val);
                self.reassert_cascade();
            }
            0xA1 => {
                self.slave.write_data(val);
                self.reassert_cascade();
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Q209=A: маски после POST; вектор = base + линия.
    #[test]
    fn post_state_and_vector() {
        let mut p = Pic::new();
        assert_eq!(p.master_mask(), 0xF8);
        assert_eq!(p.slave_mask(), 0xFF);
        p.trigger_irq(0);
        assert_eq!(p.acknowledge(), Some(0x08));
        p.port_write(0x20, 0x20);
        p.trigger_irq(1);
        assert_eq!(p.acknowledge(), Some(0x09));
    }

    #[test]
    fn cascade_reasserts_when_slave_still_pending() {
        let mut p = Pic::new();
        p.port_write(0xA1, 0x00);
        p.trigger_irq(8);
        p.trigger_irq(9);          // оба защёлкнуты ДО признания
        assert_eq!(p.acknowledge(), Some(0x70));
        p.port_write(0xA0, 0x20);  // EOI slave
        p.port_write(0x20, 0x20);  // EOI мастера (cascade)
        assert_eq!(p.pending_vector(), Some(0x71), "IRQ9 не должен потеряться");
        assert_eq!(p.acknowledge(), Some(0x71));
    }

    #[test]
    fn masked_line_not_acknowledged() {
        let mut p = Pic::new();
        p.trigger_irq(3); // запрещена маской F8h
        assert!(!p.has_pending());
        assert_eq!(p.acknowledge(), None);
    }

    /// ISR блокирует и младшие, и равный приоритет — до EOI.
    #[test]
    fn isr_blocks_same_and_lower_until_eoi() {
        let mut p = Pic::new();
        p.trigger_irq(0);
        p.trigger_irq(1);
        assert_eq!(p.acknowledge(), Some(0x08));
        assert_eq!(p.acknowledge(), None, "IRQ1 младше IRQ0 в обслуживании");
        p.port_write(0x20, 0x20); // nonspecific EOI
        assert_eq!(p.acknowledge(), Some(0x09));
    }

    #[test]
    fn specific_eoi_clears_named_line() {
        let mut p = Pic::new();
        p.trigger_irq(1);
        assert_eq!(p.acknowledge(), Some(0x09));
        p.trigger_irq(0);
        assert_eq!(p.acknowledge(), Some(0x08), "IRQ0 старше ISR1 — вытесняет");
        assert_eq!(p.master_isr(), 0b11);
        p.port_write(0x20, 0x61); // specific EOI, линия 1
        assert_eq!(p.master_isr(), 0b01);
    }

    /// Б18c/Б18d: cascade — вектор от slave, ISR у обоих, EOI обоим.
    #[test]
    fn cascade_uses_slave_vector_and_both_isr() {
        let mut p = Pic::new();
        p.port_write(0xA1, 0x00);
        p.trigger_irq(8);
        assert_eq!(p.acknowledge(), Some(0x70));
        assert_ne!(p.master_isr() & (1 << CASCADE_IRQ), 0);
        assert_ne!(p.slave_isr() & 1, 0);
        p.port_write(0xA0, 0x20);
        p.port_write(0x20, 0x20);
        assert_eq!(p.master_isr(), 0);
        assert_eq!(p.slave_isr(), 0);
    }

    /// Б18a: полная последовательность ICW1–4 перепрограммирует базу.
    #[test]
    fn icw_sequence_reprograms_base() {
        let mut p = Pic::new();
        p.port_write(0x20, 0x11); // ICW1: cascade + ICW4
        p.port_write(0x21, 0x50); // ICW2: база
        p.port_write(0x21, 0x04); // ICW3: slave на IRQ2
        p.port_write(0x21, 0x01); // ICW4: 8086
        p.port_write(0x21, 0xFE); // OCW1: разрешить IRQ0
        p.trigger_irq(0);
        assert_eq!(p.acknowledge(), Some(0x50));
    }

    /// Б18e: OCW3 выбирает IRR/ISR для чтения порта команды.
    #[test]
    fn ocw3_selects_isr_readback() {
        let mut p = Pic::new();
        p.trigger_irq(0);
        assert_eq!(p.port_read(0x20), 0x01, "по умолчанию IRR");
        p.port_write(0x20, 0x0B); // OCW3: RR=1, RIS=1
        assert_eq!(p.port_read(0x20), 0x00, "ISR ещё пуст");
        assert_eq!(p.acknowledge(), Some(0x08));
        assert_eq!(p.port_read(0x20), 0x01, "теперь ISR");
    }

    /// Б18e: rotate on nonspecific EOI двигает приоритет.
    #[test]
    fn rotate_on_eoi_moves_priority() {
        let mut p = Pic::new();
        p.trigger_irq(0);
        p.trigger_irq(1);
        assert_eq!(p.acknowledge(), Some(0x08));
        p.port_write(0x20, 0xA0); // rotate + nonspecific EOI → IRQ0 стал младшим
        p.trigger_irq(0);
        assert_eq!(p.acknowledge(), Some(0x09), "IRQ1 теперь старше IRQ0");
    }

    #[test]
    fn cascade_blocked_by_slave_isr_keeps_request() {
        let mut p = Pic::new();
        p.port_write(0xA1, 0x00); // разрешить линии slave
        p.trigger_irq(8);
        assert_eq!(p.acknowledge(), Some(0x70));
        p.trigger_irq(9); // новый запрос, пока IRQ8 в обслуживании
        p.port_write(0x20, 0x20); // EOI только мастеру
        assert_eq!(p.acknowledge(), None, "slave занят — признавать нечего");
        assert_ne!(
            p.master_irr() & (1 << CASCADE_IRQ),
            0,
            "запрос обязан остаться в IRR мастера"
        );
        p.port_write(0xA0, 0x20); // EOI slave
        assert_eq!(
            p.acknowledge(),
            Some(0x71),
            "IRQ9 доставится после EOI slave"
        );
    }

    /// pending_vector() обязан предсказывать ровно то, что выдаст acknowledge().
    #[test]
    fn pending_vector_matches_acknowledge() {
        let mut p = Pic::new();
        assert_eq!(p.pending_vector(), None);
        assert_eq!(p.acknowledge(), None);

        p.trigger_irq(0);
        assert_eq!(p.pending_vector(), Some(0x08));
        assert_eq!(p.acknowledge(), Some(0x08));

        p.trigger_irq(1); // младше ISR0 — заблокирован
        assert_eq!(p.pending_vector(), None);
        assert_eq!(p.acknowledge(), None);
        p.port_write(0x20, 0x20);
        assert_eq!(p.pending_vector(), Some(0x09));
        assert_eq!(p.acknowledge(), Some(0x09));

        // cascade: slave замаскирован → spurious IRQ7, ISR не ставится,
        // но запрос остаётся защёлкнутым в IRR slave.
        let mut p = Pic::new();
        p.trigger_irq(8);
        assert_eq!(p.pending_vector(), Some(0x0F));
        assert_eq!(p.acknowledge(), Some(0x0F));
        assert_eq!(p.master_isr(), 0, "spurious не ставит ISR");
        assert_ne!(p.slave_irr() & 1, 0, "замаскированный запрос защёлкнут");

        // cascade: slave разрешён → вектор slave, ISR у обоих.
        let mut p = Pic::new();
        p.port_write(0xA1, 0x00);
        p.trigger_irq(9);
        assert_eq!(p.pending_vector(), Some(0x71));
        assert_eq!(p.acknowledge(), Some(0x71));

        // cascade заблокирован ISR slave → None, запрос мастера сохранён.
        p.trigger_irq(10);
        p.port_write(0x20, 0x20);
        assert_eq!(p.pending_vector(), None);
        assert_eq!(p.acknowledge(), None);
        assert_ne!(p.master_irr() & (1 << CASCADE_IRQ), 0);
    }
}

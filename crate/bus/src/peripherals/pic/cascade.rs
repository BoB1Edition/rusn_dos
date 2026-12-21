// Ver: 5 File: crate/bus/src/peripherals/pic/cascade.rs

use super::{CASCADE_IRQ, Pic};

impl Pic {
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
    pub(super) fn reassert_cascade(&mut self) {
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

// Ver: 2 File: crate/bus/src/peripherals/pit.rs
//! Intel 8254 PIT (T0.1.3). Каналы 0x40..0x42, управление 0x43.
//!
//! Время приходит ИЗВНЕ: Motherboard::add_cycles переводит такты CPU в тики
//! PIT и зовёт advance(). Хост-время не используется (P4).
//!
//! Q193=B: фаза square-wave моделируется для всех каналов.
//! Q194=A: канал 0 поднимает IRQ0 через PIC; прямой доставки INT 08h нет.
//!
//! Известные упрощения (Б291/Б292, T4.3):
//!   * BCD-флаг хранится, счёт двоичный;
//!   * GATE не эмулируется: mode 1/5 работают как 0, mode 4/5 — как one-shot уровень;
//!   * чтение отдаёт остаток тиков периода, а не внутренний count×2 режима 3;
//!   * запись reload загружает счётчик сразу (на железе — по следующему клоку).

use crate::Peripheral;

/// Тактовая частота PIT: 14.31818 МГц / 12.
pub const PIT_HZ: u32 = 1_193_182;

/// reload == 0 означает 65536 (modes 2/3).
#[inline]
fn period_of(reload: u16) -> u64 {
    if reload == 0 { 65536 } else { reload as u64 }
}

#[derive(Debug, Clone)]
struct Channel {
    mode: u8,
    rw: u8,
    bcd: bool,
    reload: u16,
    /// Фаза внутри периода, в тиках PIT: 0..period.
    phase: u64,
    out: bool,
    armed: bool,
    /// Одноразовый режим уже достиг терминального счёта.
    fired: bool,
    write_hi_pending: bool,
    write_lo: u8,
    latched: Option<u16>,
    read_hi_pending: bool,
}

impl Channel {
    fn new() -> Self {
        Self {
            mode: 2,
            rw: 3,
            bcd: false,
            reload: 0,
            phase: 0,
            out: true,
            armed: false,
            fired: false,
            write_hi_pending: false,
            write_lo: 0,
            latched: None,
            read_hi_pending: false,
        }
    }

    #[inline]
    fn period(&self) -> u64 { period_of(self.reload) }

    #[inline]
    fn is_periodic(&self) -> bool { matches!(self.mode, 2 | 3) }

    /// Верхняя половина периода. Mode 3 при нечётном N: high = (N+1)/2.
    /// Mode 2: низкий импульс ровно в последнем тике.
    #[inline]
    fn high_half(&self) -> u64 {
        let p = self.period();
        if self.mode == 3 { (p + 1) / 2 } else { p.saturating_sub(1) }
    }

    #[inline]
    fn out_at(&self, phase: u64) -> bool {
        match self.mode {
            3 => phase < self.high_half(),
            2 => phase + 1 < self.period(),
            // 0/1/4/5: уровень после терминального счёта (Б292).
            _ => self.fired,
        }
    }

    fn current_count(&self) -> u16 {
        if !self.armed { return self.reload; }
        if !self.is_periodic() && self.fired { return 0; }
        let p = self.period();
        // p == 65536 при phase == 0 даёт 0 — на железе это и означает 65536.
        (p - self.phase.min(p)) as u16
    }

    fn arm(&mut self) {
        self.phase = 0;
        self.fired = false;
        self.armed = true;
        self.latched = None;
        self.read_hi_pending = false;
        self.out = self.out_at(0);
    }

    /// Продвигает канал на `ticks` тиков. Возвращает число фронтов OUT (0→1).
    /// O(1): деление на период, а не цикл по тикам.
    fn advance(&mut self, ticks: u64) -> u32 {
        if !self.armed || ticks == 0 { return 0; }
        let p = self.period();
        let rises = if self.is_periodic() {
            let total = self.phase + ticks;
            let wraps = total / p;
            self.phase = total % p;
            wraps.min(u32::MAX as u64) as u32
        } else if !self.fired {
            let total = self.phase + ticks;
            if total >= p {
                self.fired = true;
                self.phase = p;
                1
            } else {
                self.phase = total;
                0
            }
        } else {
            0
        };
        self.out = self.out_at(self.phase);
        rises
    }

    fn write(&mut self, val: u8) {
        match self.rw {
            1 => { self.reload = (self.reload & 0xFF00) | val as u16; self.arm(); }
            2 => { self.reload = (self.reload & 0x00FF) | ((val as u16) << 8); self.arm(); }
            _ => {
                if self.write_hi_pending {
                    self.reload = self.write_lo as u16 | ((val as u16) << 8);
                    self.write_hi_pending = false;
                    self.arm();
                } else {
                    self.write_lo = val;
                    self.write_hi_pending = true;
                }
            }
        }
    }

    fn read(&mut self) -> u8 {
        let v = self.latched.unwrap_or_else(|| self.current_count());
        let out = match self.rw {
            1 => v as u8,
            2 => (v >> 8) as u8,
            _ => {
                if self.read_hi_pending {
                    self.read_hi_pending = false;
                    (v >> 8) as u8
                } else {
                    self.read_hi_pending = true;
                    v as u8
                }
            }
        };
        if self.latched.is_some() && !self.read_hi_pending {
            self.latched = None;
        }
        out
    }
}

#[derive(Debug)]
pub struct Pit {
    ch: [Channel; 3],
    control: u8,
}

impl Pit {
    pub fn new() -> Self {
        let mut p = Self { ch: [Channel::new(), Channel::new(), Channel::new()], control: 0 };
        // Состояние ПОСЛЕ BIOS POST: канал 0 = mode 3, reload 0 (65536), запущен.
        // POST мы не исполняем — стартуем из него, как init_ivt/BDA.
        let c0 = &mut p.ch[0];
        c0.mode = 3;
        c0.rw = 3;
        c0.reload = 0;
        c0.arm();
        p
    }

    /// Текущий счётчик канала (для отладки/совместимости).
    pub fn channel(&self, channel: u8) -> u16 {
        self.ch.get(channel as usize).map(|c| c.current_count()).unwrap_or(0)
    }

    /// Уровень OUT канала — понадобится спикеру (T4.3).
    pub fn out(&self, channel: u8) -> bool {
        self.ch.get(channel as usize).map(|c| c.out).unwrap_or(false)
    }

    pub fn irq0_period_ticks(&self) -> u64 { self.ch[0].period() }

    /// Продвигает все каналы; возвращает число фронтов IRQ0 (канал 0).
    pub fn advance(&mut self, ticks: u64) -> u32 {
        let mut irq0 = 0;
        for (i, c) in self.ch.iter_mut().enumerate() {
            let r = c.advance(ticks);
            if i == 0 { irq0 = r; }
        }
        irq0
    }

    fn write_control(&mut self, val: u8) {
        self.control = val;
        let sc = (val >> 6) & 0x03;
        if sc == 3 {
            // Read-back (8254) — не реализован (Б292).
            return;
        }
        let rw = (val >> 4) & 0x03;
        let raw_mode = (val >> 1) & 0x07;
        // Datasheet: mode 6 ≡ mode 2, mode 7 ≡ mode 3.
        let mode = if raw_mode >= 6 { raw_mode - 4 } else { raw_mode };
        let bcd = val & 1 != 0;
        let c = &mut self.ch[sc as usize];
        if rw == 0 {
            // Counter Latch Command: режим/счёт не трогаем.
            c.latched = Some(c.current_count());
            c.read_hi_pending = false;
            return;
        }
        c.rw = rw;
        c.mode = mode;
        c.bcd = bcd;
        c.write_hi_pending = false;
        c.read_hi_pending = false;
        c.latched = None;
        c.armed = false; // ждём запись reload
    }
}

impl Default for Pit {
    fn default() -> Self { Self::new() }
}

impl Peripheral for Pit {
    fn port_read(&mut self, port: u16) -> u8 {
        match port {
            0x40..=0x42 => self.ch[(port - 0x40) as usize].read(),
            _ => 0,
        }
    }

    fn port_write(&mut self, port: u16, val: u8) {
        match port {
            0x40..=0x42 => self.ch[(port - 0x40) as usize].write(val),
            0x43 => self.write_control(val),
            _ => {}
        }
    }
    // tick() НЕ переопределяем: PIT тактируется из Motherboard::add_cycles.
    // Прежние два tick (inherent + трейтовый) удалены — Б41.
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Программирует канал 0: RW=3, заданный mode, reload.
    fn prog(p: &mut Pit, mode_bits: u8, reload: u16) {
        p.port_write(0x43, (mode_bits << 1) | 0x30);
        p.port_write(0x40, reload as u8);
        p.port_write(0x40, (reload >> 8) as u8);
    }

    /// Состояние после POST: канал 0 запущен, mode 3, период 65536.
    #[test]
    fn channel0_armed_after_reset() {
        let p = Pit::new();
        assert!(p.out(0), "OUT0 высокий после программирования mode 3");
        assert_eq!(p.irq0_period_ticks(), 65536);
        assert_eq!(p.channel(0), 0, "count 0 на железе означает 65536");
    }

    /// Б39/Б41: IRQ0 ровно раз за период, не «каждый тик».
    #[test]
    fn irq0_once_per_period() {
        let mut p = Pit::new();
        assert_eq!(p.advance(65535), 0, "период ещё не истёк");
        assert_eq!(p.advance(1), 1, "терминальный счёт → фронт");
        assert_eq!(p.advance(65536), 1, "следующий полный период");
        assert_eq!(p.advance(3 * 65536), 3, "O(1) подсчёт нескольких периодов");
    }

    /// Q193=B: нечётный reload=5 → high 3 тика, low 2 тика.
    #[test]
    fn square_wave_odd_reload() {
        let mut p = Pit::new();
        prog(&mut p, 3, 5);
        assert!(p.out(0));
        assert_eq!(p.advance(2), 0);
        assert!(p.out(0), "фаза 2 < high_half 3");
        assert_eq!(p.advance(1), 0);
        assert!(!p.out(0), "фаза 3 — низкая половина");
        assert_eq!(p.advance(2), 1, "переполнение → фронт");
        assert!(p.out(0));
    }

    /// Б39: RW=3 записывает ОБА байта, а не только младший.
    #[test]
    fn lsb_msb_write_sets_reload() {
        let mut p = Pit::new();
        prog(&mut p, 3, 0x1000);
        assert_eq!(p.irq0_period_ticks(), 0x1000);
        assert_eq!(p.advance(0x0FFF), 0);
        assert_eq!(p.advance(1), 1);
    }

    /// RW=1 и RW=2 меняют только свою половину.
    #[test]
    fn lsb_only_and_msb_only_writes() {
        let mut p = Pit::new();
        p.port_write(0x43, 0x16); // SC=0 RW=1 mode=3
        p.port_write(0x40, 0x34);
        assert_eq!(p.irq0_period_ticks(), 0x0034);
        p.port_write(0x43, 0x26); // SC=0 RW=2 mode=3
        p.port_write(0x40, 0x12);
        assert_eq!(p.irq0_period_ticks(), 0x1234);
    }

    /// Б40: latch (RW=00) замораживает значение для чтения.
    #[test]
    fn latch_freezes_count() {
        let mut p = Pit::new();
        p.advance(100); // count = 65536-100 = 0xFF9C
        p.port_write(0x43, 0x00); // SC=0, RW=00 — latch
        p.advance(1000); // счётчик бежит, защёлка — нет
        assert_eq!(p.port_read(0x40), 0x9C);
        assert_eq!(p.port_read(0x40), 0xFF);
        // После вычитывания защёлка снята — читаем живой счётчик.
        let live = (p.port_read(0x40) as u16) | ((p.port_read(0x40) as u16) << 8);
        assert_ne!(live, 0xFF9C);
    }

    /// Б40: чтение отдаёт LSB, затем MSB — не хост-время.
    #[test]
    fn read_lsb_then_msb() {
        let mut p = Pit::new();
        prog(&mut p, 3, 0x1234);
        assert_eq!(p.port_read(0x40), 0x34);
        assert_eq!(p.port_read(0x40), 0x12);
    }

    /// Datasheet: mode 6 ≡ mode 2 (низкий импульс в последнем тике).
    #[test]
    fn mode6_aliases_to_mode2() {
        let mut p = Pit::new();
        prog(&mut p, 6, 0);
        assert_eq!(p.irq0_period_ticks(), 65536);
        assert_eq!(p.advance(65535), 0);
        assert!(!p.out(0), "mode 2: OUT низкий в последнем тике периода");
        assert_eq!(p.advance(1), 1);
        assert!(p.out(0));
    }

    /// Latch не сбрасывает режим и не разоружает канал.
    #[test]
    fn latch_does_not_disarm() {
        let mut p = Pit::new();
        p.port_write(0x43, 0x00);
        assert_eq!(p.advance(65536), 1, "канал продолжает считать");
    }
}
// Ver: 1 File: crate/emu_host/src/lib.rs
//! Хостовый слой: привязка гостевых кадров к настенному времени (T0.1.8).
//!
//! P4: гостевое время идёт ТОЛЬКО от `Machine::cycles()`. Здесь живёт единственное
//! легальное применение `Instant` — троттлинг хост-цикла. `DosSystem` о нас не знает.
//!
//! Q224=A: жёсткая сетка дедлайнов. Кадр, отработавший быстрее периода, досыпает
//! до сетки; отставание до `MAX_LAG_FRAMES` кадров догоняется постепенно; большее
//! отставание (пауза хоста, перетаскивание окна) сбрасывает сетку — рывка нет.

use std::time::{Duration, Instant};

/// Сколько кадров отставания догоняем, прежде чем сбросить сетку.
const MAX_LAG_FRAMES: u32 = 4;

#[derive(Debug)]
pub struct FramePacer {
    period: Duration,
    next: Instant,
}

impl FramePacer {
    /// `fps` — из `[time] fps`. Ноль трактуется как 1 (страховка для ручного TimeConfig;
    /// из конфига fps ≥ 1 гарантирует `TimeConfig::validate`).
    pub fn new(fps: u16) -> Self {
        let fps = fps.max(1) as u64;
        // Округление к ближайшей наносекунде: остаток < 1 нс на кадр —
        // на порядки ниже гранулярности планировщика ОС.
        let nanos = (1_000_000_000 + fps / 2) / fps;
        let period = Duration::from_nanos(nanos);
        Self { period, next: Instant::now() }
    }

    #[inline]
    pub fn period(&self) -> Duration {
        self.period
    }

    /// Вызывать ровно один раз в конце итерации хост-цикла.
    pub fn wait(&mut self) {
        self.next = next_deadline(self.next, Instant::now(), self.period, MAX_LAG_FRAMES);
        let now = Instant::now();
        if self.next > now {
            std::thread::sleep(self.next - now);
        }
    }
}

/// Чистая арифметика дедлайна — вынесена, чтобы тесты не зависели от sleep.
#[inline]
fn next_deadline(prev: Instant, now: Instant, period: Duration, max_lag: u32) -> Instant {
    let next = prev + period;
    if now > next && now - next > period * max_lag {
        now + period
    } else {
        next
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn period_follows_fps() {
        assert_eq!(FramePacer::new(1000).period(), Duration::from_millis(1));
        assert_eq!(FramePacer::new(60).period(), Duration::from_nanos(16_666_667));
        assert_eq!(FramePacer::new(1).period(), Duration::from_secs(1));
    }

    #[test]
    fn fps_zero_clamped() {
        assert_eq!(FramePacer::new(0).period(), FramePacer::new(1).period());
    }

    /// Кадр отработал быстрее периода → дедлайн по СЕТКЕ, а не от «сейчас».
    #[test]
    fn deadline_is_strict_grid() {
        let t0 = Instant::now();
        let p = Duration::from_millis(16);
        let now = t0 + Duration::from_millis(3);
        assert_eq!(next_deadline(t0, now, p, 4), t0 + p);
    }

    /// Небольшое отставание догоняется: дедлайн остаётся в прошлом, следующий кадр не спит.
    #[test]
    fn small_lag_catches_up() {
        let t0 = Instant::now();
        let p = Duration::from_millis(16);
        let now = t0 + Duration::from_millis(20);
        let d = next_deadline(t0, now, p, 4);
        assert_eq!(d, t0 + p);
        assert!(d < now, "кадр догоняет без сна");
    }

    /// Отставание больше 4 кадров → сетка сброшена, рывка после паузы не будет.
    #[test]
    fn big_lag_resets() {
        let t0 = Instant::now();
        let p = Duration::from_millis(16);
        let now = t0 + Duration::from_millis(200);
        assert_eq!(next_deadline(t0, now, p, 4), now + p);
    }
}
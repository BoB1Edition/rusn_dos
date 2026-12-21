// Ver: 23 File: crate/dos/src/system/clock.rs

use std::time::{SystemTime, UNIX_EPOCH};

use bus::Machine;

use super::DosSystem;

impl DosSystem {
    pub fn guest_clock(&self) -> (i64, u8) {
        let hz = self.machine.cpu_hz() as u64;
        if self.time_config.deterministic {
            let c = self.machine.cycles();
            (
                self.clock_base_secs + (c / hz) as i64,
                ((c % hz) * 100 / hz) as u8,
            )
        } else {
            match SystemTime::now().duration_since(UNIX_EPOCH) {
                Ok(d) => (d.as_secs() as i64, (d.subsec_millis() / 10) as u8),
                Err(_) => (self.clock_base_secs, 0),
            }
        }
    }

    pub fn guest_local_secs(&self) -> (i64, u8) {
        let (s, h) = self.guest_clock();
        (s + (self.filesystem.tz_offset_minutes() as i64) * 60, h)
    }
}

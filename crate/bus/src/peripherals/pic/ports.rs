// Ver: 5 File: crate/bus/src/peripherals/pic/ports.rs

use crate::peripheral::Peripheral;

use super::Pic;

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

// Ver: 4 File: crate/dos/src/interrupts/bios/tty.rs

use std::io::Write;

use bus::peripherals::video::VideoMode;

use super::video::sync_cursor_bda;
use crate::system::DosSystem;

pub fn tty_write(sys: &mut DosSystem, ch: u8) {
    if sys.machine.video.mode == VideoMode::Text80x25 {
        let idx =
            sys.machine.video.cursor_row as usize * 80 + sys.machine.video.cursor_col as usize;
        let attr = (sys.machine.video.text_buffer[idx] >> 8) as u8;
        sys.machine.video.write_tty(ch, attr);
        sync_cursor_bda(sys);
    }
    match ch {
        0x0D => print!("\r"),
        0x0A => print!("\n"),
        0x08 => print!("\x08"),
        c if c >= 0x20 => print!("{}", c as char),
        _ => {}
    }
    std::io::stdout().flush().ok();
}

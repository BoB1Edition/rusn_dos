// Ver: 4 File: crate/dos/src/interrupts/bios/mod.rs
//! BIOS-прерывания: INT 10h (видео), 16h (клавиатура), 15h (A20/память),
//! 1Ah/08h (время/BDA), 12h (память), плюс teletайп-вывод.

mod video;
mod input;
mod memory;
mod clock;
mod tty;

pub use video::handle_int10;
pub use input::handle_int16;
pub use memory::{handle_int15, handle_int12};
pub use clock::{handle_int1a, handle_int08};
pub use tty::tty_write;

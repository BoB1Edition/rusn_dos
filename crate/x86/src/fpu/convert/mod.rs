// Ver: 1 File: crate/x86/src/fpu/convert/mod.rs
//! Конверсия F80 ↔ целые (i16/i32/i64), f32/f64 и BCD (80-бит, 18 цифр).

mod util;
mod int;
mod float;
mod bcd;
#[cfg(test)]
mod tests;

pub use int::{from_i16, from_i32, from_i64, to_i16, to_i32, to_i64};
pub use float::{
    from_f32, from_f32_bits, from_f64, from_f64_bits, to_f32, to_f32_bits, to_f64, to_f64_bits,
};
pub use bcd::{from_bcd, to_bcd, BCD_DIGITS};

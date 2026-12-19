// Ver: 1 File: crate/x86/src/fpu/arith/tests/mod.rs
//! Юнит-тесты арифметики x87, сгруппированные по операциям.

mod basic;
mod mul;
mod div;
mod sqrt;
mod cmp;

use crate::fpu::f80::{EXP_BIAS, F80};

pub(super) fn f64_to_f80(v: f64) -> F80 {
    let bits = v.to_bits();
    let sign = (bits >> 63) & 1 != 0;
    let f64_exp = ((bits >> 52) & 0x7FF) as i32;
    let f64_frac = bits & 0x000F_FFFF_FFFF_FFFF;
    if f64_exp == 0 && f64_frac == 0 {
        return F80::zero(sign);
    }
    if f64_exp == 0x7FF {
        return if f64_frac == 0 {
            F80::infinity(sign)
        } else {
            F80::qnan()
        };
    }
    let mant = (0x0010_0000_0000_0000u64 | f64_frac) << 11;
    let exp = f64_exp - 1023;
    let biased = (exp + EXP_BIAS as i32) as u16;
    F80::from_parts(sign, biased, mant)
}

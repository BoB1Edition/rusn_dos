// Ver: 1 File: crate/x86/src/fpu/convert/bcd.rs

use crate::fpu::f80::{F80, F80Class};

use super::super::arith::ExceptionFlags;
use super::util::{from_u64_mag, normalize};

pub const BCD_DIGITS: usize = 18;

const BCD_LIMIT: u128 = 1_000_000_000_000_000_000;

pub(super) const BCD_ALL_ONES: [u8; 10] = [0xFF; 10];

pub fn from_bcd(bytes: &[u8; 10]) -> (F80, ExceptionFlags) {
    let mut flags = ExceptionFlags::default();
    let sign = bytes[9] & 0x80 != 0;

    let mut mag: u128 = 0;
    let mut place: u128 = 1;
    let mut invalid = false;

    for &b in bytes.iter().take(9) {
        for &nibble in &[b & 0x0F, (b >> 4) & 0x0F] {
            if nibble > 9 {
                invalid = true;
            }
            mag += (nibble as u128) * place;
            place *= 10;
        }
    }

    if invalid {
        flags.invalid = true;
        log::warn!("FBLD: invalid packed BCD digit, bytes={:02X?}", bytes);
    }

    if mag == 0 {
        return (F80::zero(sign), flags);
    }

    (from_u64_mag(sign, mag as u64), flags)
}

pub fn to_bcd(f: F80) -> ([u8; 10], ExceptionFlags) {
    let mut flags = ExceptionFlags::default();

    if f.is_denormal() {
        flags.denormal = true;
    }

    match f.classify() {
        F80Class::Zero => {
            let mut out = [0u8; 10];
            if f.sign() {
                out[9] = 0x80;
            }
            return (out, flags);
        }
        F80Class::Infinity
        | F80Class::PseudoInfinity
        | F80Class::QNaN
        | F80Class::SNaN
        | F80Class::PseudoNaN => {
            flags.invalid = true;
            return (BCD_ALL_ONES, flags);
        }
        _ => {}
    }

    let n = match normalize(&f) {
        Some(n) => n,
        None => {
            flags.invalid = true;
            return (BCD_ALL_ONES, flags);
        }
    };

    // Целая часть магнитуды, усечение к нулю.
    let mag: u128 = if n.exp >= 63 {
        let shift = (n.exp - 63) as u32;
        if shift >= 64 {
            // >= 2^64 > 10^18 — заведомо переполнение.
            flags.invalid = true;
            return (BCD_ALL_ONES, flags);
        }
        (n.mant as u128) << shift
    } else {
        let shift = (63 - n.exp) as u32;
        if shift >= 64 {
            0
        } else {
            (n.mant >> shift) as u128
        }
    };

    if mag >= BCD_LIMIT {
        flags.invalid = true;
        return (BCD_ALL_ONES, flags);
    }

    let mut out = [0u8; 10];
    let mut v = mag;
    for b in out.iter_mut().take(9) {
        let d0 = (v % 10) as u8;
        v /= 10;
        let d1 = (v % 10) as u8;
        v /= 10;
        *b = (d1 << 4) | d0;
    }
    debug_assert_eq!(v, 0, "18 digits must consume the whole magnitude");

    if n.sign {
        out[9] = 0x80;
    }

    (out, flags)
}

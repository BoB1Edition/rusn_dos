// Ver: 1 File: crate/x86/src/fpu/convert/int.rs

use crate::fpu::f80::{F80, F80Class};

use super::super::arith::{ExceptionFlags, RoundingMode};
use super::util::{from_u64_mag, normalize, round_shift, should_increment};

pub fn from_i16(v: i16) -> F80 {
    let sign = v < 0;
    let mag = if sign {
        (v as i128).unsigned_abs() as u64
    } else {
        v as u64
    };
    from_u64_mag(sign, mag)
}

pub fn from_i32(v: i32) -> F80 {
    let sign = v < 0;
    let mag = if sign {
        (v as i128).unsigned_abs() as u64
    } else {
        v as u64
    };
    from_u64_mag(sign, mag)
}

pub fn from_i64(v: i64) -> F80 {
    let sign = v < 0;
    let mag = if sign {
        (v as u64).wrapping_neg()
    } else {
        v as u64
    };
    from_u64_mag(sign, mag)
}

fn indefinite_int(bits: u32) -> i64 {
    let min_val = 1i128 << (bits - 1);
    (-(min_val)) as i64
}

fn to_int_generic(f: F80, bits: u32, rm: RoundingMode) -> (i64, ExceptionFlags) {
    let mut flags = ExceptionFlags::default();

    if f.is_denormal() {
        flags.denormal = true;
    }

    match normalize(&f) {
        None => {
            if f.classify() == F80Class::Zero {
                return (0, flags);
            }

            flags.invalid = true;
            (indefinite_int(bits), flags)
        }
        Some(n) => {
            let mag: u128;
            let inexact;

            if n.exp >= 63 {
                let shift = (n.exp - 63) as u32;
                if shift >= 128 {
                    flags.invalid = true;
                    return (indefinite_int(bits), flags);
                }
                mag = (n.mant as u128) << shift;
                inexact = false;
            } else {
                let shift = (63 - n.exp) as u32;
                let (q, guard, round, sticky, any_lost) = round_shift(n.mant as u128, shift);

                let inc = should_increment(q, guard, round, sticky, any_lost, n.sign, rm);
                mag = q + (inc as u128);
                inexact = any_lost;
            }

            if inexact {
                flags.precision = true;
            }

            let max_pos = (1u128 << (bits - 1)) - 1;
            let max_neg_mag = 1u128 << (bits - 1);

            let ok = if n.sign {
                mag <= max_neg_mag
            } else {
                mag <= max_pos
            };

            if !ok {
                flags.invalid = true;
                return (indefinite_int(bits), flags);
            }

            let signed = if n.sign { -(mag as i128) } else { mag as i128 };

            (signed as i64, flags)
        }
    }
}

pub fn to_i16(f: F80, rm: RoundingMode) -> (i16, ExceptionFlags) {
    let (v, flags) = to_int_generic(f, 16, rm);
    (v as i16, flags)
}

pub fn to_i32(f: F80, rm: RoundingMode) -> (i32, ExceptionFlags) {
    let (v, flags) = to_int_generic(f, 32, rm);
    (v as i32, flags)
}

pub fn to_i64(f: F80, rm: RoundingMode) -> (i64, ExceptionFlags) {
    to_int_generic(f, 64, rm)
}

// Ver: 1 File: crate/x86/src/fpu/arith/integer.rs

use crate::fpu::f80::{EXP_BIAS, F80};

use super::types::{ExceptionFlags, RoundingMode};
use super::util::{shift_right_grs, unpack, UnpackedKind};

pub fn round_to_integer(a: F80, rm: RoundingMode) -> (F80, ExceptionFlags) {
    let mut flags = ExceptionFlags::default();
    let ua = unpack(&a);

    match ua.kind {
        UnpackedKind::Zero => return (F80::zero(ua.sign), flags),
        UnpackedKind::Inf => return (F80::infinity(ua.sign), flags),
        UnpackedKind::QNaN => return (F80::qnan(), flags),
        UnpackedKind::SNaN => {
            flags.invalid = true;
            return (F80::qnan(), flags);
        }
        UnpackedKind::Normal => {}
    }

    if a.is_denormal() {
        flags.denormal = true;
    }
    if ua.exp >= 63 {
        return (a, flags);
    }

    let shift = (63 - ua.exp) as u32;
    if shift >= 64 {
        let result = match rm {
            RoundingMode::NearestEven => {
                if ua.exp == -1 && ua.mant != (1u64 << 63) {
                    F80::one(ua.sign)
                } else {
                    F80::zero(ua.sign)
                }
            }
            RoundingMode::Down => {
                if ua.sign {
                    F80::one(true)
                } else {
                    F80::zero(ua.sign)
                }
            }
            RoundingMode::Up => {
                if ua.sign {
                    F80::zero(ua.sign)
                } else {
                    F80::one(false)
                }
            }
            RoundingMode::TowardZero => F80::zero(ua.sign),
        };
        flags.precision = true;
        return (result, flags);
    }

    let (int_part, guard, round, sticky) = shift_right_grs(ua.mant as u128, shift);
    let any_lost = guard || round || sticky;
    if any_lost {
        flags.precision = true;
    }

    let increment = match rm {
        RoundingMode::NearestEven => guard && (round || sticky || (int_part & 1 != 0)),
        RoundingMode::Down => ua.sign && any_lost,
        RoundingMode::Up => !ua.sign && any_lost,
        RoundingMode::TowardZero => false,
    };

    let mut int_val = int_part;
    if increment {
        int_val += 1;
    }

    if int_val == 0 {
        return (F80::zero(ua.sign), flags);
    }
    let int_u64 = int_val as u64;
    let lz = int_u64.leading_zeros() as i32;
    let mant = int_u64 << lz;
    let exp = 63 - lz;
    let biased = EXP_BIAS as i32 + exp;
    (F80::from_parts(ua.sign, biased as u16, mant), flags)
}

// Ver: 1 File: crate/x86/src/fpu/convert/util.rs

use crate::fpu::f80::{EXP_BIAS, F80, F80Class};

use super::super::arith::RoundingMode;

#[derive(Clone, Copy, Debug)]
pub(super) struct Norm {
    pub(super) sign: bool,
    pub(super) exp: i32,
    pub(super) mant: u64,
}

pub(super) fn normalize(f: &F80) -> Option<Norm> {
    match f.classify() {
        F80Class::Zero
        | F80Class::Infinity
        | F80Class::QNaN
        | F80Class::SNaN
        | F80Class::PseudoInfinity
        | F80Class::PseudoNaN => None,
        _ => {
            let mant0 = f.mant;
            if mant0 == 0 {
                return None;
            }

            let biased = f.biased_exp() as i32;
            let raw_exp = if biased == 0 {
                1 - EXP_BIAS as i32
            } else {
                biased - EXP_BIAS as i32
            };

            let lz = mant0.leading_zeros() as i32;
            let mant = mant0 << lz;

            let exp = raw_exp - lz;

            Some(Norm {
                sign: f.sign(),
                exp,
                mant,
            })
        }
    }
}

pub(super) fn round_shift(x: u128, shift: u32) -> (u128, bool, bool, bool, bool) {
    if shift == 0 {
        return (x, false, false, false, false);
    }

    if shift >= 128 {
        return (0, false, false, x != 0, x != 0);
    }

    let q = x >> shift;
    let mask = if shift == 128 {
        u128::MAX
    } else {
        (1u128 << shift) - 1
    };
    let rem = x & mask;

    let guard = ((x >> (shift - 1)) & 1) != 0;
    let round = if shift >= 2 {
        ((x >> (shift - 2)) & 1) != 0
    } else {
        false
    };
    let sticky = if shift >= 3 {
        (x & ((1u128 << (shift - 2)) - 1)) != 0
    } else {
        false
    };

    (q, guard, round, sticky, rem != 0)
}

pub(super) fn should_increment(
    q: u128,
    guard: bool,
    round: bool,
    sticky: bool,
    any_lost: bool,
    sign: bool,
    rm: RoundingMode,
) -> bool {
    match rm {
        RoundingMode::NearestEven => guard && (round || sticky || (q & 1) != 0),
        RoundingMode::Down => sign && any_lost,
        RoundingMode::Up => !sign && any_lost,
        RoundingMode::TowardZero => false,
    }
}

pub(super) fn from_u64_mag(sign: bool, mag: u64) -> F80 {
    if mag == 0 {
        return F80::zero(sign);
    }

    let lz = mag.leading_zeros() as i32;
    let mant = mag << lz;

    let exp = 63 - lz;
    let biased = EXP_BIAS as i32 + exp;

    F80::from_parts(sign, biased as u16, mant)
}

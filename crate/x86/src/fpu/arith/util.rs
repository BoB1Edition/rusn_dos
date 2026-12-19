// Ver: 1 File: crate/x86/src/fpu/arith/util.rs

use crate::fpu::f80::{EXP_BIAS, EXP_MAX, F80, F80Class};

use super::types::{ExceptionFlags, RoundingMode};

const MIN_NORMAL_EXP: i32 = 1 - EXP_BIAS as i32;
const MAX_NORMAL_EXP: i32 = (EXP_MAX as i32 - 1) - EXP_BIAS as i32;

#[derive(Clone, Copy, Debug)]
pub(super) struct Unpacked {
    pub(super) sign: bool,
    pub(super) exp: i32,
    pub(super) mant: u64,
    pub(super) kind: UnpackedKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum UnpackedKind {
    Zero,
    Normal,
    Inf,
    QNaN,
    SNaN,
}

pub(super) fn unpack(f: &F80) -> Unpacked {
    let sign = f.sign();
    let biased_exp = f.biased_exp();
    let mant = f.mant;

    match f.classify() {
        F80Class::Zero => Unpacked {
            sign,
            exp: 0,
            mant: 0,
            kind: UnpackedKind::Zero,
        },
        F80Class::Infinity | F80Class::PseudoInfinity => Unpacked {
            sign,
            exp: 0,
            mant: 0,
            kind: UnpackedKind::Inf,
        },
        F80Class::QNaN | F80Class::PseudoNaN => Unpacked {
            sign,
            exp: 0,
            mant,
            kind: UnpackedKind::QNaN,
        },
        F80Class::SNaN => Unpacked {
            sign,
            exp: 0,
            mant,
            kind: UnpackedKind::SNaN,
        },
        _ => {
            if mant == 0 {
                return Unpacked {
                    sign,
                    exp: 0,
                    mant: 0,
                    kind: UnpackedKind::Zero,
                };
            }
            let lz = mant.leading_zeros() as i32;
            let norm_mant = mant << lz;
            let base_exp = if biased_exp == 0 {
                1 - EXP_BIAS as i32
            } else {
                biased_exp as i32 - EXP_BIAS as i32
            };
            let exp = base_exp - lz;
            Unpacked {
                sign,
                exp,
                mant: norm_mant,
                kind: UnpackedKind::Normal,
            }
        }
    }
}

pub(super) fn shift_right_sticky(sig: u128, shift: u32) -> (u128, bool) {
    if shift == 0 {
        return (sig, false);
    }
    if shift >= 128 {
        return (0, sig != 0);
    }
    let lost = sig & ((1u128 << shift) - 1);
    (sig >> shift, lost != 0)
}

pub(super) fn shift_right_grs(sig: u128, n: u32) -> (u128, bool, bool, bool) {
    if n == 0 {
        return (sig, false, false, false);
    }
    if n >= 128 {
        return (0, false, false, sig != 0);
    }
    let result = sig >> n;
    let guard = ((sig >> (n - 1)) & 1) != 0;
    let round = if n >= 2 {
        ((sig >> (n - 2)) & 1) != 0
    } else {
        false
    };
    let sticky = if n >= 3 {
        (sig & ((1u128 << (n - 2)) - 1)) != 0
    } else {
        false
    };
    (result, guard, round, sticky)
}

pub(super) fn round_pack(
    sign: bool,
    mut exp: i32,
    mut sig: u128,
    sticky: bool,
    rm: RoundingMode,
    flags: &mut ExceptionFlags,
) -> F80 {
    if sig == 0 {
        let zero_sign = rm == RoundingMode::Down && sign;
        return F80::zero(zero_sign);
    }

    let lz = sig.leading_zeros() as i32;
    sig <<= lz;
    exp -= lz;

    let mut f80_exp = exp + 1;

    let mut sig64 = (sig >> 64) as u64;
    let guard = ((sig >> 63) & 1) != 0;
    let round_bit = ((sig >> 62) & 1) != 0;
    let sticky_bits = (sig & ((1u128 << 62) - 1)) != 0;
    let any_lost = guard || round_bit || sticky_bits || sticky;

    let increment = match rm {
        RoundingMode::NearestEven => {
            guard && (round_bit || sticky_bits || sticky || (sig64 & 1 != 0))
        }
        RoundingMode::Down => sign && any_lost,
        RoundingMode::Up => !sign && any_lost,
        RoundingMode::TowardZero => false,
    };

    if increment {
        if sig64 == u64::MAX {
            sig64 = 1 << 63;
            f80_exp += 1;
        } else {
            sig64 += 1;
        }
    }
    if any_lost {
        flags.precision = true;
    }

    if f80_exp > MAX_NORMAL_EXP {
        flags.overflow = true;
        flags.precision = true;
        let to_inf = match rm {
            RoundingMode::NearestEven => true,
            RoundingMode::Down => sign,
            RoundingMode::Up => !sign,
            RoundingMode::TowardZero => false,
        };
        return if to_inf {
            F80::infinity(sign)
        } else {
            F80::from_parts(sign, EXP_MAX - 1, u64::MAX)
        };
    }

    if f80_exp < MIN_NORMAL_EXP {
        let shift = (MIN_NORMAL_EXP - f80_exp) as u32 + 64;
        let (shifted, d_guard, d_round, d_sticky_bits) = shift_right_grs(sig, shift);
        let mut denorm_mant = shifted as u64;
        let d_any_lost = d_guard || d_round || d_sticky_bits || sticky;

        let d_increment = match rm {
            RoundingMode::NearestEven => {
                d_guard && (d_round || d_sticky_bits || sticky || (denorm_mant & 1 != 0))
            }
            RoundingMode::Down => sign && d_any_lost,
            RoundingMode::Up => !sign && d_any_lost,
            RoundingMode::TowardZero => false,
        };

        if d_increment {
            denorm_mant = denorm_mant.wrapping_add(1);
        }
        if d_any_lost {
            flags.precision = true;
            flags.underflow = true;
        }

        return if denorm_mant & (1 << 63) != 0 {
            F80::from_parts(sign, 1, denorm_mant)
        } else {
            F80::from_parts(sign, 0, denorm_mant)
        };
    }

    let biased = (f80_exp + EXP_BIAS as i32) as u16;
    F80::from_parts(sign, biased, sig64)
}

pub(super) fn round_single(u: &Unpacked, rm: RoundingMode, flags: &mut ExceptionFlags) -> F80 {
    if u.kind == UnpackedKind::Zero {
        return F80::zero(u.sign);
    }
    let sig = (u.mant as u128) << 63;
    round_pack(u.sign, u.exp, sig, false, rm, flags)
}

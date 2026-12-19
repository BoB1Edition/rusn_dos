// Ver: 1 File: crate/x86/src/fpu/arith/basic.rs

use crate::fpu::f80::{EXP_BIAS, F80};

use super::types::{ExceptionFlags, RoundingMode};
use super::util::{round_pack, round_single, shift_right_sticky, unpack, UnpackedKind};

pub fn add(a: F80, b: F80, rm: RoundingMode) -> (F80, ExceptionFlags) {
    let mut flags = ExceptionFlags::default();
    let ua = unpack(&a);
    let ub = unpack(&b);

    let a_nan = matches!(ua.kind, UnpackedKind::QNaN | UnpackedKind::SNaN);
    let b_nan = matches!(ub.kind, UnpackedKind::QNaN | UnpackedKind::SNaN);
    if a_nan || b_nan {
        if ua.kind == UnpackedKind::SNaN || ub.kind == UnpackedKind::SNaN {
            flags.invalid = true;
        }
        return (F80::qnan(), flags);
    }

    match (ua.kind, ub.kind) {
        (UnpackedKind::Inf, UnpackedKind::Inf) => {
            if ua.sign != ub.sign {
                flags.invalid = true;
                return (F80::qnan(), flags);
            }
            return (F80::infinity(ua.sign), flags);
        }
        (UnpackedKind::Inf, _) => return (F80::infinity(ua.sign), flags),
        (_, UnpackedKind::Inf) => return (F80::infinity(ub.sign), flags),
        _ => {}
    }

    match (ua.kind, ub.kind) {
        (UnpackedKind::Zero, UnpackedKind::Zero) => {
            let sign = if rm == RoundingMode::Down {
                ua.sign || ub.sign
            } else {
                ua.sign && ub.sign
            };
            return (F80::zero(sign), flags);
        }
        (UnpackedKind::Zero, _) => {
            if b.is_denormal() {
                flags.denormal = true;
            }
            return (round_single(&ub, rm, &mut flags), flags);
        }
        (_, UnpackedKind::Zero) => {
            if a.is_denormal() {
                flags.denormal = true;
            }
            return (round_single(&ua, rm, &mut flags), flags);
        }
        _ => {}
    }

    if a.is_denormal() || b.is_denormal() {
        flags.denormal = true;
    }

    let mut a_sig = (ua.mant as u128) << 63;
    let mut b_sig = (ub.mant as u128) << 63;
    let mut a_exp = ua.exp;
    let mut b_exp = ub.exp;
    let mut a_sign = ua.sign;
    let mut b_sign = ub.sign;

    if a_exp < b_exp {
        std::mem::swap(&mut a_sig, &mut b_sig);
        std::mem::swap(&mut a_exp, &mut b_exp);
        std::mem::swap(&mut a_sign, &mut b_sign);
    }
    let d = (a_exp - b_exp) as u32;
    let (shifted, sticky) = shift_right_sticky(b_sig, d);
    b_sig = shifted;

    let (result_sign, result_sig) = if a_sign == b_sign {
        (a_sign, a_sig + b_sig)
    } else if a_sig >= b_sig {
        (a_sign, a_sig - b_sig)
    } else {
        (b_sign, b_sig - a_sig)
    };

    if result_sig == 0 {
        let zero_sign = rm == RoundingMode::Down;
        return (F80::zero(zero_sign), flags);
    }

    let result = round_pack(result_sign, a_exp, result_sig, sticky, rm, &mut flags);
    (result, flags)
}

pub fn neg(f: F80) -> F80 {
    F80::from_parts(!f.sign(), f.biased_exp(), f.mant)
}

pub fn sub(a: F80, b: F80, rm: RoundingMode) -> (F80, ExceptionFlags) {
    add(a, neg(b), rm)
}

pub fn mul(a: F80, b: F80, rm: RoundingMode) -> (F80, ExceptionFlags) {
    let mut flags = ExceptionFlags::default();
    let ua = unpack(&a);
    let ub = unpack(&b);

    let a_nan = matches!(ua.kind, UnpackedKind::QNaN | UnpackedKind::SNaN);
    let b_nan = matches!(ub.kind, UnpackedKind::QNaN | UnpackedKind::SNaN);
    if a_nan || b_nan {
        if ua.kind == UnpackedKind::SNaN || ub.kind == UnpackedKind::SNaN {
            flags.invalid = true;
        }
        return (F80::qnan(), flags);
    }

    match (ua.kind, ub.kind) {
        (UnpackedKind::Inf, UnpackedKind::Zero) | (UnpackedKind::Zero, UnpackedKind::Inf) => {
            flags.invalid = true;
            return (F80::qnan(), flags);
        }
        (UnpackedKind::Inf, _) | (_, UnpackedKind::Inf) => {
            return (F80::infinity(ua.sign ^ ub.sign), flags);
        }
        (UnpackedKind::Zero, _) | (_, UnpackedKind::Zero) => {
            return (F80::zero(ua.sign ^ ub.sign), flags);
        }
        _ => {}
    }

    if a.is_denormal() || b.is_denormal() {
        flags.denormal = true;
    }

    let product = (ua.mant as u128) * (ub.mant as u128);

    let exp = ua.exp + ub.exp;

    let result = round_pack(ua.sign ^ ub.sign, exp, product, false, rm, &mut flags);
    (result, flags)
}

fn first_frac_bit(r: u128, d: u128) -> (bool, u128) {
    let twice = r << 1;
    if twice >= d {
        (true, twice - d)
    } else {
        (false, twice)
    }
}

pub fn div(a: F80, b: F80, rm: RoundingMode) -> (F80, ExceptionFlags) {
    let mut flags = ExceptionFlags::default();
    let ua = unpack(&a);
    let ub = unpack(&b);

    let a_nan = matches!(ua.kind, UnpackedKind::QNaN | UnpackedKind::SNaN);
    let b_nan = matches!(ub.kind, UnpackedKind::QNaN | UnpackedKind::SNaN);
    if a_nan || b_nan {
        if ua.kind == UnpackedKind::SNaN || ub.kind == UnpackedKind::SNaN {
            flags.invalid = true;
        }
        return (F80::qnan(), flags);
    }

    let sign = ua.sign ^ ub.sign;

    if ua.kind == UnpackedKind::Inf && ub.kind == UnpackedKind::Inf {
        flags.invalid = true;
        return (F80::qnan(), flags);
    }
    if ua.kind == UnpackedKind::Inf {
        return (F80::infinity(sign), flags);
    }
    if ub.kind == UnpackedKind::Inf {
        return (F80::zero(sign), flags);
    }
    if ua.kind == UnpackedKind::Zero && ub.kind == UnpackedKind::Zero {
        flags.invalid = true;
        return (F80::qnan(), flags);
    }
    if ub.kind == UnpackedKind::Zero {
        flags.div_zero = true;
        return (F80::infinity(sign), flags);
    }
    if ua.kind == UnpackedKind::Zero {
        return (F80::zero(sign), flags);
    }

    if a.is_denormal() || b.is_denormal() {
        flags.denormal = true;
    }

    let dividend = ua.mant;
    let divisor = ub.mant;

    let num = (dividend as u128) << 64;
    let q = num / (divisor as u128);
    let r = num % (divisor as u128);

    let (sig64, mut guard, exp_adjust) = if q >= (1u128 << 64) {
        ((q >> 1) as u64, (q & 1) != 0, 0i32)
    } else {
        (q as u64, false, -1i32)
    };

    let divisor128 = divisor as u128;
    let (round, sticky) = if exp_adjust == 0 {
        let (round_bit, rem) = first_frac_bit(r, divisor128);
        (round_bit, rem != 0)
    } else {
        let (g, rem1) = first_frac_bit(r, divisor128);
        guard = g;
        let (round_bit, rem2) = first_frac_bit(rem1, divisor128);
        (round_bit, rem2 != 0)
    };

    let sig = ((sig64 as u128) << 64) | ((guard as u128) << 63) | ((round as u128) << 62);

    let exp = ua.exp - ub.exp - 1 + exp_adjust;

    let result = round_pack(sign, exp, sig, sticky, rm, &mut flags);
    (result, flags)
}

fn isqrt_u128(n: u128) -> u64 {
    if n == 0 {
        return 0;
    }
    let mut x = n;
    let mut result = 0u128;
    let mut bit = 1u128 << 126;
    while bit > n {
        bit >>= 2;
    }
    while bit != 0 {
        if x >= result + bit {
            x -= result + bit;
            result = (result >> 1) + bit;
        } else {
            result >>= 1;
        }
        bit >>= 2;
    }
    result as u64
}

pub fn sqrt(a: F80, rm: RoundingMode) -> (F80, ExceptionFlags) {
    let mut flags = ExceptionFlags::default();
    let ua = unpack(&a);

    match ua.kind {
        UnpackedKind::QNaN => return (F80::qnan(), flags),
        UnpackedKind::SNaN => {
            flags.invalid = true;
            return (F80::qnan(), flags);
        }
        UnpackedKind::Inf => {
            if ua.sign {
                flags.invalid = true;
                return (F80::qnan(), flags);
            }
            return (F80::infinity(false), flags);
        }
        UnpackedKind::Zero => {
            return (F80::zero(ua.sign), flags);
        }
        UnpackedKind::Normal => {}
    }

    if ua.sign {
        flags.invalid = true;
        return (F80::qnan(), flags);
    }

    if a.is_denormal() {
        flags.denormal = true;
    }

    let mant = ua.mant;
    let e = ua.exp - 63;

    let (n, mut result_exp) = if e & 1 == 0 {
        ((mant as u128) << 64, e / 2 + 31)
    } else {
        ((mant as u128) << 63, (e - 1) / 2 + 32)
    };

    let q = isqrt_u128(n);
    let q2 = (q as u128) * (q as u128);
    let r = n - q2;

    let mut result_mant = q;
    if r > 0 {
        flags.precision = true;
        let increment = match rm {
            RoundingMode::NearestEven => r > (q as u128),
            RoundingMode::Up => true,
            RoundingMode::Down => false,
            RoundingMode::TowardZero => false,
        };
        if increment {
            if result_mant == u64::MAX {
                result_mant = 1 << 63;
                result_exp += 1;
            } else {
                result_mant += 1;
            }
        }
    }

    let biased = (result_exp + EXP_BIAS as i32) as u16;
    (F80::from_parts(false, biased, result_mant), flags)
}

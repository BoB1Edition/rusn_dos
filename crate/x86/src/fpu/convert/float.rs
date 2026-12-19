// Ver: 1 File: crate/x86/src/fpu/convert/float.rs

use crate::fpu::f80::{EXP_BIAS, EXP_MAX, F80, F80Class};

use super::super::arith::{ExceptionFlags, RoundingMode};
use super::util::{normalize, round_shift, should_increment};

fn from_sig_exp2(sign: bool, sig: u64, exp2: i32) -> F80 {
    if sig == 0 {
        return F80::zero(sign);
    }

    let lz = sig.leading_zeros() as i32;
    let mant = sig << lz;

    let exp = exp2 - lz + 63;
    let biased = EXP_BIAS as i32 + exp;

    F80::from_parts(sign, biased as u16, mant)
}

pub fn from_f32_bits(bits: u32) -> F80 {
    let sign = (bits >> 31) & 1 != 0;
    let exp = ((bits >> 23) & 0xFF) as i32;
    let frac = (bits & 0x007F_FFFF) as u64;

    if exp == 0 {
        if frac == 0 {
            return F80::zero(sign);
        }
        return from_sig_exp2(sign, frac, -149);
    }

    if exp == 0xFF {
        if frac == 0 {
            return F80::infinity(sign);
        }

        let quiet = (frac >> 22) & 1 != 0;
        let payload = frac & 0x003F_FFFF;
        let f80_frac = if quiet { 1u64 << 62 } else { 0 } | (payload << 40);
        return F80::from_parts(sign, EXP_MAX, (1u64 << 63) | f80_frac);
    }

    let sig = (1u64 << 23) | frac;
    let exp2 = exp - 127 - 23;
    from_sig_exp2(sign, sig, exp2)
}

pub fn from_f64_bits(bits: u64) -> F80 {
    let sign = (bits >> 63) & 1 != 0;
    let exp = ((bits >> 52) & 0x7FF) as i32;
    let frac = bits & 0x000F_FFFF_FFFF_FFFF;

    if exp == 0 {
        if frac == 0 {
            return F80::zero(sign);
        }
        return from_sig_exp2(sign, frac, -1074);
    }

    if exp == 0x7FF {
        if frac == 0 {
            return F80::infinity(sign);
        }

        let quiet = (frac >> 51) & 1 != 0;
        let payload = frac & 0x0007_FFFF_FFFF_FFFF;
        let f80_frac = if quiet { 1u64 << 62 } else { 0 } | (payload << 11);
        return F80::from_parts(sign, EXP_MAX, (1u64 << 63) | f80_frac);
    }

    let sig = (1u64 << 52) | frac;
    let exp2 = exp - 1023 - 52;
    from_sig_exp2(sign, sig, exp2)
}

#[inline]
pub fn from_f32(v: f32) -> F80 {
    from_f32_bits(v.to_bits())
}

#[inline]
pub fn from_f64(v: f64) -> F80 {
    from_f64_bits(v.to_bits())
}

fn overflow_to_binary(
    sign: bool,
    exp_bits: u32,
    frac_bits: u32,
    rm: RoundingMode,
    flags: &mut ExceptionFlags,
) -> u64 {
    flags.overflow = true;
    flags.precision = true;

    let total_bits = exp_bits + frac_bits + 1;
    let sign_shift = total_bits - 1;
    let max_biased = (1u32 << exp_bits) - 2;
    let inf_biased = (1u32 << exp_bits) - 1;
    let frac_mask = (1u128 << frac_bits) - 1;

    let to_inf = match rm {
        RoundingMode::NearestEven => true,
        RoundingMode::TowardZero => false,
        RoundingMode::Up => !sign,
        RoundingMode::Down => sign,
    };

    let exp_field = if to_inf { inf_biased } else { max_biased };
    let frac = if to_inf { 0 } else { frac_mask as u64 };

    ((sign as u64) << sign_shift) | ((exp_field as u64) << frac_bits) | frac
}

fn nan_to_binary(f: &F80, exp_bits: u32, frac_bits: u32, flags: &mut ExceptionFlags) -> u64 {
    let sign = f.sign();
    let cls = f.classify();

    if cls == F80Class::SNaN || cls == F80Class::PseudoNaN {
        flags.invalid = true;
    }

    let total_bits = exp_bits + frac_bits + 1;
    let sign_shift = total_bits - 1;
    let inf_biased = (1u32 << exp_bits) - 1;
    let quiet_bit = 1u64 << (frac_bits - 1);
    let payload_bits = frac_bits - 1;

    let src_payload = f.fraction();
    let shift = 62 - payload_bits;
    let mut payload = (src_payload >> shift) & ((1u64 << payload_bits) - 1);
    if payload == 0 {
        payload = 1;
    }

    ((sign as u64) << sign_shift) | ((inf_biased as u64) << frac_bits) | quiet_bit | payload
}

fn to_binary_generic(
    f: F80,
    exp_bits: u32,
    frac_bits: u32,
    bias: i32,
    rm: RoundingMode,
) -> (u64, ExceptionFlags) {
    let mut flags = ExceptionFlags::default();

    if f.is_denormal() {
        flags.denormal = true;
    }

    let total_bits = exp_bits + frac_bits + 1;
    let sign_shift = total_bits - 1;
    let max_biased = (1u32 << exp_bits) - 2;
    let frac_mask = (1u128 << frac_bits) - 1;
    let min_normal_sig = 1u128 << frac_bits;
    let max_normal_sig = 1u128 << (frac_bits + 1);

    match f.classify() {
        F80Class::Zero => {
            return (((f.sign() as u64) << sign_shift), flags);
        }
        F80Class::Infinity | F80Class::PseudoInfinity => {
            let exp_field = max_biased + 1;
            return (
                ((f.sign() as u64) << sign_shift) | ((exp_field as u64) << frac_bits),
                flags,
            );
        }
        F80Class::QNaN | F80Class::SNaN | F80Class::PseudoNaN => {
            let bits = nan_to_binary(&f, exp_bits, frac_bits, &mut flags);
            return (bits, flags);
        }
        _ => {}
    }

    let n = match normalize(&f) {
        Some(n) => n,
        None => {
            return (((f.sign() as u64) << sign_shift), flags);
        }
    };

    let emin = 1 - bias;
    let emax = max_biased as i32 - bias;

    if n.exp > emax {
        let bits = overflow_to_binary(n.sign, exp_bits, frac_bits, rm, &mut flags);
        return (bits, flags);
    }

    let normal_shift = 63 - frac_bits;

    if n.exp < emin {
        let extra = (emin - n.exp) as u32;
        let shift = normal_shift + extra;

        let (q, guard, round, sticky, any_lost) = round_shift(n.mant as u128, shift);
        let inc = should_increment(q, guard, round, sticky, any_lost, n.sign, rm);
        let sig = q + (inc as u128);
        let inexact = any_lost;

        if sig >= min_normal_sig {
            if inexact {
                flags.precision = true;
            }
            let exp_field = 1u64;
            let frac = 0u64;
            let bits = ((n.sign as u64) << sign_shift) | (exp_field << frac_bits) | frac;
            return (bits, flags);
        }

        if inexact {
            flags.underflow = true;
            flags.precision = true;
        }

        let exp_field = 0u64;
        let frac = (sig & frac_mask) as u64;
        let bits = ((n.sign as u64) << sign_shift) | (exp_field << frac_bits) | frac;
        return (bits, flags);
    }

    let shift = normal_shift;
    let (q, guard, round, sticky, any_lost) = round_shift(n.mant as u128, shift);
    let inc = should_increment(q, guard, round, sticky, any_lost, n.sign, rm);
    let mut sig = q + (inc as u128);
    let inexact = any_lost;

    let mut exp = n.exp;

    if sig >= max_normal_sig {
        sig = min_normal_sig;
        exp += 1;

        if exp > emax {
            let bits = overflow_to_binary(n.sign, exp_bits, frac_bits, rm, &mut flags);
            return (bits, flags);
        }
    }

    if inexact {
        flags.precision = true;
    }

    let exp_field = (exp + bias) as u64;
    let frac = (sig & frac_mask) as u64;

    let bits = ((n.sign as u64) << sign_shift) | (exp_field << frac_bits) | frac;

    (bits, flags)
}

pub fn to_f64_bits(f: F80, rm: RoundingMode) -> (u64, ExceptionFlags) {
    to_binary_generic(f, 11, 52, 1023, rm)
}

pub fn to_f32_bits(f: F80, rm: RoundingMode) -> (u32, ExceptionFlags) {
    let (bits, flags) = to_binary_generic(f, 8, 23, 127, rm);
    (bits as u32, flags)
}

#[inline]
pub fn to_f64(f: F80, rm: RoundingMode) -> (f64, ExceptionFlags) {
    let (bits, flags) = to_f64_bits(f, rm);
    (f64::from_bits(bits), flags)
}

#[inline]
pub fn to_f32(f: F80, rm: RoundingMode) -> (f32, ExceptionFlags) {
    let (bits, flags) = to_f32_bits(f, rm);
    (f32::from_bits(bits), flags)
}

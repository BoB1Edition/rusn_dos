// Ver: 1 File: crate/x86/src/fpu/convert/tests.rs

use crate::fpu::f80::{EXP_BIAS, F80, F80Class};
use crate::fpu::arith::RoundingMode;
use crate::fpu::{arith::{cmp, mul}, neg};

use super::super::arith::CmpResult;
use super::bcd::BCD_ALL_ONES;
use super::*;

const F32_ONE: u32 = 0x3F80_0000;
const F32_HALF: u32 = 0x3F00_0000;
const F32_1_5: u32 = 0x3FC0_0000;
const F32_NEG_1_5: u32 = 0xBFC0_0000;
const F64_ONE: u64 = 0x3FF0_0000_0000_0000;

#[test]
fn test_from_i32_zero() {
    let f = from_i32(0);
    assert_eq!(f.classify(), F80Class::Zero);
}

#[test]
fn test_from_i32_one() {
    let f = from_i32(1);
    assert_eq!(f, F80::one(false));
}

#[test]
fn test_from_i32_minus_one() {
    let f = from_i32(-1);
    assert_eq!(f, F80::one(true));
}

#[test]
fn test_from_i32_roundtrip() {
    for v in [-1000i32, -1, 0, 1, 12345, i32::MIN, i32::MAX] {
        let f = from_i32(v);
        let (back, flags) = to_i32(f, RoundingMode::TowardZero);
        assert_eq!(back, v, "roundtrip failed for {}", v);
        assert!(!flags.invalid);
    }
}

#[test]
fn test_from_i64_min_roundtrip() {
    let v = i64::MIN;
    let f = from_i64(v);
    let (back, flags) = to_i64(f, RoundingMode::TowardZero);
    assert_eq!(back, v);
    assert!(!flags.invalid);
}

#[test]
fn test_to_i32_overflow() {
    let f = from_i64(1i64 << 31);
    let (v, flags) = to_i32(f, RoundingMode::TowardZero);
    assert!(flags.invalid);
    assert_eq!(v, i32::MIN);
}

#[test]
fn test_round_1_5_nearest_even() {
    let f = from_f32_bits(F32_1_5);
    let (v, _) = to_i32(f, RoundingMode::NearestEven);
    assert_eq!(v, 2);
}

#[test]
fn test_round_1_5_toward_zero() {
    let f = from_f32_bits(F32_1_5);
    let (v, _) = to_i32(f, RoundingMode::TowardZero);
    assert_eq!(v, 1);
}

#[test]
fn test_round_1_5_up() {
    let f = from_f32_bits(F32_1_5);
    let (v, _) = to_i32(f, RoundingMode::Up);
    assert_eq!(v, 2);
}

#[test]
fn test_round_1_5_down() {
    let f = from_f32_bits(F32_1_5);
    let (v, _) = to_i32(f, RoundingMode::Down);
    assert_eq!(v, 1);
}

#[test]
fn test_round_neg_1_5_nearest_even() {
    let f = from_f32_bits(F32_NEG_1_5);
    let (v, _) = to_i32(f, RoundingMode::NearestEven);
    assert_eq!(v, -2);
}

#[test]
fn test_round_neg_1_5_toward_zero() {
    let f = from_f32_bits(F32_NEG_1_5);
    let (v, _) = to_i32(f, RoundingMode::TowardZero);
    assert_eq!(v, -1);
}

#[test]
fn test_round_neg_1_5_up() {
    let f = from_f32_bits(F32_NEG_1_5);
    let (v, _) = to_i32(f, RoundingMode::Up);
    assert_eq!(v, -1);
}

#[test]
fn test_round_neg_1_5_down() {
    let f = from_f32_bits(F32_NEG_1_5);
    let (v, _) = to_i32(f, RoundingMode::Down);
    assert_eq!(v, -2);
}

#[test]
fn test_from_f32_one() {
    let f = from_f32_bits(F32_ONE);
    assert_eq!(f, F80::one(false));
}

#[test]
fn test_from_f32_half() {
    let f = from_f32_bits(F32_HALF);
    // 0.5 = 2^-1 => exp field = -1, biased = 16382, mant = 2^63
    let expected = F80::from_parts(false, EXP_BIAS as u16 - 1, 1u64 << 63);
    assert_eq!(f, expected);
}

#[test]
fn test_to_f64_one() {
    let f = F80::one(false);
    let (bits, flags) = to_f64_bits(f, RoundingMode::NearestEven);
    assert_eq!(bits, F64_ONE);
    assert!(!flags.invalid);
    assert!(!flags.precision);
}

#[test]
fn test_to_f32_one() {
    let f = F80::one(false);
    let (bits, flags) = to_f32_bits(f, RoundingMode::NearestEven);
    assert_eq!(bits, F32_ONE);
    assert!(!flags.invalid);
    assert!(!flags.precision);
}

#[test]
fn test_f32_roundtrip_one() {
    let f = from_f32_bits(F32_ONE);
    let (bits, _) = to_f32_bits(f, RoundingMode::NearestEven);
    assert_eq!(bits, F32_ONE);
}

#[test]
fn test_f32_roundtrip_half() {
    let f = from_f32_bits(F32_HALF);
    let (bits, _) = to_f32_bits(f, RoundingMode::NearestEven);
    assert_eq!(bits, F32_HALF);
}

#[test]
fn test_f32_roundtrip_1_5() {
    let f = from_f32_bits(F32_1_5);
    let (bits, _) = to_f32_bits(f, RoundingMode::NearestEven);
    assert_eq!(bits, F32_1_5);
}

#[test]
fn test_f64_roundtrip_one() {
    let f = from_f64_bits(F64_ONE);
    let (bits, _) = to_f64_bits(f, RoundingMode::NearestEven);
    assert_eq!(bits, F64_ONE);
}

#[test]
fn test_to_f32_overflow() {
    // Очень большое число: exp = 200, mant = 2^63.
    let f = F80::from_parts(false, EXP_BIAS as u16 + 200, 1u64 << 63);
    let (_, flags) = to_f32_bits(f, RoundingMode::NearestEven);
    assert!(flags.overflow);
}

#[test]
fn test_to_f64_underflow() {
    // Очень маленькое число: exp = -2000, mant = 2^63.
    let f = F80::from_parts(false, EXP_BIAS as u16 - 2000, 1u64 << 63);
    let (_, flags) = to_f64_bits(f, RoundingMode::NearestEven);
    assert!(flags.underflow);
}

const BCD_ZERO: [u8; 10] = [0; 10];
const BCD_ONE: [u8; 10] = [1, 0, 0, 0, 0, 0, 0, 0, 0, 0];
const BCD_NEG_ONE: [u8; 10] = [1, 0, 0, 0, 0, 0, 0, 0, 0, 0x80];
const BCD_123456789012345678: [u8; 10] =
    [0x78, 0x56, 0x34, 0x12, 0x90, 0x78, 0x56, 0x34, 0x12, 0x00];

#[test]
fn test_from_bcd_zero() {
    let (f, flags) = from_bcd(&BCD_ZERO);
    assert_eq!(f.classify(), F80Class::Zero);
    assert!(!f.sign());
    assert!(!flags.invalid);
}

#[test]
fn test_from_bcd_negative_zero() {
    let mut b = BCD_ZERO;
    b[9] = 0x80;
    let (f, _) = from_bcd(&b);
    assert_eq!(f.classify(), F80Class::Zero);
    assert!(f.sign());
}

#[test]
fn test_from_bcd_one() {
    let (f, flags) = from_bcd(&BCD_ONE);
    assert_eq!(f, F80::one(false));
    assert!(!flags.invalid);
}

#[test]
fn test_from_bcd_neg_one() {
    let (f, _) = from_bcd(&BCD_NEG_ONE);
    assert_eq!(f, F80::one(true));
}

#[test]
fn test_from_bcd_18_digits_exact() {
    let (f, flags) = from_bcd(&BCD_123456789012345678);
    assert!(!flags.invalid);
    assert!(!flags.precision, "BCD must convert exactly");
    let (back, f2) = to_i64(f, RoundingMode::TowardZero);
    assert!(!f2.invalid);
    assert_eq!(back, 123_456_789_012_345_678i64);
}

#[test]
fn test_from_bcd_ignores_low_bits_of_sign_byte() {
    // Биты 6..0 байта 9 игнорируются при загрузке.
    let mut b = BCD_ONE;
    b[9] = 0x7F; // без знака, но мусор в младших битах
    let (f, flags) = from_bcd(&b);
    assert_eq!(f, F80::one(false));
    assert!(!flags.invalid);
}

#[test]
fn test_from_bcd_invalid_digit() {
    let mut b = BCD_ONE;
    b[0] = 0x0A; // цифра 10 — невалидна
    let (_, flags) = from_bcd(&b);
    assert!(flags.invalid);
}

#[test]
fn test_to_bcd_zero() {
    let (out, flags) = to_bcd(F80::zero(false));
    assert_eq!(out, BCD_ZERO);
    assert!(!flags.invalid);
}

#[test]
fn test_to_bcd_negative_zero_keeps_sign() {
    let (out, _) = to_bcd(F80::zero(true));
    assert_eq!(out[9], 0x80);
    assert_eq!(out[0], 0);
}

#[test]
fn test_to_bcd_one() {
    let (out, flags) = to_bcd(F80::one(false));
    assert_eq!(out, BCD_ONE);
    assert!(!flags.invalid);
}

#[test]
fn test_to_bcd_neg_one() {
    let (out, _) = to_bcd(F80::one(true));
    assert_eq!(out, BCD_NEG_ONE);
}

#[test]
fn test_to_bcd_truncates_toward_zero() {
    // 123.999 -> 123, независимо от rounding mode.
    let f = from_f64(123.999);
    for rm in [
        RoundingMode::NearestEven,
        RoundingMode::Down,
        RoundingMode::Up,
        RoundingMode::TowardZero,
    ] {
        let (out, _) = to_bcd(f);
        assert_eq!(out[0], 0x23, "rm={:?}", rm);
        assert_eq!(out[1], 0x01, "rm={:?}", rm);
        assert_eq!(&out[2..], &[0u8; 8][..], "rm={:?}", rm);
    }
}

#[test]
fn test_to_bcd_truncates_negative() {
    let f = neg(from_f64(123.999));
    let (out, _) = to_bcd(f);
    assert_eq!(out[0], 0x23);
    assert_eq!(out[1], 0x01);
    assert_eq!(out[9], 0x80);
}

#[test]
fn test_to_bcd_overflow() {
    // Ровно 10^18 — уже не влезает в 18 цифр.
    let f = from_i64(i64::MAX);
    let big = mul(f, from_i64(2), RoundingMode::TowardZero).0;

    // big = 2*(2^63 - 1) = 2^64 - 2 > 123456789012345678,
    // значит точно за границей 18-разрядного BCD.
    let (order, _) = cmp(big, from_bcd(&BCD_123456789012345678).0);
    assert_eq!(order, CmpResult::Greater);

    let (out, flags) = to_bcd(big);
    assert!(flags.invalid);
    assert_eq!(out, BCD_ALL_ONES);
}

#[test]
fn test_to_bcd_max_valid() {
    // 10^18 - 1 — максимально допустимое.
    let (f, flags) = from_bcd(&[0x99, 0x99, 0x99, 0x99, 0x99, 0x99, 0x99, 0x99, 0x99, 0x00]);
    assert!(!flags.invalid);
    let (out, flags2) = to_bcd(f);
    assert!(!flags2.invalid);
    assert_eq!(out[0], 0x99);
    assert_eq!(out[8], 0x99);
    assert_eq!(out[9], 0x00);
}

#[test]
fn test_to_bcd_nan() {
    let (out, flags) = to_bcd(F80::qnan());
    assert!(flags.invalid);
    assert_eq!(out, BCD_ALL_ONES);
}

#[test]
fn test_to_bcd_inf() {
    let (out, flags) = to_bcd(F80::infinity(false));
    assert!(flags.invalid);
    assert_eq!(out, BCD_ALL_ONES);
}

#[test]
fn test_bcd_roundtrip() {
    let (f, flags) = from_bcd(&BCD_123456789012345678);
    assert!(!flags.invalid);
    let (out, flags2) = to_bcd(f);
    assert!(!flags2.invalid);
    assert_eq!(out, BCD_123456789012345678);
}

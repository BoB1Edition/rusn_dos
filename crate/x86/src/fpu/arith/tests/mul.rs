// Ver: 1 File: crate/x86/src/fpu/arith/tests/mul.rs

use super::super::*;
use super::f64_to_f80;
use crate::fpu::f80::{F80, F80Class};

#[test]
fn test_mul_one_one() {
    let one = f64_to_f80(1.0);
    let (result, _) = mul(one, one, RoundingMode::NearestEven);
    assert_eq!(result, one);
}

#[test]
fn test_mul_two_three() {
    let two = f64_to_f80(2.0);
    let three = f64_to_f80(3.0);
    let (result, _) = mul(two, three, RoundingMode::NearestEven);
    let six = f64_to_f80(6.0);
    assert_eq!(result, six);
}

#[test]
fn test_mul_fraction() {
    let half = f64_to_f80(0.5);
    let (result, _) = mul(half, half, RoundingMode::NearestEven);
    let quarter = f64_to_f80(0.25);
    assert_eq!(result, quarter);
}

#[test]
fn test_mul_neg() {
    let one = f64_to_f80(1.0);
    let neg_one = neg(one);
    let (result, _) = mul(one, neg_one, RoundingMode::NearestEven);
    assert_eq!(result, neg_one);
    assert!(result.sign());
}

#[test]
fn test_mul_neg_neg() {
    let neg_one = neg(f64_to_f80(1.0));
    let (result, _) = mul(neg_one, neg_one, RoundingMode::NearestEven);
    let one = f64_to_f80(1.0);
    assert_eq!(result, one);
    assert!(!result.sign());
}

#[test]
fn test_mul_zero() {
    let five = f64_to_f80(5.0);
    let zero = F80::zero(false);
    let (result, _) = mul(five, zero, RoundingMode::NearestEven);
    assert_eq!(result.classify(), F80Class::Zero);
}

#[test]
fn test_mul_inf() {
    let two = f64_to_f80(2.0);
    let inf = F80::infinity(false);
    let (result, _) = mul(two, inf, RoundingMode::NearestEven);
    assert_eq!(result.classify(), F80Class::Infinity);
}

#[test]
fn test_mul_inf_zero() {
    let inf = F80::infinity(false);
    let zero = F80::zero(false);
    let (result, flags) = mul(inf, zero, RoundingMode::NearestEven);
    assert!(result.is_nan());
    assert!(flags.invalid);
}

#[test]
fn test_mul_nan() {
    let one = f64_to_f80(1.0);
    let nan = F80::qnan();
    let (result, _) = mul(one, nan, RoundingMode::NearestEven);
    assert!(result.is_nan());
}

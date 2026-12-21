// Ver: 1 File: crate/x86/src/fpu/arith/tests/basic.rs

use super::super::*;
use super::f64_to_f80;
use crate::fpu::f80::{F80, F80Class};

#[test]
fn test_one_plus_one() {
    let one = f64_to_f80(1.0);
    let (result, _) = add(one, one, RoundingMode::NearestEven);
    let two = f64_to_f80(2.0);
    assert_eq!(result, two);
}

#[test]
fn test_sub_equal() {
    let one = f64_to_f80(1.0);
    let (result, _) = sub(one, one, RoundingMode::NearestEven);
    assert_eq!(result.classify(), F80Class::Zero);
}

#[test]
fn test_add_opposite_signs() {
    let one = f64_to_f80(1.0);
    let neg_one = neg(one);
    let (result, _) = add(one, neg_one, RoundingMode::NearestEven);
    assert_eq!(result.classify(), F80Class::Zero);
}

#[test]
fn test_half_plus_half() {
    let half = f64_to_f80(0.5);
    let (result, _) = add(half, half, RoundingMode::NearestEven);
    let one = f64_to_f80(1.0);
    assert_eq!(result, one);
}

#[test]
fn test_add_zero() {
    let one = f64_to_f80(1.0);
    let zero = F80::zero(false);
    let (result, _) = add(one, zero, RoundingMode::NearestEven);
    assert_eq!(result, one);
}

#[test]
fn test_add_infinity() {
    let one = f64_to_f80(1.0);
    let inf = F80::infinity(false);
    let (result, _) = add(one, inf, RoundingMode::NearestEven);
    assert_eq!(result.classify(), F80Class::Infinity);
}

#[test]
fn test_inf_plus_neg_inf() {
    let inf = F80::infinity(false);
    let neg_inf = F80::infinity(true);
    let (result, flags) = add(inf, neg_inf, RoundingMode::NearestEven);
    assert!(result.is_nan());
    assert!(flags.invalid);
}

#[test]
fn test_add_nan() {
    let one = f64_to_f80(1.0);
    let nan = F80::qnan();
    let (result, _) = add(one, nan, RoundingMode::NearestEven);
    assert!(result.is_nan());
}

#[test]
fn test_snan_sets_invalid() {
    let one = f64_to_f80(1.0);
    let snan = F80::snan();
    let (result, flags) = add(one, snan, RoundingMode::NearestEven);
    assert!(result.is_nan());
    assert!(flags.invalid);
}

#[test]
fn test_negation() {
    let one = f64_to_f80(1.0);
    let neg_one = neg(one);
    assert!(neg_one.sign());
    assert_eq!(neg_one.biased_exp(), one.biased_exp());
    assert_eq!(neg_one.mant, one.mant);
}

#[test]
fn test_different_exponents() {
    let a = f64_to_f80(1.5);
    let b = f64_to_f80(0.25);
    let (result, _) = add(a, b, RoundingMode::NearestEven);
    let expected = f64_to_f80(1.75);
    assert_eq!(result, expected);
}

#[test]
fn test_subtraction_larger() {
    let two = f64_to_f80(2.0);
    let one = f64_to_f80(1.0);
    let (result, _) = sub(two, one, RoundingMode::NearestEven);
    assert_eq!(result, one);
}

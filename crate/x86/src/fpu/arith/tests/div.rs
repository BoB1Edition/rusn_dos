// Ver: 1 File: crate/x86/src/fpu/arith/tests/div.rs

use super::super::*;
use super::f64_to_f80;
use crate::fpu::f80::{F80, F80Class};

#[test]
fn test_div_one_one() {
    let one = f64_to_f80(1.0);
    let (result, _) = div(one, one, RoundingMode::NearestEven);
    assert_eq!(result, one);
}

#[test]
fn test_div_two_one() {
    let two = f64_to_f80(2.0);
    let one = f64_to_f80(1.0);
    let (result, _) = div(two, one, RoundingMode::NearestEven);
    assert_eq!(result, two);
}

#[test]
fn test_div_one_two() {
    let one = f64_to_f80(1.0);
    let two = f64_to_f80(2.0);
    let (result, _) = div(one, two, RoundingMode::NearestEven);
    let half = f64_to_f80(0.5);
    assert_eq!(result, half);
}

#[test]
fn test_div_six_two() {
    let six = f64_to_f80(6.0);
    let two = f64_to_f80(2.0);
    let (result, _) = div(six, two, RoundingMode::NearestEven);
    let three = f64_to_f80(3.0);
    assert_eq!(result, three);
}

#[test]
fn test_div_neg() {
    let one = f64_to_f80(1.0);
    let neg_one = neg(one);
    let (result, _) = div(neg_one, one, RoundingMode::NearestEven);
    assert_eq!(result, neg_one);
    assert!(result.sign());
}

#[test]
fn test_div_by_zero() {
    let one = f64_to_f80(1.0);
    let zero = F80::zero(false);
    let (result, flags) = div(one, zero, RoundingMode::NearestEven);
    assert_eq!(result.classify(), F80Class::Infinity);
    assert!(flags.div_zero);
}

#[test]
fn test_zero_div_zero() {
    let zero = F80::zero(false);
    let (result, flags) = div(zero, zero, RoundingMode::NearestEven);
    assert!(result.is_nan());
    assert!(flags.invalid);
}

#[test]
fn test_inf_div_inf() {
    let inf = F80::infinity(false);
    let (result, flags) = div(inf, inf, RoundingMode::NearestEven);
    assert!(result.is_nan());
    assert!(flags.invalid);
}

#[test]
fn test_inf_div_one() {
    let inf = F80::infinity(false);
    let one = f64_to_f80(1.0);
    let (result, _) = div(inf, one, RoundingMode::NearestEven);
    assert_eq!(result.classify(), F80Class::Infinity);
}

#[test]
fn test_one_div_inf() {
    let one = f64_to_f80(1.0);
    let inf = F80::infinity(false);
    let (result, _) = div(one, inf, RoundingMode::NearestEven);
    assert_eq!(result.classify(), F80Class::Zero);
}

#[test]
fn test_div_nan() {
    let one = f64_to_f80(1.0);
    let nan = F80::qnan();
    let (result, _) = div(one, nan, RoundingMode::NearestEven);
    assert!(result.is_nan());
}

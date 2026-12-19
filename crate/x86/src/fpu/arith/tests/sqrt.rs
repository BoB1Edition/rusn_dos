// Ver: 1 File: crate/x86/src/fpu/arith/tests/sqrt.rs

use super::super::*;
use super::f64_to_f80;
use crate::fpu::f80::{F80, F80Class};

#[test]
fn test_sqrt_one() {
    let (r, _) = sqrt(f64_to_f80(1.0), RoundingMode::NearestEven);
    assert_eq!(r, f64_to_f80(1.0));
}

#[test]
fn test_sqrt_four() {
    let (r, _) = sqrt(f64_to_f80(4.0), RoundingMode::NearestEven);
    assert_eq!(r, f64_to_f80(2.0));
}

#[test]
fn test_sqrt_nine() {
    let (r, _) = sqrt(f64_to_f80(9.0), RoundingMode::NearestEven);
    assert_eq!(r, f64_to_f80(3.0));
}

#[test]
fn test_sqrt_quarter() {
    let (r, _) = sqrt(f64_to_f80(0.25), RoundingMode::NearestEven);
    assert_eq!(r, f64_to_f80(0.5));
}

#[test]
fn test_sqrt_zero() {
    let (r, _) = sqrt(F80::zero(false), RoundingMode::NearestEven);
    assert_eq!(r.classify(), F80Class::Zero);
}

#[test]
fn test_sqrt_neg_invalid() {
    let (r, flags) = sqrt(neg(f64_to_f80(1.0)), RoundingMode::NearestEven);
    assert!(r.is_nan());
    assert!(flags.invalid);
}

#[test]
fn test_sqrt_inf() {
    let (r, _) = sqrt(F80::infinity(false), RoundingMode::NearestEven);
    assert_eq!(r.classify(), F80Class::Infinity);
}

#[test]
fn test_sqrt_neg_inf_invalid() {
    let (r, flags) = sqrt(F80::infinity(true), RoundingMode::NearestEven);
    assert!(r.is_nan());
    assert!(flags.invalid);
}

#[test]
fn test_sqrt_nan() {
    let (r, _) = sqrt(F80::qnan(), RoundingMode::NearestEven);
    assert!(r.is_nan());
}

#[test]
fn test_sqrt_two_irrational() {
    let (r, flags) = sqrt(f64_to_f80(2.0), RoundingMode::NearestEven);
    assert_eq!(r.classify(), F80Class::Normal);
    assert!(!r.sign());
    assert_eq!(r.biased_exp(), 16383);
    assert!(flags.precision);
}

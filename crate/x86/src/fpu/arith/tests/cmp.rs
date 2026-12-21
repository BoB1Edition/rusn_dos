// Ver: 1 File: crate/x86/src/fpu/arith/tests/cmp.rs

use super::super::*;
use super::f64_to_f80;
use crate::fpu::f80::F80;

#[test]
fn test_cmp_greater() {
    let two = f64_to_f80(2.0);
    let one = f64_to_f80(1.0);
    let (r, _) = cmp(two, one);
    assert_eq!(r, CmpResult::Greater);
}

#[test]
fn test_cmp_less() {
    let one = f64_to_f80(1.0);
    let two = f64_to_f80(2.0);
    let (r, _) = cmp(one, two);
    assert_eq!(r, CmpResult::Less);
}

#[test]
fn test_cmp_equal() {
    let one = f64_to_f80(1.0);
    let (r, _) = cmp(one, one);
    assert_eq!(r, CmpResult::Equal);
}

#[test]
fn test_cmp_zero_equal() {
    let pz = F80::zero(false);
    let nz = F80::zero(true);
    let (r, _) = cmp(pz, nz);
    assert_eq!(r, CmpResult::Equal);
}

#[test]
fn test_cmp_neg_values() {
    let neg_one = neg(f64_to_f80(1.0));
    let neg_two = neg(f64_to_f80(2.0));
    let (r, _) = cmp(neg_one, neg_two);
    assert_eq!(r, CmpResult::Greater);
}

#[test]
fn test_cmp_diff_signs() {
    let one = f64_to_f80(1.0);
    let neg_one = neg(one);
    let (r, _) = cmp(one, neg_one);
    assert_eq!(r, CmpResult::Greater);
    let (r, _) = cmp(neg_one, one);
    assert_eq!(r, CmpResult::Less);
}

#[test]
fn test_cmp_nan_unordered() {
    let one = f64_to_f80(1.0);
    let nan = F80::qnan();
    let (r, _) = cmp(one, nan);
    assert_eq!(r, CmpResult::Unordered);
    let (r, _) = cmp(nan, one);
    assert_eq!(r, CmpResult::Unordered);
}

#[test]
fn test_cmp_snan_invalid() {
    let one = f64_to_f80(1.0);
    let snan = F80::snan();
    let (r, flags) = cmp(one, snan);
    assert_eq!(r, CmpResult::Unordered);
    assert!(flags.invalid);
}

#[test]
fn test_cmp_inf() {
    let inf = F80::infinity(false);
    let one = f64_to_f80(1.0);
    let (r, _) = cmp(inf, one);
    assert_eq!(r, CmpResult::Greater);
    let (r, _) = cmp(one, inf);
    assert_eq!(r, CmpResult::Less);
}

#[test]
fn test_cmp_neg_inf() {
    let ninf = F80::infinity(true);
    let one = f64_to_f80(1.0);
    let (r, _) = cmp(ninf, one);
    assert_eq!(r, CmpResult::Less);
}

#[test]
fn test_cmp_inf_inf() {
    let inf = F80::infinity(false);
    let (r, _) = cmp(inf, inf);
    assert_eq!(r, CmpResult::Equal);
    let ninf = F80::infinity(true);
    let (r, _) = cmp(inf, ninf);
    assert_eq!(r, CmpResult::Greater);
    let (r, _) = cmp(ninf, inf);
    assert_eq!(r, CmpResult::Less);
}

#[test]
fn test_cmp_inf_vs_inf_diff_sign() {
    let inf = F80::infinity(false);
    let ninf = F80::infinity(true);
    let (r, _) = cmp(inf, ninf);
    assert_eq!(r, CmpResult::Greater);
}

#[test]
fn test_ftst_positive() {
    let one = f64_to_f80(1.0);
    let (r, _) = ftst(one);
    assert_eq!(r, CmpResult::Greater);
}

#[test]
fn test_ftst_negative() {
    let neg_one = neg(f64_to_f80(1.0));
    let (r, _) = ftst(neg_one);
    assert_eq!(r, CmpResult::Less);
}

#[test]
fn test_ftst_zero() {
    let z = F80::zero(false);
    let (r, _) = ftst(z);
    assert_eq!(r, CmpResult::Equal);
}

#[test]
fn test_ftst_nan() {
    let nan = F80::qnan();
    let (r, _) = ftst(nan);
    assert_eq!(r, CmpResult::Unordered);
}

#[test]
fn test_condition_codes() {
    let (c3, c2, c1, c0) = CmpResult::Greater.condition_codes();
    assert_eq!((c3, c2, c1, c0), (false, false, false, false));

    let (c3, c2, c1, c0) = CmpResult::Less.condition_codes();
    assert_eq!((c3, c2, c1, c0), (false, false, false, true));

    let (c3, c2, c1, c0) = CmpResult::Equal.condition_codes();
    assert_eq!((c3, c2, c1, c0), (true, false, false, false));

    let (c3, c2, c1, c0) = CmpResult::Unordered.condition_codes();
    assert_eq!((c3, c2, c1, c0), (true, true, false, true));
}

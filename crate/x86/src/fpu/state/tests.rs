// Ver: 1 File: crate/x86/src/fpu/state/tests.rs

use crate::fpu::f80::F80;
use crate::fpu::arith::{ExceptionFlags, RoundingMode};

use super::*;

fn one() -> F80 {
    F80::one(false)
}

fn two() -> F80 {
    F80::from_parts(false, 16384, 1u64 << 63)
}

#[test]
fn test_finit_defaults() {
    let s = FpuState::new();
    assert_eq!(s.top(), 0);
    assert_eq!(s.status, 0);
    assert_eq!(s.control, CTRL_DEFAULT);
    assert_eq!(s.tag_word(), 0xFFFF);
    for i in 0..8 {
        assert_eq!(s.tag_of(i), Tag::Empty);
    }
}

#[test]
fn test_push_pop_basic() {
    let mut s = FpuState::new();
    s.push(one()).unwrap();
    assert_eq!(s.peek(), one());
    assert_eq!(s.pop().unwrap(), one());
    assert_eq!(s.tag_of(s.top()), Tag::Empty);
}

#[test]
fn test_top_rotation() {
    let mut s = FpuState::new();
    s.push(one()).unwrap();
    assert_eq!(s.top(), 7);
    s.push(two()).unwrap();
    assert_eq!(s.top(), 6);
    s.push(one()).unwrap();
    assert_eq!(s.top(), 5);
    assert_eq!(s.st(0), one());
    assert_eq!(s.st(1), two());
    assert_eq!(s.st(2), one());
}

#[test]
fn test_st_mapping() {
    let mut s = FpuState::new();
    for i in 0..8u64 {
        s.push(F80::from_parts(false, 16383, 1u64 << 63 | i))
            .unwrap();
    }
    assert_eq!(s.top(), 0);
    assert_eq!(s.st(0).mant & 7, 7);
    assert_eq!(s.st(7).mant & 7, 0);
}

#[test]
fn test_stack_overflow() {
    let mut s = FpuState::new();
    for _ in 0..8 {
        assert!(s.push(one()).is_ok());
    }
    let before = s.status;
    assert!(s.push(one()).is_err());
    assert_ne!(s.status & STAT_SF, 0, "SF должен быть поднят");
    assert_ne!(s.status & STAT_IE, 0, "IE должен быть поднят");
    assert_eq!(s.top(), 0);
    let _ = before;
}

#[test]
fn test_stack_underflow() {
    let mut s = FpuState::new();
    let before_top = s.top();
    assert!(s.pop().is_err());
    assert_ne!(s.status & STAT_SF, 0);
    assert_ne!(s.status & STAT_IE, 0);
    assert_eq!(s.top(), before_top, "TOP не должен измениться");
}

#[test]
fn test_check_st_empty() {
    let mut s = FpuState::new();
    assert!(!s.check_st(0));
    assert_ne!(s.status & STAT_SF, 0);
    assert_ne!(s.status & STAT_IE, 0);
}

#[test]
fn test_tag_for_value() {
    assert_eq!(Tag::for_value(F80::zero(false)), Tag::Zero);
    assert_eq!(Tag::for_value(F80::zero(true)), Tag::Zero);
    assert_eq!(Tag::for_value(one()), Tag::Valid);
    assert_eq!(Tag::for_value(two()), Tag::Valid);
    assert_eq!(Tag::for_value(F80::infinity(false)), Tag::Special);
    assert_eq!(Tag::for_value(F80::qnan()), Tag::Special);
    assert_eq!(Tag::for_value(F80::snan()), Tag::Special);
    assert_eq!(Tag::for_value(F80::from_parts(false, 0, 1)), Tag::Special);
    assert_eq!(
        Tag::for_value(F80::from_parts(false, 0, (1u64 << 63) | 1)),
        Tag::Special
    );
    assert_eq!(Tag::for_value(F80::from_parts(false, 100, 1)), Tag::Special);
}

#[test]
fn test_set_st_updates_tag() {
    let mut s = FpuState::new();
    s.push(one()).unwrap();
    assert_eq!(s.st_tag(0), Tag::Valid);
    s.set_st(0, F80::zero(false));
    assert_eq!(s.st_tag(0), Tag::Zero);
    s.set_st(0, F80::qnan());
    assert_eq!(s.st_tag(0), Tag::Special);
}

#[test]
fn test_tags_packing() {
    let mut s = FpuState::new();
    assert_eq!(s.tag_word(), 0xFFFF);
    s.set_tag(0, Tag::Valid);
    assert_eq!(s.tag_of(0), Tag::Valid);
    assert_eq!(s.tag_word() & 3, 0b00);
    s.set_tag(7, Tag::Zero);
    assert_eq!(s.tag_of(7), Tag::Zero);
    assert_eq!((s.tag_word() >> 14) & 3, 0b01);
    assert_eq!(s.tag_of(3), Tag::Empty);
}

#[test]
fn test_condition_codes() {
    let mut s = FpuState::new();
    s.set_cc(true, false, false, true);
    assert_eq!(s.status & CC_MASK, STAT_C3 | STAT_C0);
    s.set_cc(false, false, false, false);
    assert_eq!(s.status & CC_MASK, 0);
    s.set_cc(true, false, false, false);
    assert_eq!(s.status & CC_MASK, STAT_C3);
    s.set_cc(false, false, false, true);
    assert_eq!(s.status & CC_MASK, STAT_C0);
}

#[test]
fn test_cc_does_not_disturb_top() {
    let mut s = FpuState::new();
    s.push(one()).unwrap();
    s.push(one()).unwrap();
    let top_before = s.top();
    s.set_cc(true, true, true, true);
    assert_eq!(s.top(), top_before, "set_cc не должен трогать TOP");
    s.set_cc(false, false, false, false);
    assert_eq!(s.top(), top_before);
}

#[test]
fn test_top_does_not_disturb_cc() {
    let mut s = FpuState::new();
    s.set_cc(true, false, false, true);
    let cc_before = s.status & CC_MASK;
    s.push(one()).unwrap();
    assert_eq!(
        s.status & CC_MASK,
        cc_before,
        "push не должен трогать коды условий"
    );
}

#[test]
fn test_raise_masked_no_es() {
    let mut s = FpuState::new();
    assert_eq!(s.control, CTRL_DEFAULT);
    s.raise(ExceptionFlags {
        invalid: true,
        precision: true,
        ..ExceptionFlags::default()
    });
    assert_eq!(s.status & EXCEPT_MASK, STAT_IE | STAT_PE);
    assert_eq!(s.status & STAT_ES, 0);
}

#[test]
fn test_raise_unmasked_sets_es() {
    let mut s = FpuState::new();
    s.control = CTRL_DEFAULT & !CTRL_IM;
    s.raise(ExceptionFlags {
        invalid: true,
        precision: true,
        ..ExceptionFlags::default()
    });
    assert_eq!(s.status & EXCEPT_MASK, STAT_IE | STAT_PE);
    assert_ne!(s.status & STAT_ES, 0, "ES должен быть поднят");
}

#[test]
fn test_raise_all_unmasked() {
    let mut s = FpuState::new();
    s.control = 0;
    s.raise(ExceptionFlags {
        invalid: true,
        denormal: true,
        div_zero: true,
        overflow: true,
        underflow: true,
        precision: true,
    });
    assert_eq!(s.status & EXCEPT_MASK, EXCEPT_MASK);
    assert_ne!(s.status & STAT_ES, 0);
}

#[test]
fn test_fnclex_clears() {
    let mut s = FpuState::new();
    s.raise(ExceptionFlags {
        invalid: true,
        ..ExceptionFlags::default()
    });
    s.status |= STAT_SF;
    s.set_cc(true, false, false, true);
    let cc_before = s.status & CC_MASK;

    s.fnclex();

    assert_eq!(s.status & EXCEPT_MASK, 0);
    assert_eq!(s.status & STAT_ES, 0);
    assert_eq!(s.status & STAT_SF, 0);
    assert_eq!(
        s.status & CC_MASK,
        cc_before,
        "FCLEX не должен трогать коды условий"
    );
}

#[test]
fn test_rounding_mode_decode() {
    let mut s = FpuState::new();
    assert_eq!(s.rounding_mode(), RoundingMode::NearestEven);

    s.control = CTRL_DEFAULT | 0x0400;
    assert_eq!(s.rounding_mode(), RoundingMode::Down);

    s.control = CTRL_DEFAULT | 0x0800;
    assert_eq!(s.rounding_mode(), RoundingMode::Up);

    s.control = CTRL_DEFAULT | 0x0C00;
    assert_eq!(s.rounding_mode(), RoundingMode::TowardZero);
}

#[test]
fn test_finit_resets_everything() {
    let mut s = FpuState::new();
    s.push(one()).unwrap();
    s.push(two()).unwrap();
    s.set_cc(true, true, true, true);
    s.raise(ExceptionFlags {
        invalid: true,
        ..ExceptionFlags::default()
    });
    s.control = 0;

    s.finit();

    assert_eq!(s.top(), 0);
    assert_eq!(s.status, 0);
    assert_eq!(s.control, CTRL_DEFAULT);
    assert_eq!(s.tag_word(), 0xFFFF);
}

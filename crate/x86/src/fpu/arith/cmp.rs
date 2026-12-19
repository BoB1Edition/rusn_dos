// Ver: 1 File: crate/x86/src/fpu/arith/cmp.rs

use crate::fpu::f80::F80;

use super::types::{CmpResult, ExceptionFlags};
use super::util::{unpack, UnpackedKind};

pub fn cmp(a: F80, b: F80) -> (CmpResult, ExceptionFlags) {
    let mut flags = ExceptionFlags::default();
    let ua = unpack(&a);
    let ub = unpack(&b);
    let a_nan = matches!(ua.kind, UnpackedKind::QNaN | UnpackedKind::SNaN);
    let b_nan = matches!(ub.kind, UnpackedKind::QNaN | UnpackedKind::SNaN);
    if a_nan || b_nan {
        if ua.kind == UnpackedKind::SNaN || ub.kind == UnpackedKind::SNaN {
            flags.invalid = true;
        }
        return (CmpResult::Unordered, flags);
    }
    match (ua.kind, ub.kind) {
        (UnpackedKind::Inf, UnpackedKind::Inf) => {
            if ua.sign == ub.sign {
                return (CmpResult::Equal, flags);
            }

            return (
                if ua.sign {
                    CmpResult::Less
                } else {
                    CmpResult::Greater
                },
                flags,
            );
        }
        (UnpackedKind::Inf, _) => {
            return (
                if ua.sign {
                    CmpResult::Less
                } else {
                    CmpResult::Greater
                },
                flags,
            );
        }
        (_, UnpackedKind::Inf) => {
            return (
                if ub.sign {
                    CmpResult::Greater
                } else {
                    CmpResult::Less
                },
                flags,
            );
        }
        _ => {}
    }
    match (ua.kind, ub.kind) {
        (UnpackedKind::Zero, UnpackedKind::Zero) => {
            return (CmpResult::Equal, flags);
        }
        (UnpackedKind::Zero, _) => {
            return (
                if ub.sign {
                    CmpResult::Greater
                } else {
                    CmpResult::Less
                },
                flags,
            );
        }
        (_, UnpackedKind::Zero) => {
            return (
                if ua.sign {
                    CmpResult::Less
                } else {
                    CmpResult::Greater
                },
                flags,
            );
        }
        _ => {}
    }
    if a.is_denormal() || b.is_denormal() {
        flags.denormal = true;
    }
    if ua.sign != ub.sign {
        return (
            if ua.sign {
                CmpResult::Less
            } else {
                CmpResult::Greater
            },
            flags,
        );
    }
    let abs_cmp = if ua.exp != ub.exp {
        if ua.exp > ub.exp { 1 } else { -1 }
    } else if ua.mant != ub.mant {
        if ua.mant > ub.mant { 1 } else { -1 }
    } else {
        0
    };

    let result = if ua.sign {
        match abs_cmp {
            1 => CmpResult::Less,
            -1 => CmpResult::Greater,
            _ => CmpResult::Equal,
        }
    } else {
        match abs_cmp {
            1 => CmpResult::Greater,
            -1 => CmpResult::Less,
            _ => CmpResult::Equal,
        }
    };

    (result, flags)
}

pub fn ftst(a: F80) -> (CmpResult, ExceptionFlags) {
    cmp(a, F80::zero(false))
}

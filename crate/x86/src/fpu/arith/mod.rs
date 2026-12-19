// Ver: 1 File: crate/x86/src/fpu/arith/mod.rs
//! Распакованная (unpacked) арифметика x87: базовые операции, сравнения,
//! округление до целого, типы режима округления и флагов исключений.

mod types;
mod util;
mod basic;
mod cmp;
mod integer;
#[cfg(test)]
mod tests;

pub use types::{CmpResult, ExceptionFlags, RoundingMode};
pub use basic::{add, div, mul, neg, sqrt, sub};
pub use cmp::{cmp, ftst};
pub use integer::round_to_integer;

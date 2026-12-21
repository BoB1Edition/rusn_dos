// Ver: 6 File: crate/x86/src/instructions/group/mod.rs
//! Группы опкодов с ModRM-полем reg: F6/F7 (TEST/NOT/NEG/MUL/IMUL/DIV/IDIV),
//! FE (INC/DEC 8-bit), FF (INC/DEC/CALL/JMP/PUSH rm).

mod f6f7;
mod ff;
mod util;
#[cfg(test)]
mod tests;

pub use f6f7::group_f6;
pub use f6f7::group_f7;
pub use ff::group_fe;
pub use ff::group_ff;

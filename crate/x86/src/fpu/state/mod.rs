// Ver: 1 File: crate/x86/src/fpu/state/mod.rs
//! Состояние x87: биты статуса/контроля, теги, стек 8 регистров F80.

mod tag;
mod fpu;
#[cfg(test)]
mod tests;

pub use tag::Tag;
pub use fpu::FpuState;

pub const STAT_IE: u16 = 1 << 0;
pub const STAT_DE: u16 = 1 << 1;
pub const STAT_ZE: u16 = 1 << 2;
pub const STAT_OE: u16 = 1 << 3;
pub const STAT_UE: u16 = 1 << 4;
pub const STAT_PE: u16 = 1 << 5;
pub const STAT_SF: u16 = 1 << 6;
pub const STAT_ES: u16 = 1 << 7;
pub const STAT_C0: u16 = 1 << 8;
pub const STAT_C1: u16 = 1 << 9;
pub const STAT_C2: u16 = 1 << 10;
pub const STAT_C3: u16 = 1 << 14;

const TOP_SHIFT: u16 = 11;
const TOP_MASK: u16 = 0x3800;

const EXCEPT_MASK: u16 = STAT_IE | STAT_DE | STAT_ZE | STAT_OE | STAT_UE | STAT_PE;

const CC_MASK: u16 = STAT_C3 | STAT_C2 | STAT_C1 | STAT_C0;

pub const CTRL_IM: u16 = 1 << 0;
pub const CTRL_DM: u16 = 1 << 1;
pub const CTRL_ZM: u16 = 1 << 2;
pub const CTRL_OM: u16 = 1 << 3;
pub const CTRL_UM: u16 = 1 << 4;
pub const CTRL_PM: u16 = 1 << 5;

pub const CTRL_DEFAULT: u16 = 0x037F;

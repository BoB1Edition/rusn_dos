// Ver: 3 File: crate/x86/src/executor/mod.rs
//! Диспетчер опкодов: однобайтовые (0x00–0xFF) и двухбайтовые 0F xx.

mod one;
mod two;

pub use one::execute;
pub use two::execute_0f;

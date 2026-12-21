// Ver: 2 File: crate/dos/src/mcb/mod.rs
//! DOS Memory Control Block (MCB) allocator.
//! Real-mode paragraph-based memory manager.

use bus::Machine;

use crate::consts::{MCB_SIGNATURE_LAST, MCB_SIGNATURE_NON_LAST};

mod alloc;
mod chain;
mod modify;
mod query;

pub use alloc::{allocate, free};
pub use chain::{dump_chain, init_memory_map};
pub use modify::modify;
pub use query::{max_available, max_available_at};

/// Структура MCB (16 байт в памяти)
#[derive(Debug, Clone, Copy)]
pub struct MCB {
    pub signature: u8,
    pub owner: u16, // PSP владельца, 0 = свободен
    pub size: u16,  // размер в параграфах (не включая сам MCB)
}

impl MCB {
    /// Читает MCB из памяти по сегменту
    pub fn read(machine: &dyn Machine, segment: u16) -> Self {
        let phys = (segment as u32) << 4;
        Self {
            signature: machine.read_mem_u8(phys),
            owner: machine.read_mem_u16(phys.wrapping_add(1)),
            size: machine.read_mem_u16(phys.wrapping_add(3)),
        }
    }

    /// Записывает MCB в память по сегменту
    pub fn write(&self, machine: &mut dyn Machine, segment: u16) {
        let phys = (segment as u32) << 4;
        machine.write_mem_u8(phys, self.signature);
        machine.write_mem_u16(phys.wrapping_add(1), self.owner);
        machine.write_mem_u16(phys.wrapping_add(3), self.size);
    }
}

#[inline]
pub(super) fn valid_mcb_signature(sig: u8) -> bool {
    sig == MCB_SIGNATURE_LAST || sig == MCB_SIGNATURE_NON_LAST
}

// Ver: 1 File: crate/dos/src/mcb/chain.rs
//! Инициализация MCB-цепочки и отладочный дамп.

use bus::Machine;

use crate::consts::{MCB_SIGNATURE_LAST, MCB_SIGNATURE_NON_LAST, MAX_MCB_SEGMENT};

use super::MCB;

/// Инициализирует карту памяти, создавая первый MCB, охватывающий всю доступную память.
pub fn init_memory_map(machine: &mut dyn Machine, first_mcb_segment: u16) {
    let available = MAX_MCB_SEGMENT.saturating_sub(first_mcb_segment);
    log::debug!("available: {}", available);

    if available < 2 {
        log::error!("Not enough memory for MCB chain");
        return;
    }

    // Первый MCB — свободный, последний
    let mcb = MCB {
        signature: MCB_SIGNATURE_LAST,
        owner: 0,
        size: available - 1, // минус сам MCB
    };
    mcb.write(machine, first_mcb_segment);
}

pub fn dump_chain(machine: &dyn Machine, first_seg: u16) {
    log::debug!("=== MCB chain dump from {:04X} ===", first_seg);
    let mut seg = first_seg;
    let mut n = 0u16;

    loop {
        // Защита от выхода за пределы разумной памяти и от зацикливания
        if seg >= MAX_MCB_SEGMENT || n > 256 {
            log::debug!("  dump stop: seg={:04X}, n={}", seg, n);
            break;
        }

        let mcb = MCB::read(machine, seg);
        let state = if mcb.owner == 0 { "free" } else { "used" };
        let sig = match mcb.signature {
            MCB_SIGNATURE_LAST => 'Z',
            MCB_SIGNATURE_NON_LAST => 'M',
            other => other as char,
        };

        log::debug!(
            "  [{}] seg={:04X} sig={} owner={:04X} size={:04X} ({})",
            n,
            seg,
            sig,
            mcb.owner,
            mcb.size,
            state
        );

        if mcb.signature != MCB_SIGNATURE_LAST && mcb.signature != MCB_SIGNATURE_NON_LAST {
            log::debug!(
                "  dump stop: bad signature {:02X} at {:04X}",
                mcb.signature,
                seg
            );
            break;
        }

        if mcb.signature == MCB_SIGNATURE_LAST {
            break;
        }

        let next_seg = seg.wrapping_add(1).wrapping_add(mcb.size);
        if next_seg <= seg {
            log::debug!("  dump stop: corrupted chain at {:04X}", seg);
            break;
        }
        seg = next_seg;
        n += 1;
    }
    log::debug!("=== end MCB dump ===");
}

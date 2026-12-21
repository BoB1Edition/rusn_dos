// Ver: 1 File: crate/dos/src/mcb/query.rs
//! Запросы доступной памяти (INT 21h/AH=48h/4Ah: максимальный свободный блок).

use bus::Machine;

use crate::consts::{MCB_SIGNATURE_LAST, MCB_SIGNATURE_NON_LAST, MAX_MCB_SEGMENT};

use super::{valid_mcb_signature, MCB};

/// Возвращает размер наибольшего свободного блока (в параграфах).
pub fn max_available(machine: &dyn Machine, first_seg: u16) -> u16 {
    let mut seg = first_seg;
    let mut max = 0;

    loop {
        if seg >= MAX_MCB_SEGMENT {
            log::warn!(
                "MCB max_available: walked past MAX_MCB_SEGMENT at {:04X}",
                seg
            );
            break;
        }

        let mcb = MCB::read(machine, seg);

        if !valid_mcb_signature(mcb.signature) {
            log::warn!(
                "MCB max_available: bad signature {:02X} at {:04X}",
                mcb.signature,
                seg
            );
            break;
        }

        if mcb.owner == 0 && mcb.size > max {
            max = mcb.size;
        }

        if mcb.signature == MCB_SIGNATURE_LAST {
            break;
        }

        let next_seg = seg.wrapping_add(1).wrapping_add(mcb.size);

        if next_seg <= seg || next_seg >= MAX_MCB_SEGMENT {
            log::warn!(
                "MCB max_available: corrupted chain at segment {:04X}, breaking",
                seg
            );
            break;
        }

        seg = next_seg;
    }

    max
}

/// Возвращает максимальный размер, до которого можно увеличить блок
/// (включая следующий свободный).
pub fn max_available_at(machine: &dyn Machine, first_seg: u16, data_segment: u16) -> u16 {
    let _ = first_seg;

    if data_segment == 0 {
        return 0;
    }

    let mcb_seg = data_segment - 1;
    let mcb = MCB::read(machine, mcb_seg);

    if mcb.signature == MCB_SIGNATURE_LAST {
        return mcb.size;
    }

    if mcb.signature != MCB_SIGNATURE_NON_LAST {
        log::warn!(
            "MCB max_available_at: bad signature {:02X} at {:04X}",
            mcb.signature,
            mcb_seg
        );
        return mcb.size;
    }

    let next_seg = mcb_seg.wrapping_add(1).wrapping_add(mcb.size);

    if next_seg <= mcb_seg || next_seg >= MAX_MCB_SEGMENT {
        return mcb.size;
    }

    let next = MCB::read(machine, next_seg);

    if next.signature != MCB_SIGNATURE_LAST && next.signature != MCB_SIGNATURE_NON_LAST {
        log::warn!(
            "MCB max_available_at: bad next signature {:02X} at {:04X}",
            next.signature,
            next_seg
        );
        return mcb.size;
    }

    if next.owner == 0 {
        mcb.size.wrapping_add(1).wrapping_add(next.size)
    } else {
        mcb.size
    }
}

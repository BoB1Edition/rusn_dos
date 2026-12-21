// Ver: 1 File: crate/dos/src/mcb/modify.rs
//! Изменение размера блока памяти (INT 21h/AH=4Ah).

use bus::Machine;

use crate::consts::{MCB_SIGNATURE_LAST, MCB_SIGNATURE_NON_LAST, MAX_MCB_SEGMENT};

use super::{max_available_at, MCB};
use super::alloc::coalesce;

/// Изменяет размер блока памяти.
/// Возвращает Ok(максимальный размер) или Err(код ошибки).
pub fn modify(
    machine: &mut dyn Machine,
    first_seg: u16,
    data_segment: u16,
    new_paragraphs: u16,
) -> Result<u16, u16> {
    if data_segment == 0 {
        return Err(0x09);
    }

    let mcb_seg = data_segment - 1;
    let mcb = MCB::read(machine, mcb_seg);

    if mcb.owner == 0 {
        return Err(0x09);
    }

    if mcb.size >= new_paragraphs {
        let excess = mcb.size.wrapping_sub(new_paragraphs);

        if excess == 1 {
            log::trace!(
                "MCB modify: cannot free 1 paragraph at {:04X}, keeping old size",
                mcb_seg
            );
        }
        if excess > 1 {
            let next_seg = mcb_seg.wrapping_add(1).wrapping_add(new_paragraphs);
            let next_sig = if mcb.signature == MCB_SIGNATURE_LAST {
                MCB_SIGNATURE_LAST
            } else {
                MCB_SIGNATURE_NON_LAST
            };

            // Текущий блок УМЕНЬШАЕТСЯ и становится НЕ-последним,
            // потому что за ним теперь есть свободный остаток.
            MCB {
                signature: MCB_SIGNATURE_NON_LAST,
                owner: mcb.owner,
                size: new_paragraphs,
            }
            .write(machine, mcb_seg);

            // Свободный остаток наследует признак последнего
            MCB {
                signature: next_sig,
                owner: 0,
                size: excess.wrapping_sub(1),
            }
            .write(machine, next_seg);
        }

        coalesce(machine, first_seg);
        Ok(0)
    } else {
        if mcb.signature == MCB_SIGNATURE_LAST {
            return Err(mcb.size);
        }

        if mcb.signature != MCB_SIGNATURE_NON_LAST {
            log::warn!(
                "MCB modify grow: bad signature {:02X} at {:04X}",
                mcb.signature,
                mcb_seg
            );
            return Err(mcb.size);
        }

        let next_seg = mcb_seg.wrapping_add(1).wrapping_add(mcb.size);

        if next_seg <= mcb_seg || next_seg >= MAX_MCB_SEGMENT {
            return Err(mcb.size);
        }

        let next = MCB::read(machine, next_seg);

        if next.signature != MCB_SIGNATURE_LAST && next.signature != MCB_SIGNATURE_NON_LAST {
            log::warn!(
                "MCB modify grow: bad next signature {:02X} at {:04X}",
                next.signature,
                next_seg
            );
            return Err(mcb.size);
        }
        let combined = mcb.size.wrapping_add(1).wrapping_add(next.size);

        if next.owner == 0 && combined >= new_paragraphs {
            let rest = combined.wrapping_sub(new_paragraphs);
            let (final_size, new_sig) = if rest > 1 {
                let new_next = mcb_seg.wrapping_add(1).wrapping_add(new_paragraphs);
                MCB {
                    signature: next.signature,
                    owner: 0,
                    size: rest.wrapping_sub(1),
                }
                .write(machine, new_next);
                (new_paragraphs, MCB_SIGNATURE_NON_LAST)
            } else {
                (combined, next.signature)
            };

            MCB {
                size: final_size,
                signature: new_sig,
                ..mcb
            }
            .write(machine, mcb_seg);

            coalesce(machine, first_seg);
            Ok(0)
        } else {
            // возвращаем ошибку с максимальным доступным размером
            let max = max_available_at(machine, first_seg, data_segment);
            Err(max)
        }
    }
}

// Ver: 1 File: crate/dos/src/mcb/alloc.rs
//! Выделение и освобождение блоков памяти, слияние свободных соседей.

use bus::Machine;

use crate::consts::{MCB_SIGNATURE_LAST, MCB_SIGNATURE_NON_LAST, MAX_MCB_SEGMENT};

use super::{valid_mcb_signature, MCB};

pub fn allocate(machine: &mut dyn Machine, first_seg: u16, paragraphs: u16) -> Option<u16> {
    let mut seg = first_seg;
    loop {
        if seg >= MAX_MCB_SEGMENT {
            log::warn!("MCB allocate: walked past MAX_MCB_SEGMENT at {:04X}", seg);
            break;
        }
        let mcb = MCB::read(machine, seg);

        if !valid_mcb_signature(mcb.signature) {
            log::warn!(
                "MCB allocate: bad signature {:02X} at {:04X}",
                mcb.signature,
                seg
            );
            break;
        }

        if mcb.owner == 0 && mcb.size >= paragraphs {
            // если блок больше, чем нужно, и можно разрезать (нужен минимум 1 параграф для нового MCB + 1 для данных)
            if mcb.size > paragraphs + 1 {
                let rest_seg = seg.wrapping_add(1).wrapping_add(paragraphs);
                let rest_size = mcb.size.wrapping_sub(paragraphs).wrapping_sub(1);

                // обновляем текущий MCB
                MCB {
                    signature: MCB_SIGNATURE_NON_LAST,
                    owner: 0x0001, // временный владелец (потом исправится на реальный PSP)
                    size: paragraphs,
                }
                .write(machine, seg);

                // создаём свободный остаток
                MCB {
                    signature: mcb.signature, // наследуем флаг последнего
                    owner: 0,
                    size: rest_size,
                }
                .write(machine, rest_seg);

                return Some(seg.wrapping_add(1));
            } else {
                // используем весь блок
                MCB {
                    owner: 0x0001,
                    ..mcb
                }
                .write(machine, seg);
                return Some(seg.wrapping_add(1));
            }
        }

        if mcb.signature == MCB_SIGNATURE_LAST {
            break;
        }

        // ✅ ЗАЩИТА: безопасное сложение и проверка на зацикливание
        let next_seg = seg.wrapping_add(1).wrapping_add(mcb.size);
        if next_seg <= seg {
            log::warn!(
                "MCB chain corrupted during allocate at segment {:04X}, breaking",
                seg
            );
            break;
        }
        seg = next_seg;
    }
    None
}

/// Освобождает блок памяти по сегменту данных (MCB = segment - 1).
/// Возвращает Ok(()) или Err(код ошибки DOS).
pub fn free(machine: &mut dyn Machine, first_seg: u16, data_segment: u16) -> Result<(), u16> {
    // ✅ ЗАЩИТА: сегмент 0 не может иметь MCB
    if data_segment == 0 {
        return Err(0x09);
    }

    let mcb_seg = data_segment - 1;
    let mut mcb = MCB::read(machine, mcb_seg);

    if mcb.owner == 0 {
        return Err(0x09); // уже свободен или повреждён
    }

    mcb.owner = 0;
    mcb.write(machine, mcb_seg);

    coalesce(machine, first_seg);
    Ok(())
}

pub(super) fn coalesce(machine: &mut dyn Machine, first_seg: u16) {
    let mut seg = first_seg;

    loop {
        if seg >= MAX_MCB_SEGMENT {
            log::warn!("MCB coalesce: walked past MAX_MCB_SEGMENT at {:04X}", seg);
            break;
        }

        let mcb = MCB::read(machine, seg);

        if !valid_mcb_signature(mcb.signature) {
            log::warn!(
                "MCB coalesce: bad signature {:02X} at {:04X}",
                mcb.signature,
                seg
            );
            break;
        }

        if mcb.signature == MCB_SIGNATURE_LAST {
            break;
        }

        let next_seg = seg.wrapping_add(1).wrapping_add(mcb.size);

        if next_seg <= seg || next_seg >= MAX_MCB_SEGMENT {
            log::warn!(
                "MCB coalesce: corrupted chain at segment {:04X}, breaking",
                seg
            );
            break;
        }

        let next = MCB::read(machine, next_seg);

        if !valid_mcb_signature(next.signature) {
            log::warn!(
                "MCB coalesce: bad next signature {:02X} at {:04X}",
                next.signature,
                next_seg
            );
            break;
        }

        if mcb.owner == 0 && next.owner == 0 {
            let new_size = mcb.size.wrapping_add(1).wrapping_add(next.size);

            MCB {
                size: new_size,
                signature: next.signature,
                ..mcb
            }
            .write(machine, seg);
        } else {
            seg = next_seg;
        }
    }
}

// Ver: 4 File: crate/dos/src/interrupts/bios/clock.rs

use bus::Machine;

use x86::flags;

use crate::system::DosSystem;

pub fn handle_int1a(sys: &mut DosSystem) {
    match sys.cpu.registers.ah() {
        0x00 => {
            // Q197=A: читаем BDA как есть — семантика перехвата INT 08h сохранена.
            let ticks = sys.machine.read_mem_u32(0x046C);
            let midnight = sys.machine.read_mem_u8(0x0470);
            sys.machine.write_mem_u8(0x0470, 0); // флаг сбрасывается чтением
            sys.cpu.registers.set_cx((ticks >> 16) as u16);
            sys.cpu.registers.set_dx(ticks as u16);
            sys.cpu.registers.set_al(midnight);
            let mut f = sys.cpu.registers.flags();
            f &= !flags::CF;
            sys.cpu.registers.set_flags(f);
            log::info!("INT 1Ah/00h: BDA ticks={:08X} midnight={}", ticks, midnight);
        }
        0x01 => {
            let ticks = ((sys.cpu.registers.cx() as u32) << 16) | sys.cpu.registers.dx() as u32;
            sys.machine.write_mem_u32(0x046C, ticks);
            sys.machine.write_mem_u8(0x0470, 0);
            let mut f = sys.cpu.registers.flags();
            f &= !flags::CF;
            sys.cpu.registers.set_flags(f);
            log::info!("INT 1Ah/01h: set BDA ticks={:08X}", ticks);
        }
        _ => {
            log::warn!("Unsupported INT 1Ah / AH={:02X}", sys.cpu.registers.ah());
            let mut f = sys.cpu.registers.flags();
            f |= flags::CF;
            sys.cpu.registers.set_flags(f);
        }
    }
}

pub fn handle_int08(sys: &mut DosSystem) {
    const BDA_TICK_COUNT: u32 = 0x046C;
    const BDA_MIDNIGHT_FLAG: u32 = 0x0470;
    const TICKS_PER_DAY: u32 = 0x0018_00B0;

    let ticks = sys.machine.read_mem_u32(BDA_TICK_COUNT);
    let new_ticks = ticks.wrapping_add(1);

    if new_ticks >= TICKS_PER_DAY {
        sys.machine.write_mem_u32(BDA_TICK_COUNT, 0);
        sys.machine.write_mem_u8(BDA_MIDNIGHT_FLAG, 1);
    } else {
        sys.machine.write_mem_u32(BDA_TICK_COUNT, new_ticks);
    }

    sys.machine.out_port(0x20, 0x20);
    log::trace!("INT 8h (IRQ0) handled");
}

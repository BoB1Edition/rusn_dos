// Ver: 4 File: crate/dos/src/interrupts/bios/input.rs

use x86::flags;

use crate::system::DosSystem;

pub fn handle_int16(sys: &mut DosSystem) {
    let mut complete = true;
    match sys.cpu.registers.ah() {
        0x00 | 0x10 => {
            if let Some(key) = sys.machine.keyboard.pop_key() {
                sys.cpu.registers.set_ax(key);
            } else {
                // Не завершаем: IP остаётся на входе стаба, CPU исполнит
                // sti; hlt; jmp -4 и вернётся сюда на следующем тике.
                complete = false;
            }
        }
        0x01 => {
            let mut f = sys.cpu.registers.flags();
            if let Some(key) = sys.machine.keyboard.peek_key() {
                sys.cpu.registers.set_ax(key);
                f &= !flags::ZF;
            } else {
                f |= flags::ZF;
            }
            sys.cpu.registers.set_flags(f);
        }
        0x02 | 0x12 => {
            sys.cpu.registers.set_al(sys.machine.keyboard.shift_flags);
        }
        _ => {
            log::warn!("Unsupported INT 16h / AH={:02X}", sys.cpu.registers.ah());
        }
    }
    if complete {
        sys.suspended = None;
        // Выход из цикла ожидания — общий IRET-эпилог (Q234=B).
        sys.cpu.registers.set_ip(crate::ivt::IRET_EPILOGUE);
    } else {
        sys.suspend_for_key(0x16);
    }
}

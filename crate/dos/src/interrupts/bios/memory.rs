// Ver: 4 File: crate/dos/src/interrupts/bios/memory.rs

use x86::flags;

use crate::consts;
use crate::system::DosSystem;

pub fn handle_int15(sys: &mut DosSystem) {
    let ax = sys.cpu.registers.ax();

    match ax {
        0x8800..=0x88FF => {
            let mut f = sys.cpu.registers.flags();
            f &= !flags::CF; // CF=0 (Success)
            sys.cpu.registers.set_flags(f);
            let total_kb = consts::DOS_MEMORY_SIZE / 1024;
            let ext_mem_kb = total_kb.saturating_sub(1024);
            sys.cpu.registers.set_ax(ext_mem_kb as u16);
            log::info!("INT 15h/AH=88h: Extended Memory = {:#04X} KB", ext_mem_kb);
        }
        0x2400 => {
            let status = if sys.machine.a20_enabled { 1 } else { 0 };
            let mut f = sys.cpu.registers.flags();
            f &= !flags::CF;
            sys.cpu.registers.set_flags(f);
            sys.cpu.registers.set_al(status);
            log::info!("INT 15h/AX=2400h: A20 status query -> {}", status);
        }
        0x2401 => {
            if sys.machine_config.is_feature_locked("a20_enable") {
                log::warn!("INT 15h/AX=2401h: A20 enable BLOCKED by disable_change_flags");
                let mut f = sys.cpu.registers.flags();
                f |= flags::CF; // Возвращаем ошибку (Carry Flag = 1)
                sys.cpu.registers.set_flags(f);
                sys.cpu.registers.set_ah(0x86); // Функция не поддерживается / ошибка
                return;
            }

            sys.machine.a20_enabled = true;
            let mut f = sys.cpu.registers.flags();
            f &= !flags::CF;
            sys.cpu.registers.set_flags(f);
            sys.cpu.registers.set_ah(0);
            log::info!("INT 15h/AX=2401h: A20 gate ENABLED via BIOS");
        }
        0x2402 => {
            if sys.machine_config.is_feature_locked("a20_enable") {
                log::warn!("INT 15h/AX=2402h: A20 disable BLOCKED by disable_change_flags");
                let mut f = sys.cpu.registers.flags();
                f |= flags::CF;
                sys.cpu.registers.set_flags(f);
                sys.cpu.registers.set_ah(0x86);
                return;
            }

            sys.machine.a20_enabled = false;
            let mut f = sys.cpu.registers.flags();
            f &= !flags::CF;
            sys.cpu.registers.set_flags(f);
            sys.cpu.registers.set_ah(0);
            log::info!("INT 15h/AX=2402h: A20 gate DISABLED via BIOS");
        }
        0x2403 => {
            let status = if sys.machine.a20_enabled { 1 } else { 0 };
            let mut f = sys.cpu.registers.flags();
            f &= !flags::CF;
            sys.cpu.registers.set_flags(f);
            sys.cpu.registers.set_ah(status);
            log::info!("INT 15h/AX=2403h: A20 status = {}", status);
        }
        _ => {
            let mut f = sys.cpu.registers.flags();
            f |= flags::CF;
            sys.cpu.registers.set_flags(f);
            log::warn!("INT 15h/AX={:#04x}: unsupported", ax);
            sys.cpu.registers.set_ah(0x86);
        }
    }
}

pub fn handle_int12(sys: &mut DosSystem) {
    // Возвращаем размер непрерывной low memory в КБ (стандартно 640 КБ)
    let memory_kb = 640u16;
    sys.cpu.registers.set_ax(memory_kb);
    let mut f = sys.cpu.registers.flags();
    f &= !flags::CF;
    sys.cpu.registers.set_flags(f);
    log::info!("INT 12h: Returned low memory size = {} KB", memory_kb);
}

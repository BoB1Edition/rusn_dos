// Ver: 4 File: crate/dos/src/ivt.rs
//! IVT и BIOS-трамплины (T0.3.1…T0.3.3).
//!
//! Трамплин — НЕ выдуманный опкод, а реальные инструкции в памяти BIOS (P7).
//! Q233=B: 4 байта на вектор, база F000:0200, конец F000:05FF.
//! Q230=A: NATIVE_VECTORS — единственный владелец ответа «что обслуживаем сами».
//! Q231=B: INT n всегда кладёт кадр; сервис запускается по АДРЕСУ трамплина.

use bus::Machine;

const IVT_BASE: u32 = 0x00000;

pub const BIOS_SEG: u16 = 0xF000;
/// НЕ 0100: там была точка входа INT 67h (Б312 — растворился, маркер не нужен).
pub const STUB_BASE: u16 = 0x0200;
pub const STUB_STRIDE: u16 = 4;
pub const STUB_END: u16 = STUB_BASE + 256 * STUB_STRIDE; // 0x0600
/// Общий IRET-эпилог: «сервис завершён». В слот 16h CF не влезает (Q234=B).
pub const IRET_EPILOGUE: u16 = 0x00FE;

/// Векторы с нативной реализацией. ОБЯЗАН совпадать с ветками
/// `interrupts::dispatch` — паритет закреплён тестом (P2).
pub const NATIVE_VECTORS: &[u8] = &[
    0x08, 0x09, 0x10, 0x12, 0x15, 0x16, 0x1A, 0x1C, 0x20, 0x21, 0x2F, 0x67,
];

/// Исключения real mode. 0x08 здесь НЕТ: в real mode это IRQ0, а не #DF.
/// 0x02 (NMI) тоже нет — аппаратный, не fault.
pub const EXCEPTION_VECTORS: &[u8] = &[0x00, 0x01, 0x03, 0x04, 0x05, 0x06, 0x07];

#[inline]
pub fn is_native(vector: u8) -> bool { NATIVE_VECTORS.contains(&vector) }

#[inline]
pub fn is_exception(vector: u8) -> bool { EXCEPTION_VECTORS.contains(&vector) }

#[inline]
pub fn stub_ip(vector: u8) -> u16 { STUB_BASE + vector as u16 * STUB_STRIDE }

#[inline]
fn phys(seg: u16, off: u16) -> u32 { ((seg as u32) << 4) + off as u32 }

/// (CS, IP) вектора из IVT.
#[inline]
pub fn vector_addr(machine: &dyn Machine, vector: u8) -> (u16, u16) {
    let a = IVT_BASE + (vector as u32) * 4;
    (machine.read_mem_u16(a + 2), machine.read_mem_u16(a))
}

/// Гость не перехватил вектор: IVT указывает на наш трамплин (Q236=A).
#[inline]
pub fn is_default(machine: &dyn Machine, vector: u8) -> bool {
    vector_addr(machine, vector) == (BIOS_SEG, stub_ip(vector))
}

/// Какой нативный вектор начинается по этому CS:IP.
/// Ровно вход, не середина стаба: попадание на NOP/IRET сервис не запускает.
pub fn native_vector_at(cs: u16, ip: u16) -> Option<u8> {
    if cs != BIOS_SEG || ip < STUB_BASE || ip >= STUB_END { return None; }
    let off = ip - STUB_BASE;
    if off % STUB_STRIDE != 0 { return None; }
    let v = (off / STUB_STRIDE) as u8;
    if is_native(v) { Some(v) } else { None }
}

/// Байты стаба — реальные инструкции.
fn stub_bytes(vector: u8) -> [u8; 4] {
    match vector {
        // Q233=B / Б313: цепочка 1Ch НАСТОЯЩЕЙ инструкцией. Адрес возврата
        // (stub+2) кладёт CPU, а не нативный raise_interrupt — иначе двойной тик.
        0x08 => [0xCD, 0x1C, 0x90, 0xCF], // int 1Ch; nop; iret
        // Q234=B: цикл ожидания клавиши. jmp -4 возвращается на ВХОД,
        // где gate снова запускает нативную проверку буфера.
        0x16 => [0xFB, 0xF4, 0xEB, 0xFC], // sti; hlt; jmp $-4
        _ => [0x90, 0x90, 0x90, 0xCF],    // nop; nop; nop; iret
    }
}

pub fn write_stubs(machine: &mut dyn Machine) {
    for v in 0..=255u8 {
        let base = phys(BIOS_SEG, stub_ip(v));
        for (i, b) in stub_bytes(v).iter().enumerate() {
            machine.write_mem_u8(base + i as u32, *b);
        }
    }
    machine.write_mem_u8(phys(BIOS_SEG, IRET_EPILOGUE), 0xCF);
}

pub fn init_ivt(machine: &mut dyn Machine) {
    write_stubs(machine);
    // Все 256 векторов — на свои трамплины. Единый «дефолт» даёт проверку
    // перехвата сравнением адресов (Q236=A) и делает IRET реальным.
    for v in 0..=255u8 {
        set_vector(machine, v, BIOS_SEG, stub_ip(v));
    }
    log::info!("IVT initialized: 256 vectors -> F000:{:04X}..{:04X}", STUB_BASE, STUB_END - 1);
}

fn set_vector(machine: &mut dyn Machine, vector: u8, cs: u16, ip: u16) {
    let addr = IVT_BASE + (vector as u32) * 4;
    machine.write_mem_u16(addr, ip);
    machine.write_mem_u16(addr + 2, cs);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::system::DosSystem;
    use bus::Motherboard;
    use emu_config::{EnvironmentConfig, MachineConfig, TimeConfig};
    use x86::cpu::X86Cpu;

    fn mb() -> Motherboard {
        Motherboard::new(
            crate::consts::DOS_MEMORY_SIZE,
            x86::model::CpuModel::default().cpu_hz_nz(),
        )
    }

    #[test]
    fn stub_layout_is_uniform_and_inside_bios() {
        assert_eq!(stub_ip(0x00), 0x0200);
        assert_eq!(stub_ip(0x08), 0x0220);
        assert_eq!(stub_ip(0x16), 0x0258);
        assert_eq!(stub_ip(0xFF), 0x05FC);
        assert_eq!(STUB_END, 0x0600);
        assert!(STUB_BASE > 0x0100);
        assert!(phys(BIOS_SEG, STUB_END - 1) < 0xFE000, "не залезать в VBE ROM");
        assert!(IRET_EPILOGUE < STUB_BASE, "эпилог вне таблицы");
    }

    /// В памяти лежат РЕАЛЬНЫЕ инструкции, а не нули (P7, Б29).
    #[test]
    fn stubs_contain_real_iret() {
        let mut m = mb();
        assert!(
            m.memory.len() > phys(BIOS_SEG, STUB_END - 1) as usize,
            "предусловие: машина без BIOS-области, стабы писать некуда"
        );
        write_stubs(&mut m);
        for v in [0x00u8, 0x11, 0x21, 0xFF] {
            let b = phys(BIOS_SEG, stub_ip(v));
            assert_eq!(m.read_mem_u8(b), 0x90, "вектор {v:02X}h");
            assert_eq!(m.read_mem_u8(b + 3), 0xCF, "IRET в конце слота");
        }
        assert_eq!(m.read_mem_u8(phys(BIOS_SEG, IRET_EPILOGUE)), 0xCF);
    }

    /// Специализации: цепочка 08h и цикл ожидания 16h (Q233=B, Q234=B).
    #[test]
    fn chain_and_wait_stubs_are_real_instructions() {
        let mut m = mb();
        write_stubs(&mut m);
        let b8 = phys(BIOS_SEG, stub_ip(0x08));
        assert_eq!(m.read_mem_u8(b8), 0xCD, "int opcode");
        assert_eq!(m.read_mem_u8(b8 + 1), 0x1C, "вектор 1Ch");
        assert_eq!(m.read_mem_u8(b8 + 3), 0xCF);
        let b16 = phys(BIOS_SEG, stub_ip(0x16));
        assert_eq!(m.read_mem_u8(b16), 0xFB, "sti");
        assert_eq!(m.read_mem_u8(b16 + 1), 0xF4, "hlt");
        assert_eq!(m.read_mem_u8(b16 + 2), 0xEB, "jmp rel8");
        // disp = -4 от адреса ПОСЛЕ jmp (stub+4) → возврат на вход.
        assert_eq!(m.read_mem_u8(b16 + 3) as i8, -4);
    }

    #[test]
    fn native_vector_at_recognizes_only_entries() {
        assert_eq!(native_vector_at(BIOS_SEG, stub_ip(0x21)), Some(0x21));
        assert_eq!(native_vector_at(BIOS_SEG, stub_ip(0x08)), Some(0x08));
        for d in 1..STUB_STRIDE {
            assert_eq!(native_vector_at(BIOS_SEG, stub_ip(0x21) + d), None);
        }
        assert_eq!(native_vector_at(BIOS_SEG, stub_ip(0x00)), None);
        assert_eq!(native_vector_at(0x1000, stub_ip(0x21)), None);
        assert_eq!(native_vector_at(BIOS_SEG, STUB_BASE - 1), None);
        assert_eq!(native_vector_at(BIOS_SEG, STUB_END), None);
    }

    /// Все векторы указывают на свой стаб; перехват распознаётся сравнением.
    #[test]
    fn all_vectors_default_and_hook_is_detected() {
        let mut m = mb();
        init_ivt(&mut m);
        for v in 0..=255u8 {
            assert_eq!(vector_addr(&m, v), (BIOS_SEG, stub_ip(v)), "вектор {v:02X}h");
            assert!(is_default(&m, v));
        }
        set_vector(&mut m, 0x08, 0x2000, 0x0000);
        assert!(!is_default(&m, 0x08), "перехват обязан распознаваться");
        assert!(is_default(&m, 0x1C), "остальные не затронуты");
    }

    /// 0x08 в real mode — IRQ0, а не #DF; NMI аппаратный.
    #[test]
    fn exception_table_excludes_irq_and_nmi() {
        assert!(is_exception(0x00) && is_exception(0x06));
        assert!(!is_exception(0x08), "IRQ0 не исключение");
        assert!(!is_exception(0x02), "NMI не fault");
        assert!(!is_exception(0x0D), "real mode: 0Dh = IRQ5, не #GP");
        for v in EXCEPTION_VECTORS {
            assert!(!is_native(*v), "исключение не может быть нативным сервисом");
        }
    }

    /// P2 / AGENT §7.10: таблица совпадает с ПРОВОДКОЙ (dispatch).
    #[test]
    fn native_table_matches_dispatch() {
        let mut sys = DosSystem::new(
            mb(), X86Cpu::new(),
            MachineConfig::default(), TimeConfig::default(), EnvironmentConfig::default(),
        );
        for v in 0..=255u8 {
            sys.cpu.stop = None;
            sys.program_terminated = false;
            sys.suspended = None;
            sys.cpu.resume();
            crate::interrupts::dispatch(&mut sys, v);
            assert_eq!(
                sys.cpu.stop.is_none(), is_native(v),
                "вектор {v:02X}h: dispatch и NATIVE_VECTORS разошлись"
            );
        }
    }

    #[test]
    fn native_table_is_sorted_and_unique() {
        assert_eq!(NATIVE_VECTORS.len(), 12);
        for w in NATIVE_VECTORS.windows(2) {
            assert!(w[0] < w[1], "дубль или порядок: {:02X?}", w);
        }
    }
}
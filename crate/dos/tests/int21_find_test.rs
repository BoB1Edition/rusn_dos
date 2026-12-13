// Ver: 4 File: crate/dos/tests/int21_find_test.rs

use bus::{Machine, Motherboard};
use dos::{DiskDriver, DosSystem};
use emu_config::{EnvironmentConfig, MachineConfig, TimeConfig};
use x86::cpu::X86Cpu;

const DTA_A: u32 = 0x20000; // 0x2000:0x0000
const DTA_B: u32 = 0x20100; // 0x2000:0x0100

fn tmp_root(tag: &str) -> std::path::PathBuf {
    let p = std::env::temp_dir().join(format!("rusn_dos_{}_{}", tag, std::process::id()));
    let _ = std::fs::remove_dir_all(&p);
    std::fs::create_dir_all(&p).unwrap();
    std::fs::write(p.join("A.TXT"), b"a").unwrap();
    std::fs::write(p.join("B.TXT"), b"b").unwrap();
    p
}

fn system(root: std::path::PathBuf) -> DosSystem {
    let mut sys = DosSystem::new(
        Motherboard::new(0x40000, x86::model::CpuModel::default().cpu_hz_nz()),
        X86Cpu::new(),
        MachineConfig::default(),
        TimeConfig::default(),
        EnvironmentConfig::default(),
    );
    sys.filesystem
        .add_driver(DiskDriver { letter: 'C', root_path: root, read_only: false })
        .unwrap();
    sys
}

fn put_str(sys: &mut DosSystem, seg: u16, off: u16, s: &str) {
    for (i, b) in s.bytes().enumerate() {
        sys.write_u8(seg, off.wrapping_add(i as u16), b);
    }
    sys.write_u8(seg, off.wrapping_add(s.len() as u16), 0);
    sys.cpu.registers.set_ds(seg);
    sys.cpu.registers.set_dx(off);
}

fn set_dta(sys: &mut DosSystem, seg: u16, off: u16) {
    sys.cpu.registers.set_ds(seg);
    sys.cpu.registers.set_dx(off);
    sys.cpu.registers.set_ah(0x1A);
    dos::interrupts::dispatch(sys, 0x21);
}

fn dta_name(sys: &DosSystem, phys: u32) -> String {
    let mut v = Vec::new();
    for i in 0..13u32 {
        let b = sys.machine.read_mem_u8(phys + 0x1E + i);
        if b == 0 {
            break;
        }
        v.push(b);
    }
    String::from_utf8_lossy(&v).into_owned()
}

/// Б262: FindNext после переноса 43 байт DTA в другой буфер.
#[test]
fn find_next_survives_dta_move() {
    let root = tmp_root("dtamove");
    let mut sys = system(root.clone());

    set_dta(&mut sys, 0x2000, 0x0000);
    put_str(&mut sys, 0x2000, 0x0200, "*.*");
    sys.cpu.registers.set_ah(0x4E);
    sys.cpu.registers.set_cx(0);
    dos::interrupts::dispatch(&mut sys, 0x21);
    assert!(!x86::flags::test_cf(sys.cpu.registers.flags()), "FindFirst failed");
    let n1 = dta_name(&sys, DTA_A);

    // копируем DTA целиком, как это делает программа
    for i in 0..43u32 {
        let b = sys.machine.read_mem_u8(DTA_A + i);
        sys.write_phys_u8(DTA_B + i, b);
    }
    set_dta(&mut sys, 0x2000, 0x0100);

    sys.cpu.registers.set_ah(0x4F);
    dos::interrupts::dispatch(&mut sys, 0x21);
    assert!(
        !x86::flags::test_cf(sys.cpu.registers.flags()),
        "Б262: FindNext обязан найти контекст по id из перенесённого DTA"
    );
    let n2 = dta_name(&sys, DTA_B);
    assert_ne!(n1, n2, "должна вернуться следующая запись");
    assert!(n2 == "A.TXT" || n2 == "B.TXT", "неожиданное имя: {n2}");

    let _ = std::fs::remove_dir_all(&root);
}
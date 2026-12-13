// Ver: 4 File: crate/dos/tests/int21_file_test.rs
use bus::Motherboard;
use dos::{DiskDriver, DosSystem};
use emu_config::{EnvironmentConfig, MachineConfig, TimeConfig};
use x86::cpu::X86Cpu;

fn tmp_root(tag: &str) -> std::path::PathBuf {
    let p = std::env::temp_dir().join(format!("rusn_dos_{}_{}", tag, std::process::id()));
    std::fs::create_dir_all(&p).unwrap();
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

/// ASCIZ по DS:DX; возвращает выставленные регистры.
fn put_path(sys: &mut DosSystem, seg: u16, off: u16, s: &str) {
    for (i, b) in s.bytes().enumerate() {
        sys.write_u8(seg, off.wrapping_add(i as u16), b);
    }
    sys.write_u8(seg, off.wrapping_add(s.len() as u16), 0);
    sys.cpu.registers.set_ds(seg);
    sys.cpu.registers.set_dx(off);
}

/// Б211: AH=40 обязан записать РЕАЛЬНЫЕ байты из DS:DX, а не нули.
#[test]
fn int21_write_writes_guest_bytes_not_zeros() {
    let root = tmp_root("wr");
    let mut sys = system(root.clone());

    // AH=3Ch: создать C:\OUT.TXT
    put_path(&mut sys, 0x2000, 0x0000, "C:\\OUT.TXT");
    sys.cpu.registers.set_ah(0x3C);
    sys.cpu.registers.set_cx(0);
    dos::interrupts::dispatch(&mut sys, 0x21);
    assert!(!x86::flags::test_cf(sys.cpu.registers.flags()), "create failed");
    let handle = sys.cpu.registers.ax();

    // Данные кладём в память гостя.
    let payload = b"HELLO";
    for (i, b) in payload.iter().enumerate() {
        sys.write_u8(0x2000, 0x0100 + i as u16, *b);
    }
    sys.cpu.registers.set_ah(0x40);
    sys.cpu.registers.set_bx(handle);
    sys.cpu.registers.set_cx(payload.len() as u16);
    sys.cpu.registers.set_ds(0x2000);
    sys.cpu.registers.set_dx(0x0100);
    dos::interrupts::dispatch(&mut sys, 0x21);
    assert!(!x86::flags::test_cf(sys.cpu.registers.flags()), "write failed");
    assert_eq!(sys.cpu.registers.ax() as usize, payload.len());

    // AH=3E: закрыть, чтобы данные попали на диск.
    sys.cpu.registers.set_ah(0x3E);
    sys.cpu.registers.set_bx(handle);
    dos::interrupts::dispatch(&mut sys, 0x21);

    assert_eq!(std::fs::read(root.join("OUT.TXT")).unwrap(), payload);
    let _ = std::fs::remove_dir_all(&root);
}

/// Б174: AH=3Dh в режиме write-only НЕ должен обнулять существующий файл.
#[test]
fn int21_open_write_only_preserves_content() {
    let root = tmp_root("open");
    std::fs::write(root.join("A.TXT"), b"KEEPME").unwrap();
    let mut sys = system(root.clone());

    put_path(&mut sys, 0x2000, 0x0000, "C:\\A.TXT");
    sys.cpu.registers.set_ah(0x3D);
    sys.cpu.registers.set_al(1); // write-only
    dos::interrupts::dispatch(&mut sys, 0x21);
    assert!(!x86::flags::test_cf(sys.cpu.registers.flags()), "open failed");
    let handle = sys.cpu.registers.ax();

    sys.cpu.registers.set_ah(0x3E);
    sys.cpu.registers.set_bx(handle);
    dos::interrupts::dispatch(&mut sys, 0x21);

    assert_eq!(std::fs::read(root.join("A.TXT")).unwrap(), b"KEEPME");
    let _ = std::fs::remove_dir_all(&root);
}


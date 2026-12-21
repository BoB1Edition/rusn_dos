// Ver: 4 File: crate/dos/tests/loader_test.rs
use dos::consts::{MAX_MCB_SEGMENT, MCB_SIGNATURE_LAST};
use dos::loader::{com_loader::ComLoader, exe_loader::ExeLoader};
use dos::mcb::{self, MCB};
use emu_config::{EnvironmentConfig, MachineConfig, TimeConfig};
use x86::cpu::X86Cpu;

fn tmp(tag: &str) -> std::path::PathBuf {
    let p = std::env::temp_dir().join(format!("rusn_dos_load_{}_{}.bin", tag, std::process::id()));
    p
}

/// Синтетический MZ: заголовок 512 Б (e_cparhdr=32), релокаций нет.
fn mz(e_cp: u16, e_cblp: u16, e_minep: u16, file_len: usize) -> Vec<u8> {
    let mut v = vec![0u8; file_len.max(64)];
    v[0..2].copy_from_slice(&0x5A4Du16.to_le_bytes());
    v[2..4].copy_from_slice(&e_cblp.to_le_bytes());
    v[4..6].copy_from_slice(&e_cp.to_le_bytes());
    v[8..10].copy_from_slice(&32u16.to_le_bytes());
    v[10..12].copy_from_slice(&e_minep.to_le_bytes());
    v[16..18].copy_from_slice(&0x0100u16.to_le_bytes()); // SP
    v[24..26].copy_from_slice(&0x0040u16.to_le_bytes()); // offset таблицы релокаций
    v
}

fn write(tag: &str, bytes: &[u8]) -> std::path::PathBuf {
    let p = tmp(tag);
    std::fs::write(&p, bytes).unwrap();
    p
}

/// Б74: грузится образ из заголовка, а не «весь файл минус заголовок».
#[test]
fn exe_loads_image_from_header() {
    let p = write("ok", &mz(10, 0, 0, 5120));
    let mut l = ExeLoader::from_file(&p).unwrap();
    let sys = l
        .exec(
            X86Cpu::new(),
            &MachineConfig::default(),
            &TimeConfig::default(),
            &EnvironmentConfig::default(),
            vec![],
        )
        .expect("load ok");
    assert_eq!(sys.cpu.registers.cs(), 0x1000);
    assert!(
        x86::flags::test_if(sys.cpu.registers.flags()),
        "Б73: IF=1 на входе"
    );
    let _ = std::fs::remove_file(&p);
}

/// Б213: заголовок заявляет больше, чем есть в файле → ошибка формата.
#[test]
fn exe_truncated_image_is_rejected() {
    let p = write("trunc", &mz(10, 0, 0, 4000)); // заявлено 5120, в файле 4000
    let mut l = ExeLoader::from_file(&p).unwrap();
    assert!(
        l.exec(
            X86Cpu::new(),
            &MachineConfig::default(),
            &TimeConfig::default(),
            &EnvironmentConfig::default(),
            vec![]
        )
        .is_err()
    );
    let _ = std::fs::remove_file(&p);
}

/// Б215: образ+BSS больше конвенциональной памяти → ошибка, а не паника/порча VGA.
#[test]
fn exe_too_big_for_conventional_memory_is_rejected() {
    let p = write("big", &mz(10, 0, 0xFFFF, 5120)); // BSS ≈ 1 МБ
    let mut l = ExeLoader::from_file(&p).unwrap();
    assert!(
        l.exec(
            X86Cpu::new(),
            &MachineConfig::default(),
            &TimeConfig::default(),
            &EnvironmentConfig::default(),
            vec![]
        )
        .is_err()
    );
    let _ = std::fs::remove_file(&p);
}

/// Б77: COM больше 64 КБ отклоняется.
#[test]
fn com_over_64kb_is_rejected() {
    let p = write("com_big", &vec![0x90u8; 0x10000]);
    let l = ComLoader::from_file(&p).unwrap();
    assert!(
        l.exec(
            X86Cpu::new(),
            &MachineConfig::default(),
            &TimeConfig::default(),
            &EnvironmentConfig::default(),
            vec![]
        )
        .is_err()
    );
    let _ = std::fs::remove_file(&p);
}

/// Б77: максимальный легальный COM (0xFF00) грузится.
#[test]
fn com_max_size_loads() {
    let p = write("com_max", &vec![0x90u8; 0xFF00]);
    let l = ComLoader::from_file(&p).unwrap();
    let sys = l
        .exec(
            X86Cpu::new(),
            &MachineConfig::default(),
            &TimeConfig::default(),
            &EnvironmentConfig::default(),
            vec![],
        )
        .expect("max COM must load");
    assert_eq!(sys.cpu.registers.ip(), 0x0100);
    assert_eq!(sys.cpu.registers.sp(), 0xFFFE);
    let _ = std::fs::remove_file(&p);
}

/// Б216: образ+BSS ровно 576 КБ -> MCB программы 'Z', свободного блока нет.
#[test]
fn exe_exact_fit_uses_last_mcb_and_no_free_block() {
    // образ 4608 Б + BSS 585216 Б = 589824 Б = ровно 576 КБ
    let p = write("exact", &mz(10, 0, 36576, 5120));
    let mut l = ExeLoader::from_file(&p).unwrap();
    let sys = l
        .exec(
            X86Cpu::new(),
            &MachineConfig::default(),
            &TimeConfig::default(),
            &EnvironmentConfig::default(),
            vec![],
        )
        .expect("exact fit must load");

    let psp = 0x1000u16 - 0x10;
    let m = MCB::read(&sys.machine, psp - 1);
    assert_eq!(m.signature, MCB_SIGNATURE_LAST);
    assert_eq!(m.owner, psp);
    assert_eq!(m.size, 0x10 + (MAX_MCB_SEGMENT - 0x1000));
    assert_eq!(mcb::max_available(&sys.machine, sys.first_mcb_segment), 0);

    let _ = std::fs::remove_file(&p);
}

/// T0.7.3: загрузчик обязан использовать ПЕРЕДАННЫЙ CPU, а не создавать свой.
#[test]
fn exe_loader_uses_provided_cpu() {
    let p = write("cpu_exe", &mz(10, 0, 0, 5120));
    let mut cpu = X86Cpu::new();
    cpu.set_model(x86::model::CpuModel::I80386);
    let mut l = ExeLoader::from_file(&p).unwrap();
    let sys = l
        .exec(
            cpu,
            &MachineConfig::default(),
            &TimeConfig::default(),
            &EnvironmentConfig::default(),
            vec![],
        )
        .unwrap();
    assert_eq!(sys.cpu.model(), x86::model::CpuModel::I80386);
    let _ = std::fs::remove_file(&p);
}

#[test]
fn com_loader_uses_provided_cpu() {
    let p = write("cpu_com", &[0x90, 0xF4]);
    let mut cpu = X86Cpu::new();
    cpu.set_model(x86::model::CpuModel::I80286);
    let l = ComLoader::from_file(&p).unwrap();
    let sys = l
        .exec(
            cpu,
            &MachineConfig::default(),
            &TimeConfig::default(),
            &EnvironmentConfig::default(),
            vec![],
        )
        .unwrap();
    assert_eq!(sys.cpu.model(), x86::model::CpuModel::I80286);
    let _ = std::fs::remove_file(&p);
}

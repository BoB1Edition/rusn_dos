// Ver: 1 File: crate/dos/tests/fs_config_test.rs

use dos::filesystem::OpenSearch;
use dos::{DiskDriver, FileSystem};
use emu_config::FilesystemConfig;
use std::path::PathBuf;
use std::time::{Duration, UNIX_EPOCH};

fn root(tag: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!("rusn_fs_cfg_{}_{}", tag, std::process::id()));
    let _ = std::fs::remove_dir_all(&p);
    std::fs::create_dir_all(p.join("TOOLS")).unwrap();
    std::fs::write(p.join("TOOLS").join("DATA.ASM"), b"T").unwrap();
    std::fs::write(p.join("LONGFILENAME.TXT"), b"L").unwrap();
    p
}

fn driver(r: &PathBuf) -> DiskDriver {
    DiskDriver { letter: 'C', root_path: r.clone(), read_only: false }
}

#[test]
fn apply_config_wires_filesystem_policy() {
    let r = root("wire");
    let mut fs = FileSystem::new();
    fs.apply_config(&FilesystemConfig {
        open_search: "append".into(),
        append_path: vec!["C:\\TOOLS".into()],
        tz_offset_minutes: 60,
        attr_store: "off".into(),
        ..FilesystemConfig::default()
    });
    fs.add_driver(driver(&r)).unwrap();

    assert_eq!(fs.open_search(), OpenSearch::Append);
    // DATA.ASM лежит только в TOOLS — найти его может лишь append_path
    let h = fs.open_file("DATA.ASM", 0).expect("append_path должен работать");
    fs.close_file(h).unwrap();

    // 400_000_000 с = 15:06:40 UTC (после 1980, без клампа)
    let t = UNIX_EPOCH + Duration::from_secs(400_000_000);
    let (_, mine) = fs.dos_datetime(t);
    let (_, utc) = FileSystem::new().dos_datetime(t);
    assert_eq!((mine >> 11) - (utc >> 11), 1, "tz_offset_minutes = 60 даёт +1 час");

    let _ = std::fs::remove_dir_all(&r);
}

/// Порядок: attr_store=off применён ДО add_driver → sidecar не создаётся.
#[test]
fn attr_store_off_applied_before_add_driver() {
    let r = root("off");
    let mut fs = FileSystem::new();
    fs.apply_config(&FilesystemConfig {
        attr_store: "off".into(),
        ..FilesystemConfig::default()
    });
    fs.add_driver(driver(&r)).unwrap();
    let _ = fs.find_first("C:\\*.*", 0, 0x1000); // провоцируем генерацию алиаса
    fs.flush_attr();
    assert!(!r.join("fs_attr.toml").exists(), "attr_store=off не должен писать");
    let _ = std::fs::remove_dir_all(&r);
}

/// Контроль: флаг действительно течёт из конфига, а не всегда «off».
#[test]
fn attr_store_auto_creates_sidecar() {
    let r = root("auto");
    let mut fs = FileSystem::new();
    fs.apply_config(&FilesystemConfig::default()); // auto
    fs.add_driver(driver(&r)).unwrap();
    let _ = fs.find_first("C:\\*.*", 0, 0x1000);
    fs.flush_attr();
    assert!(r.join("fs_attr.toml").exists(), "attr_store=auto должен писать");
    let _ = std::fs::remove_dir_all(&r);
}
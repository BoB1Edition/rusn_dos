// Ver: 3 File: crate/dos/tests/lfn_test.rs
use dos::{DiskDriver, FileSystem};
use std::path::PathBuf;

fn root(tag: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!("rusn_dos_lfn_{}_{}", tag, std::process::id()));
    let _ = std::fs::remove_dir_all(&p);
    std::fs::create_dir_all(&p).unwrap();
    std::fs::write(p.join("LONGFILENAME.TXT"), b"L").unwrap();
    std::fs::write(p.join("ANOTHERLONGFILE.TXT"), b"A").unwrap();
    std::fs::write(p.join("README"), b"R").unwrap();
    p
}

fn fs_at(r: PathBuf, store: bool) -> FileSystem {
    let mut fs = FileSystem::new();
    fs.set_attr_store_enabled(store);
    fs.add_driver(DiskDriver { letter: 'C', root_path: r, read_only: false }).unwrap();
    fs
}

fn collect(fs: &mut FileSystem, path: &str, attr: u8) -> Vec<String> {
    let dta = 0x1000;
    let mut out = Vec::new();
    if let Ok(Some((id, f))) = fs.find_first(path, attr, dta) {
        out.push(f.name_83);
        while let Ok(Some(f)) = fs.find_next(id) {
            out.push(f.name_83);
        }
    }
    out.sort();
    out
}

/// Оракул PROBE2.OUT: ~1-алиасы и матч по КОРОТКОМУ имени.
#[test]
fn long_names_get_persistent_aliases() {
    let r = root("alias");
    let mut fs = fs_at(r.clone(), false);
    assert_eq!(
        collect(&mut fs, "C:\\*.*", 0),
        vec!["ANOTHE~1.TXT".to_string(), "LONGFI~1.TXT".to_string(), "README".to_string()]
    );
    // "LONG*" не матчит LONGFI~1.TXT: расширение шаблона пустое
    assert!(collect(&mut fs, "C:\\LONG*", 0).is_empty());
    assert_eq!(collect(&mut fs, "C:\\LONGFI~1.TXT", 0), vec!["LONGFI~1.TXT".to_string()]);
    let _ = std::fs::remove_dir_all(&r);
}

/// Открытие по алиасу находит реальный длинный файл.
#[test]
fn open_by_alias_resolves_host_file() {
    let r = root("open");
    let mut fs = fs_at(r.clone(), false);
    let _ = collect(&mut fs, "C:\\*.*", 0);
    let h = fs.open_file("C:\\LONGFI~1.TXT", 0).expect("open by alias");
    let mut buf = [0u8; 4];
    let n = fs.read_file(h, &mut buf).unwrap();
    assert_eq!(&buf[..n as usize], b"L");
    fs.close_file(h).unwrap();
    let _ = std::fs::remove_dir_all(&r);
}

/// Персистентность: алиасы переживают пересоздание FileSystem.
#[test]
fn aliases_persist_across_instances() {
    let r = root("persist");
    {
        let mut fs = fs_at(r.clone(), true);
        let first = collect(&mut fs, "C:\\*.*", 0);
        assert!(first.contains(&"LONGFI~1.TXT".to_string()));
        fs.flush_attr();
    }
    assert!(r.join("fs_attr.toml").exists(), "sidecar должен быть создан");
    {
        let mut fs = fs_at(r.clone(), true);
        assert_eq!(collect(&mut fs, "C:\\*.*", 0), vec![
            "ANOTHE~1.TXT".to_string(), "LONGFI~1.TXT".to_string(), "README".to_string()
        ]);
    }
    let _ = std::fs::remove_dir_all(&r);
}

/// Атрибуты через sidecar: hidden исключается при attr=0 (в отличие от DOSBox).
#[test]
fn sidecar_attributes_drive_filtering() {
    let r = root("attr");
    let mut fs = fs_at(r.clone(), false);
    fs.set_path_attributes("C:\\README", 0x02).unwrap();
    assert_eq!(fs.path_attributes("C:\\README").unwrap(), 0x02);
    let visible = collect(&mut fs, "C:\\*.*", 0);
    assert!(!visible.contains(&"README".to_string()));
    let with_hidden = collect(&mut fs, "C:\\*.*", 0x02);
    assert!(with_hidden.contains(&"README".to_string()));
    let _ = std::fs::remove_dir_all(&r);
}

/// Q85: attr_store=off не пишет на диск.
#[test]
fn attr_store_off_writes_nothing() {
    let r = root("off");
    {
        let mut fs = fs_at(r.clone(), false);
        let _ = collect(&mut fs, "C:\\*.*", 0);
        fs.flush_attr();
    }
    assert!(!r.join("fs_attr.toml").exists());
    let _ = std::fs::remove_dir_all(&r);
}

/// Б265: sidecar не виден гостю ни в листинге, ни по точному имени.
#[test]
fn sidecar_is_invisible_to_findfirst() {
    let r = root("invisible");
    {
        let mut fs = fs_at(r.clone(), true);
        let _ = collect(&mut fs, "C:\\*.*", 0);
        fs.flush_attr();
    }
    assert!(r.join("fs_attr.toml").exists(), "sidecar должен быть на диске");

    let mut fs = fs_at(r.clone(), true);
    let names = collect(&mut fs, "C:\\*.*", 0);
    assert_eq!(names.len(), 3, "служебный файл попал в листинг: {names:?}");
    assert!(!names.iter().any(|n| n.starts_with("FS_ATT")));
    assert!(collect(&mut fs, "C:\\FS_ATTR.TOML", 0).is_empty());

    let _ = std::fs::remove_dir_all(&r);
}

#[test]
fn sidecar_is_inaccessible_to_guest() {
    let r = root("guarded");
    {
        let mut fs = fs_at(r.clone(), true);
        let _ = collect(&mut fs, "C:\\*.*", 0);
        fs.flush_attr();
    }
    let path = r.join("fs_attr.toml");
    let before = std::fs::read(&path).unwrap();

    let mut fs = fs_at(r.clone(), true);
    assert!(fs.open_file("C:\\FS_ATTR.TOML", 0).is_err(), "open должен быть запрещён");
    assert!(fs.open_file("C:\\FS_ATTR.TOML", 2).is_err(), "read-write тоже");
    assert!(fs.create_file("C:\\FS_ATTR.TOML", 0).is_err(), "create обнулил бы sidecar");
    assert!(fs.delete_file("C:\\FS_ATTR.TOML").is_err(), "delete запрещён");
    assert!(fs.open_file("C:\\FS_ATT~1.TOM", 0).is_err(), "по алиасу тоже нельзя");

    assert_eq!(std::fs::read(&path).unwrap(), before, "содержимое не изменилось");
    let _ = std::fs::remove_dir_all(&r);
}
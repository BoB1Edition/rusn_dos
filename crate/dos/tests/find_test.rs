// Ver: 3 File: crate/dos/tests/find_test.rs

use dos::{DiskDriver, FileSystem};
use std::path::PathBuf;

fn root(tag: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!("rusn_dos_find_{}_{}", tag, std::process::id()));
    let _ = std::fs::remove_dir_all(&p);
    std::fs::create_dir_all(p.join("DIR1")).unwrap();
    std::fs::write(p.join("A.TXT"), b"a").unwrap();
    std::fs::write(p.join("TEST.ASM"), b"t").unwrap();
    std::fs::write(p.join("README"), b"r").unwrap();
    std::fs::write(p.join("DIR1").join("IN.TXT"), b"i").unwrap();
    p
}

fn fs_at(root: PathBuf) -> FileSystem {
    let mut fs = FileSystem::new();
    fs.add_driver(DiskDriver { letter: 'C', root_path: root, read_only: false }).unwrap();
    fs
}

/// Порядок выдачи зависит от readdir хоста — сравниваем МНОЖЕСТВА.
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

fn set(v: &[&str]) -> Vec<String> {
    let mut s: Vec<String> = v.iter().map(|x| x.to_string()).collect();
    s.sort();
    s
}

#[test]
fn masks_match_dosbox_oracle() {
    let r = root("masks");
    let mut fs = fs_at(r.clone());
    assert_eq!(collect(&mut fs, "C:\\*.*", 0), set(&["A.TXT", "README", "TEST.ASM"]));
    assert_eq!(collect(&mut fs, "C:\\*", 0), set(&["README"]));
    assert_eq!(collect(&mut fs, "C:\\*.", 0), set(&["README"]));
    assert_eq!(collect(&mut fs, "C:\\???.*", 0), set(&["A.TXT"]));
    assert_eq!(collect(&mut fs, "C:\\READ*", 0), set(&["README"]));
    assert_eq!(collect(&mut fs, "C:\\*.TXT", 0), set(&["A.TXT"]));
    let _ = std::fs::remove_dir_all(&r);
}

#[test]
fn directory_attribute_is_inclusive() {
    let r = root("attr");
    let mut fs = fs_at(r.clone());
    assert_eq!(
        collect(&mut fs, "C:\\*.*", 0x10),
        set(&["A.TXT", "DIR1", "README", "TEST.ASM"])
    );
    let _ = std::fs::remove_dir_all(&r);
}

#[test]
fn subdirectory_has_dot_entries_and_zero_size() {
    let r = root("dots");
    let mut fs = fs_at(r.clone());
    let dta = 0x2000;
    let (_id, f) = fs.find_first("C:\\DIR1\\*.*", 0x10, dta).unwrap().unwrap();
    assert_eq!(f.name_83, ".");
    assert_eq!(f.attr, 0x10);
    assert_eq!(f.size, 0, "Q125=A: размер каталога = 0");
    let _ = std::fs::remove_dir_all(&r);
}

#[test]
fn device_findfirst_returns_attr_40() {
    let r = root("dev");
    let mut fs = fs_at(r.clone());
    let (_id, f) = fs.find_first("CON", 0, 0x3000).unwrap().unwrap();
    assert_eq!(f.name_83, "CON");
    assert_eq!(f.attr, 0x40);
    assert_eq!(f.size, 0);
    assert!(fs.find_next(0x3000).unwrap().is_none());
    let _ = std::fs::remove_dir_all(&r);
}

#[test]
fn trailing_separator_yields_no_more_files() {
    let r = root("trail");
    let mut fs = fs_at(r.clone());
    assert!(fs.find_first("C:\\DIR1\\", 0x10, 0x4000).unwrap().is_none());
    assert!(fs.find_first("C:\\", 0x10, 0x4000).unwrap().is_none());
    assert_eq!(
        collect(&mut fs, "C:\\DIR1\\*.*", 0x10),
        set(&[".", "..", "IN.TXT"])
    );
    let _ = std::fs::remove_dir_all(&r);
}
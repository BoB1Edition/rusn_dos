// Ver: 2 File: crate/dos/tests/open_search_test.rs
use dos::filesystem::OpenSearch;
use dos::{DiskDriver, FileSystem};
use std::path::PathBuf;

fn root(tag: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!("rusn_dos_search_{}_{}", tag, std::process::id()));
    let _ = std::fs::remove_dir_all(&p);
    std::fs::create_dir_all(p.join("WORK")).unwrap();
    std::fs::create_dir_all(p.join("TOOLS")).unwrap();
    std::fs::write(p.join("WORK").join("LOCAL.TXT"), b"W").unwrap();
    std::fs::write(p.join("TOOLS").join("DATA.ASM"), b"T").unwrap();
    p
}

fn fs_at(r: PathBuf) -> FileSystem {
    let mut fs = FileSystem::new();
    fs.set_attr_store_enabled(false);
    fs.add_driver(DiskDriver { letter: 'C', root_path: r, read_only: false }).unwrap();
    fs.set_current_directory('C', "WORK").unwrap();
    fs.set_search_path_from_env("C:\\TOOLS");
    fs
}

fn collect(fs: &mut FileSystem, path: &str) -> Vec<String> {
    let dta = 0x1000;
    let mut out = Vec::new();
    if let Ok(Some((id, f))) = fs.find_first(path, 0, dta) {
        out.push(f.name_83);
        while let Ok(Some(f)) = fs.find_next(id) {
            out.push(f.name_83);
        }
    }
    out.sort();
    out
}

/// Б150: по умолчанию ядро не ищет по PATH; open и resolve_path согласованы.
#[test]
fn kernel_does_not_search_path_by_default() {
    let r = root("none");
    let mut fs = fs_at(r.clone());
    assert_eq!(fs.open_search(), OpenSearch::None);
    assert!(fs.resolve_path("DATA.ASM").is_err());
    assert!(fs.open_file("DATA.ASM", 0).is_err());
    assert!(fs.open_file("LOCAL.TXT", 0).is_ok(), "cwd по-прежнему работает");
    let _ = std::fs::remove_dir_all(&r);
}

/// Q76: режим APPEND возвращает цепочку cwd → program_dir → PATH.
#[test]
fn append_mode_finds_file_in_path() {
    let r = root("append");
    let mut fs = fs_at(r.clone());
    fs.set_open_search(OpenSearch::Append);
    let h = fs.open_file("DATA.ASM", 0).expect("append must find it");
    let mut buf = [0u8; 4];
    let n = fs.read_file(h, &mut buf).unwrap();
    assert_eq!(&buf[..n as usize], b"T");
    fs.close_file(h).unwrap();
    let _ = std::fs::remove_dir_all(&r);
}

#[test]
fn append_mode_uses_program_dir() {
    let r = root("progdir");
    let mut fs = fs_at(r.clone());
    fs.set_search_path_from_env("");
    fs.set_program_location('C', "TOOLS");
    fs.set_open_search(OpenSearch::Append);
    assert!(fs.open_file("DATA.ASM", 0).is_ok());
    let _ = std::fs::remove_dir_all(&r);
}

/// Б151: `.\x` — явно относительный путь, в поиск не уходит.
#[test]
fn explicit_relative_is_not_bare() {
    let r = root("relative");
    let mut fs = fs_at(r.clone());
    fs.set_open_search(OpenSearch::Append);
    assert!(fs.open_file(".\\DATA.ASM", 0).is_err(), "в WORK его нет");
    assert!(fs.open_file("..\\TOOLS\\DATA.ASM", 0).is_ok(), "обычный относительный путь работает");
    let _ = std::fs::remove_dir_all(&r);
}

/// Б152: режим доступа не влияет на поиск; несуществующий файл не создаётся.
#[test]
fn access_mode_does_not_change_search() {
    let r = root("mode");
    let mut fs = fs_at(r.clone());
    fs.set_open_search(OpenSearch::Append);
    for mode in [0u8, 1, 2] {
        let h = fs.open_file("DATA.ASM", mode).expect("mode must not affect search");
        fs.close_file(h).unwrap();
    }
    assert!(fs.open_file("MISSING.TXT", 2).is_err());
    assert!(!r.join("WORK").join("MISSING.TXT").exists());
    assert!(!r.join("TOOLS").join("MISSING.TXT").exists());
    let _ = std::fs::remove_dir_all(&r);
}

/// Создание (AH=3Ch) всегда в указанном каталоге, даже в режиме APPEND.
#[test]
fn create_always_in_current_dir() {
    let r = root("create");
    let mut fs = fs_at(r.clone());
    fs.set_open_search(OpenSearch::Append);
    let h = fs.create_file("NEW.TXT", 0).unwrap();
    fs.close_file(h).unwrap();
    assert!(r.join("WORK").join("NEW.TXT").exists());
    assert!(!r.join("TOOLS").join("NEW.TXT").exists());
    let _ = std::fs::remove_dir_all(&r);
}

/// Б150 для FindFirst: та же политика, что и у open.
#[test]
fn findfirst_respects_policy() {
    let r = root("find");
    let mut fs = fs_at(r.clone());
    assert!(collect(&mut fs, "DATA.*").is_empty(), "None: PATH не обыскивается");
    assert_eq!(collect(&mut fs, "*.TXT"), vec!["LOCAL.TXT".to_string()]);
    fs.set_open_search(OpenSearch::Append);
    assert_eq!(collect(&mut fs, "DATA.*"), vec!["DATA.ASM".to_string()]);
    let _ = std::fs::remove_dir_all(&r);
}

/// APPEND имеет приоритет над PATH.
#[test]
fn append_path_overrides_path() {
    let r = root("override");
    let mut fs = fs_at(r.clone());
    fs.set_open_search(OpenSearch::Append);
    fs.set_append_path_from_env("C:\\NOWHERE");
    assert!(fs.open_file("DATA.ASM", 0).is_err(), "PATH больше не используется");
    fs.set_append_path_from_env("C:\\TOOLS");
    assert!(fs.open_file("DATA.ASM", 0).is_ok());
    let _ = std::fs::remove_dir_all(&r);
}

#[test]
fn config_dictionary_matches_open_search_parser() {
    use emu_config::FilesystemConfig;
    for s in FilesystemConfig::OPEN_SEARCH {
        assert!(OpenSearch::parse(s).is_some(), "конфиг знает '{s}', DOS — нет");
    }
    for v in [OpenSearch::None, OpenSearch::Append] {
        assert!(
            FilesystemConfig::OPEN_SEARCH
                .iter()
                .any(|s| OpenSearch::parse(s) == Some(v)),
            "DOS знает {v:?}, конфиг — нет"
        );
    }
}
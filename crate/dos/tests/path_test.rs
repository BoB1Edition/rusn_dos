// Ver: 2 File: crate/dos/tests/path_test.rs
use dos::filesystem::path::{split, walk, LastComponent};
use dos::{DiskDriver, FileSystem};
use std::path::PathBuf;

fn root(tag: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!("rusn_dos_path_{}_{}", tag, std::process::id()));
    let _ = std::fs::remove_dir_all(&p);
    std::fs::create_dir_all(p.join("TASM").join("BIN")).unwrap();
    p
}

fn fs_at(root: PathBuf) -> FileSystem {
    let mut fs = FileSystem::new();
    fs.add_driver(DiskDriver { letter: 'C', root_path: root, read_only: false }).unwrap();
    fs
}

/// Б143: многоуровневый current_dir не должен склеиваться в один компонент.
#[test]
fn relative_path_with_multilevel_cwd() {
    let r = root("cwd");
    std::fs::write(r.join("TASM/BIN/TEST.ASM"), b"x").unwrap();
    let mut fs = fs_at(r.clone());
    fs.set_current_directory('C', "TASM\\BIN").unwrap();
    assert_eq!(fs.resolve_path("TEST.ASM").unwrap(), r.join("TASM").join("BIN").join("TEST.ASM"));
    let _ = std::fs::remove_dir_all(&r);
}

/// Б144: компоненты ищутся без учёта регистра.
/// Корень без предсозданных каталогов — нужен, чтобы реальный регистр
/// имён задавал только сам тест.
fn bare_root(tag: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!("rusn_dos_path_{}_{}", tag, std::process::id()));
    let _ = std::fs::remove_dir_all(&p);
    std::fs::create_dir_all(&p).unwrap();
    p
}

/// Case-insensitive FS (macOS/Windows) не позволяет проверить регистр
/// строкой:.exists() истинен для любого варианта написания.
fn host_is_case_sensitive(dir: &std::path::Path) -> bool {
    let a = dir.join("CaseProbe.tmp");
    std::fs::write(&a, b"x").unwrap();
    let insensitive = dir.join("caseprobe.tmp").exists();
    let _ = std::fs::remove_file(&a);
    !insensitive
}

/// Б144: файл находится независимо от регистра запроса.
/// Проверяем ФУНКЦИОНАЛЬНЫЙ результат, а не написание host-пути.
#[test]
fn case_insensitive_components() {
    let r = bare_root("ci");
    std::fs::create_dir_all(r.join("tasm/bin")).unwrap();
    std::fs::write(r.join("tasm/bin/tasm.exe"), b"REAL-TASM").unwrap();
    let fs = fs_at(r.clone());

    let p = fs.resolve_path("C:\\TASM\\BIN\\TASM.EXE").expect("must resolve");
    assert!(p.exists(), "разрешённый путь должен существовать");
    assert_eq!(
        std::fs::read(&p).unwrap(),
        b"REAL-TASM",
        "должен указывать на тот же файл, независимо от регистра"
    );

    let _ = std::fs::remove_dir_all(&r);
}

/// Точная проверка CI-поиска: имеет смысл только на case-sensitive FS.
/// На macOS/Windows пропускается с явным сообщением (не «зелёный обман»).
#[test]
fn ci_lookup_returns_real_name_on_case_sensitive_fs() {
    let r = bare_root("ci_real");
    std::fs::create_dir_all(r.join("tasm/bin")).unwrap();
    std::fs::write(r.join("tasm/bin/tasm.exe"), b"X").unwrap();

    if !host_is_case_sensitive(&r) {
        eprintln!("skip: хостовая FS нечувствительна к регистру");
        let _ = std::fs::remove_dir_all(&r);
        return;
    }

    let fs = fs_at(r.clone());
    let p = fs.resolve_path("C:\\TASM\\BIN\\TASM.EXE").unwrap();
    assert_eq!(p, r.join("tasm/bin/tasm.exe"));

    let _ = std::fs::remove_dir_all(&r);
}

/// Б145: `..` выше корня клампится, а не даёт ошибку.
#[test]
fn dotdot_clamped_at_root() {
    let r = root("dd");
    let fs = fs_at(r.clone());
    assert_eq!(fs.resolve_path("C:\\..\\..\\TASM").unwrap(), r.join("TASM"));
    let _ = std::fs::remove_dir_all(&r);
}

/// Создание: последний компонент может отсутствовать, промежуточные — нет.
#[test]
fn create_allows_missing_last_only() {
    let r = root("new");
    let fs = fs_at(r.clone());
    let p = fs.resolve_path_for_create("C:\\TASM\\NEW.TXT").unwrap();
    assert_eq!(p, r.join("TASM").join("NEW.TXT"));
    assert!(!p.exists());
    assert!(fs.resolve_path_for_create("C:\\NOPE\\NEW.TXT").is_err());
    let _ = std::fs::remove_dir_all(&r);
}

#[test]
fn missing_intermediate_fails() {
    let r = root("miss");
    let fs = fs_at(r.clone());
    assert!(fs.resolve_path("C:\\NOPE\\X.TXT").is_err());
    let _ = std::fs::remove_dir_all(&r);
}

#[test]
fn separators_are_equivalent() {
    let r = root("sep");
    let fs = fs_at(r.clone());
    assert_eq!(
        fs.resolve_path("C:/TASM/BIN").unwrap(),
        fs.resolve_path("C:\\TASM\\BIN").unwrap()
    );
    let p = split("C:\\TASM/BIN");
    assert_eq!(p.drive, Some('C'));
    assert_eq!(p.comps, vec!["TASM", "BIN"]);
    assert!(p.absolute);
    let _ = walk(&r, &[], &["TASM"], LastComponent::MustExist).unwrap();
    let _ = std::fs::remove_dir_all(&r);
}
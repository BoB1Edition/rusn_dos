// Ver: 8 File: crate/dos/src/filesystem/path.rs
use std::ffi::OsString;
use std::path::{Path, PathBuf};

use super::types::DeviceKind;
use super::FileSystem;

/// Политика для последнего компонента пути.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LastComponent {
    /// Все компоненты обязаны существовать (open existing, chdir, find, delete).
    MustExist,
    /// Последний может отсутствовать (create/new file).
    MayBeMissing,
}

/// Разобранный DOS-путь. Разделители `\` и `/` равноправны.
pub struct DosPath<'a> {
    pub drive: Option<char>, // None => текущий диск
    pub comps: Vec<&'a str>, // без пустых и "."
    pub absolute: bool,      // разделитель сразу после диска / в начале
}

pub fn split(dos_path: &str) -> DosPath<'_> {
    let s = dos_path.trim();
    let b = s.as_bytes();
    // b[1] == b':' гарантирует границу символа на индексе 2
    let (drive, rest) = if b.len() >= 2 && b[1] == b':' && b[0].is_ascii_alphabetic() {
        (Some((b[0] as char).to_ascii_uppercase()), &s[2..])
    } else {
        (None, s)
    };
    let absolute = rest.starts_with('\\') || rest.starts_with('/');
    let comps = rest
        .split(['\\', '/'])
        .filter(|c| !c.is_empty() && *c != ".")
        .collect();
    DosPath { drive, comps, absolute }
}

fn lookup_ci<F>(dir: &Path, name: &str, alias: &mut F) -> Option<OsString>
where
    F: FnMut(&Path, &str) -> Option<OsString>,
{
    if dir.join(name).exists() {
        return Some(OsString::from(name));
    }
    if let Ok(rd) = std::fs::read_dir(dir) {
        for ent in rd.flatten() {
            if ent.file_name().to_string_lossy().eq_ignore_ascii_case(name) {
                return Some(ent.file_name());
            }
        }
    }
    alias(dir, name)
}

fn step<F>(cur: &mut PathBuf, depth: &mut usize, comp: &str, may_missing: bool, alias: &mut F) -> Result<(), String>
where
    F: FnMut(&Path, &str) -> Option<OsString>,
{
    match comp {
        "" | "." => Ok(()),
        ".." => {
            if *depth > 0 {
                cur.pop();
                *depth -= 1;
            }
            Ok(())
        }
        name => match lookup_ci(cur, name, alias) {
            Some(real) => { cur.push(real); *depth += 1; Ok(()) }
            None if may_missing => { cur.push(name); *depth += 1; Ok(()) }
            None => Err(format!("Path not found: {}", name)),
        },
    }
}

pub fn walk_alias<F>(root: &Path, base: &[&str], comps: &[&str], last: LastComponent, mut alias: F) -> Result<PathBuf, String>
where
    F: FnMut(&Path, &str) -> Option<OsString>,
{
    let mut cur = root.to_path_buf();
    let mut depth = 0usize;
    for c in base {
        step(&mut cur, &mut depth, c, false, &mut alias)?;
    }
    let n = comps.len();
    for (i, c) in comps.iter().enumerate() {
        let may_missing = last == LastComponent::MayBeMissing && i + 1 == n;
        step(&mut cur, &mut depth, c, may_missing, &mut alias)?;
    }
    Ok(cur)
}

pub fn walk(root: &Path, base: &[&str], comps: &[&str], last: LastComponent) -> Result<PathBuf, String> {
    walk_alias(root, base, comps, last, |_, _| None)
}

fn resolve(fs: &FileSystem, dos_path: &str, last: LastComponent) -> Result<PathBuf, String> {
    if dos_path.trim().is_empty() {
        return Err("Empty path".to_string());
    }
    let p = split(dos_path);
    if p.comps.last().is_some_and(|c| super::attr::is_internal(c)) {
        return Err(format!("File not found: {}", dos_path));
    }
    let drive = p.drive.unwrap_or(fs.current_drive);
    let driver = fs
        .drivers
        .get(&drive)
        .ok_or_else(|| format!("Drive {} not configured", drive))?;

    let cwd = fs.current_directories.get(&drive).map(|s| s.as_str()).unwrap_or("");
    let base: Vec<&str> = if p.absolute {
        Vec::new()
    } else {
        cwd.split(['\\', '/']).filter(|c| !c.is_empty() && *c != ".").collect()
    };

    walk_alias(&driver.root_path, &base, &p.comps, last, |dir, name| {
        fs.host_name_for_alias(drive, dir, name).map(OsString::from)
    })
}

pub(super) fn resolve_path(fs: &FileSystem, dos_path: &str) -> Result<PathBuf, String> {
    resolve(fs, dos_path, LastComponent::MustExist)
}

pub(super) fn resolve_path_for_create(fs: &FileSystem, dos_path: &str) -> Result<PathBuf, String> {
    resolve(fs, dos_path, LastComponent::MayBeMissing)
}

/// Разрешает имя DOS-устройства (CON, NUL, PRN, AUX, COMx, LPTx, CLOCK$, EMMXXXX0).
pub fn resolve_device(dos_path: &str) -> Option<DeviceKind> {
    let path = if dos_path.len() >= 2
        && dos_path.as_bytes()[1] == b':'
        && dos_path.as_bytes()[0].is_ascii_alphabetic()
    {
        &dos_path[2..]
    } else {
        dos_path
    };
    let name = path.rsplit(['\\', '/']).next().unwrap_or("");
    let raw = name.split('.').next().unwrap_or("");
    let base = raw.trim_end().to_ascii_uppercase();
    let base = base.trim_end_matches(':');
    match base {
        "CON" => Some(DeviceKind::Con),
        "NUL" => Some(DeviceKind::Nul),
        "CLOCK$" => Some(DeviceKind::Clock),
        "EMMXXXX0" => Some(DeviceKind::Ems),
        "PRN" => Some(DeviceKind::Lpt(1)),
        "AUX" => Some(DeviceKind::Com(1)),
        _ => {
            if let Some(n) = base.strip_prefix("LPT") {
                parse_port(n).map(DeviceKind::Lpt)
            } else if let Some(n) = base.strip_prefix("COM") {
                parse_port(n).map(DeviceKind::Com)
            } else {
                None
            }
        }
    }
}

fn parse_port(s: &str) -> Option<u8> {
    if s.is_empty() {
        return None;
    }
    let n: u8 = s.parse().ok()?;
    if (1..=4).contains(&n) { Some(n) } else { None }
}

pub fn normalize_dos(base: &[&str], comps: &[&str]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for c in base.iter().chain(comps.iter()) {
        match *c {
            "" | "." => {}
            ".." => {
                out.pop(); // pop на пустом = no-op → кламп к корню
            }
            name => out.push(name.to_string()),
        }
    }
    out
}

pub fn parse_search_path(value: &str) -> Vec<(char, String)> {
    value
        .split(';')
        .filter_map(|e| {
            let e = e.trim();
            let b = e.as_bytes();
            if b.len() >= 2 && b[1] == b':' && b[0].is_ascii_alphabetic() {
                Some((
                    (b[0] as char).to_ascii_uppercase(),
                    e[2..].trim_matches(['\\', '/']).to_string(),
                ))
            } else {
                None
            }
        })
        .collect()
}
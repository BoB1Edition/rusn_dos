// Ver: 2 File: crate/dos/src/filesystem/attr.rs
//! Sidecar DOS-атрибутов и персистентных 8.3-алиасов (T3.3.9).
//! Ключ записи — путь от корня монтирования, uppercase, разделитель '\'.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use serde::{Deserialize, Serialize};

const FILE_NAME: &str = "fs_attr.toml";

/// Символы, допустимые в имени 8.3 (кроме букв/цифр).
const EXTRA_OK: &[u8] = b"$%'-_@~`!#(){}^&";
const TMP_NAME: &str = "fs_attr.toml.tmp";
const PROBE_NAME: &str = ".rusn_write_probe";

/// Служебные файлы эмулятора: гость их не видит (Q83: sidecar лежит в томе).
/// Сравнение без учёта регистра — вызывающие передают уже uppercase-имена.
pub fn is_internal(name: &str) -> bool {
    name.eq_ignore_ascii_case(FILE_NAME)
        || name.eq_ignore_ascii_case(TMP_NAME)
        || name.eq_ignore_ascii_case(PROBE_NAME)
}

#[inline]
fn ok_char(c: u8) -> bool {
    c.is_ascii_uppercase() || c.is_ascii_digit() || EXTRA_OK.contains(&c)
}

/// Имя уже является корректным 8.3 (после to_ascii_uppercase).
pub fn is_valid_83(name: &str) -> bool {
    if name.is_empty() || name == "." || name == ".." {
        return false;
    }
    let b = name.as_bytes();
    if b.iter().any(|c| !c.is_ascii()) {
        return false;
    }
    let mut parts = name.split('.');
    let base = parts.next().unwrap_or("");
    let ext = parts.next().unwrap_or("");
    if parts.next().is_some() {
        return false; // более одной точки
    }
    if base.is_empty() || base.len() > 8 || ext.len() > 3 {
        return false;
    }
    base.bytes().all(ok_char) && ext.bytes().all(ok_char)
}

/// Очищенная база (без пробелов/точек/недопустимых) и расширение.
fn clean_parts(up: &str) -> (String, String) {
    let (b, e) = match up.rfind('.') {
        Some(i) => (&up[..i], &up[i + 1..]),
        None => (up, ""),
    };
    let cb: String = b.bytes().filter(|c| ok_char(*c)).map(|c| c as char).collect();
    let ce: String = e.bytes().filter(|c| ok_char(*c)).map(|c| c as char).collect();
    (cb, ce)
}

/// Префикс (≤6) и расширение (≤3) для алиаса.
pub fn alias_parts(up: &str) -> (String, String) {
    let (b, e) = clean_parts(up);
    let b = if b.is_empty() { "_".to_string() } else { b };
    (b.chars().take(6).collect(), e.chars().take(3).collect())
}

/// `PREFIX~N.EXT`, суммарно база ≤8.
pub fn make_alias(prefix: &str, ext: &str, n: u32) -> String {
    let ns = n.to_string();
    let keep = 8usize.saturating_sub(1 + ns.len());
    let p: String = prefix.chars().take(keep).collect();
    if ext.is_empty() {
        let r = format!("{p}~{ns}");
        r
    } else {
        let r = format!("{p}~{ns}.{ext}");
        r
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Entry {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub attr: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub short: Option<String>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct File {
    #[serde(default = "one")]
    version: u32,
    #[serde(default)]
    entries: BTreeMap<String, Entry>,
}

fn one() -> u32 {
    1
}

#[derive(Debug)]
pub struct AttrStore {
    path: PathBuf,
    entries: BTreeMap<String, Entry>,
    dirty: bool,
    enabled: bool,
    mtime: Option<SystemTime>,
}

impl AttrStore {
    /// Q83: `<mount>/fs_attr.toml`, при недоступном на запись хосте —
    /// `./state/<letter>/fs_attr.toml`.
    pub fn open(root: &Path, letter: char, enabled: bool) -> Self {
        let mut path = root.join(FILE_NAME);
        if enabled && !host_writable(root) {
            let alt = PathBuf::from("./state").join(letter.to_string());
            let _ = std::fs::create_dir_all(&alt);
            path = alt.join(FILE_NAME);
        }
        let mut st = Self {
            path,
            entries: BTreeMap::new(),
            dirty: false,
            enabled,
            mtime: None,
        };
        st.load();
        st
    }

    fn load(&mut self) {
        let Ok(text) = std::fs::read_to_string(&self.path) else {
            return;
        };
        match toml::from_str::<File>(&text) {
            Ok(f) => {
                self.entries = f.entries;
                self.mtime = std::fs::metadata(&self.path).and_then(|m| m.modified()).ok();
            }
            Err(e) => log::warn!("fs_attr.toml parse failed ({}): {}", self.path.display(), e),
        }
    }

    pub fn attr(&self, key: &str) -> Option<u8> {
        self.entries.get(key).and_then(|e| e.attr)
    }

    pub fn short(&self, key: &str) -> Option<&str> {
        self.entries.get(key).and_then(|e| e.short.as_deref())
    }

    pub fn set_attr(&mut self, key: &str, attr: u8) {
        self.entries.entry(key.to_string()).or_default().attr = Some(attr);
        self.dirty = true;
    }

    pub fn set_short(&mut self, key: &str, short: &str) {
        let e = self.entries.entry(key.to_string()).or_default();
        if e.short.as_deref() != Some(short) {
            e.short = Some(short.to_string());
            self.dirty = true;
        }
    }

    /// Атомарная запись (Q84=C: без локов). При внешнем изменении —
    /// перечитываем и мержим, свои значения сохраняем.
    pub fn flush(&mut self) {
        if !self.enabled || !self.dirty {
            return;
        }
        let now = std::fs::metadata(&self.path).and_then(|m| m.modified()).ok();
        if now.is_some() && now != self.mtime {
            log::warn!("fs_attr.toml изменён извне, мержим: {}", self.path.display());
            let mut ext = AttrStore::open(self.path.parent().unwrap_or(Path::new(".")), '?', false);
            ext.path = self.path.clone();
            ext.load();
            for (k, v) in ext.entries {
                self.entries.entry(k).or_insert(v);
            }
        }
        let f = File { version: 1, entries: self.entries.clone() };
        let Ok(text) = toml::to_string_pretty(&f) else { return };
        let tmp = self.path.with_file_name(TMP_NAME);
        if std::fs::write(&tmp, text).is_ok() && std::fs::rename(&tmp, &self.path).is_ok() {
            self.dirty = false;
            self.mtime = std::fs::metadata(&self.path).and_then(|m| m.modified()).ok();
        } else {
            log::debug!("fs_attr.toml save skipped: {}", self.path.display());
        }
    }
}

fn host_writable(root: &Path) -> bool {
    let probe = root.join(PROBE_NAME);
    let ok = std::fs::write(&probe, b"x").is_ok();
    if ok {
        let _ = std::fs::remove_file(&probe);
    }
    ok
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valid_83_detection() {
        assert!(is_valid_83("README"));
        assert!(is_valid_83("A.TXT"));
        assert!(is_valid_83("PROBE_DT.ASM"));
        assert!(is_valid_83("LONGFI~1.TXT"));
        assert!(!is_valid_83("LONGFILENAME.TXT"));
        assert!(!is_valid_83("A.TXTEXT"));
        assert!(!is_valid_83("A.B.C"));
        assert!(!is_valid_83("MY FILE.TXT"));
        assert!(!is_valid_83("."));
    }

    /// Значения прямо из PROBE2.OUT (DOSBox-X).
    #[test]
    fn alias_matches_oracle() {
        let (p, e) = alias_parts("LONGFILENAME.TXT");
        assert_eq!(make_alias(&p, &e, 1), "LONGFI~1.TXT");
        let (p, e) = alias_parts("ANOTHERLONGFILE.TXT");
        assert_eq!(make_alias(&p, &e, 1), "ANOTHE~1.TXT");
    }

    #[test]
    fn alias_strips_spaces_and_dots() {
        let (p, e) = alias_parts("MY FILE.NAME.TXT");
        assert_eq!(make_alias(&p, &e, 1), "MYFILE~1.TXT");
    }

    #[test]
    fn alias_base_never_exceeds_eight() {
        let (p, e) = alias_parts("ABCDEFGHJKLMN.TXT");
        for n in [1u32, 12, 123, 1234] {
            let a = make_alias(&p, &e, n);
            let base = a.split('.').next().unwrap();
            assert!(base.len() <= 8, "{a}");
        }
    }
}
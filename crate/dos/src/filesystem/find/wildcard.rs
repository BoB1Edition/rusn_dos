// Ver: 1 File: crate/dos/src/filesystem/find/wildcard.rs
//! Шаблоны имён DOS (маски * и ?), атрибуты и FCB-имя 8.3.

use std::fs;

pub(super) const ATTR_HIDDEN: u8 = 0x02;
pub(super) const ATTR_SYSTEM: u8 = 0x04;
pub(super) const ATTR_VOLUME: u8 = 0x08;
pub(super) const ATTR_DIR: u8 = 0x10;
pub(super) const ATTR_ARCHIVE: u8 = 0x20;
pub(super) const ATTR_DEVICE: u8 = 0x40;
const SPECIAL: u8 = ATTR_HIDDEN | ATTR_SYSTEM | ATTR_VOLUME | ATTR_DIR;

#[inline]
pub(super) fn drive_number(letter: char) -> u8 {
    (letter.to_ascii_uppercase() as u8).saturating_sub(b'A') + 1
}

/// Атрибут — ВКЛЮЧАЮЩАЯ маска, а не фильтр «равно».
/// RO и archive проходят всегда; hidden/system/dir/label — только если запрошены.
#[inline]
pub(super) fn attr_ok(entry: u8, want: u8) -> bool {
    if want & ATTR_VOLUME != 0 {
        return entry & ATTR_VOLUME != 0; // DOS 3+: только метка тома
    }
    (entry & SPECIAL & !want) == 0
}

/// Маппинг хост-атрибутов в DOS (Q79=A по умолчанию, sidecar — T3.3.9).
fn host_attr(name: &str, md: &fs::Metadata) -> u8 {
    let mut a = ATTR_ARCHIVE;
    if md.is_dir() {
        a |= ATTR_DIR;
    }
    if md.permissions().readonly() {
        a |= 0x01;
    }
    if name.starts_with('.') && name != "." && name != ".." {
        a |= ATTR_HIDDEN;
    }
    a
}

#[inline]
pub fn host_attr_pub(name: &str, md: &fs::Metadata) -> u8 {
    host_attr(name, md)
}

/// FCB-шаблон 8+3: паддинг пробелами, '*' раскрывается в '?' до конца поля.
pub(super) fn make_template(mask: &str) -> [u8; 11] {
    let up = mask.to_ascii_uppercase();
    let (base, ext) = match up.find('.') {
        Some(i) => (&up[..i], &up[i + 1..]),
        None => (up.as_str(), ""),
    };
    let mut t = [b' '; 11];
    fill_field(&mut t[0..8], base);
    fill_field(&mut t[8..11], ext);
    t
}

fn fill_field(dst: &mut [u8], src: &str) {
    let mut i = 0;
    for c in src.bytes() {
        if i >= dst.len() {
            break;
        }
        if c == b'*' {
            while i < dst.len() {
                dst[i] = b'?';
                i += 1;
            }
            return;
        }
        dst[i] = c;
        i += 1;
    }
}

fn copy_field(dst: &mut [u8], src: &str) {
    for (i, c) in src.bytes().take(dst.len()).enumerate() {
        dst[i] = c;
    }
}

pub(super) fn name_fcb(name: &str) -> [u8; 11] {
    let up = name.to_ascii_uppercase();
    let (base, ext) = match up.find('.') {
        Some(i) => (&up[..i], &up[i + 1..]),
        None => (up.as_str(), ""),
    };
    let mut n = [b' '; 11];
    copy_field(&mut n[0..8], base); // заимствование заканчивается здесь
    copy_field(&mut n[8..11], ext); // ...поэтому второе легально
    n
}

/// '?' матчит любой символ, включая пробел-паддинг — поэтому "???" ловит "A".
#[inline]
pub(super) fn fcb_match(name: &[u8; 11], tpl: &[u8; 11]) -> bool {
    (0..11).all(|i| tpl[i] == b'?' || tpl[i] == name[i])
}

pub(super) fn device_name(dos_path: &str) -> String {
    let p = if dos_path.len() >= 2 && dos_path.as_bytes()[1] == b':' {
        &dos_path[2..]
    } else {
        dos_path
    };
    let last = p.rsplit(['\\', '/']).next().unwrap_or(p);
    let base = last.split('.').next().unwrap_or(last);
    base.trim_end_matches(':').to_ascii_uppercase()
}

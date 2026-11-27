// Ver: 6 File: crate/dos/src/filesystem/find.rs

use std::fs;
use std::time::SystemTime;

use super::FileSystem;
use super::types::{FoundFile, SearchContext, SearchHeader};

const ATTR_HIDDEN: u8 = 0x02;
const ATTR_SYSTEM: u8 = 0x04;
const ATTR_VOLUME: u8 = 0x08;
const ATTR_DIR: u8 = 0x10;
const ATTR_ARCHIVE: u8 = 0x20;
const ATTR_DEVICE: u8 = 0x40;
const SPECIAL: u8 = ATTR_HIDDEN | ATTR_SYSTEM | ATTR_VOLUME | ATTR_DIR;
const MAX_SEARCH_CONTEXTS: usize = 16;

impl FileSystem {
    /// id никогда не равен 0: нулевой DTA означает «поиск не начинался».
    fn alloc_search_id(&mut self) -> u16 {
        self.next_search_id = self.next_search_id.wrapping_add(1).max(1);
        self.next_search_id
    }

    /// Один активный поиск на DTA: новый FindFirst снимает предыдущий.
    fn drop_searches_at(&mut self, dta_addr: u32) {
        self.search_contexts.retain(|_, c| c.dta_addr != dta_addr);
    }

    fn insert_search(&mut self, ctx: SearchContext) {
        self.drop_searches_at(ctx.dta_addr);
        self.search_contexts.insert(ctx.id, ctx);
        // Страховка от роста, если программа меняет адрес DTA каждый раз.
        if self.search_contexts.len() > MAX_SEARCH_CONTEXTS {
            if let Some(oldest) = self
                .search_contexts
                .iter()
                .min_by_key(|(_, c)| c.id)
                .map(|(k, _)| *k)
            {
                self.search_contexts.remove(&oldest);
            }
        }
    }

    /// INT 21h/AH=4Eh. `attr` — включающая маска из CX (Б156).
    pub fn find_first(
        &mut self,
        dos_path: &str,
        attr: u8,
        dta_addr: u32,
    ) -> Result<Option<(u16, FoundFile)>, String> {
        // DOS 3+: имя устройства без масок -> attr 40h, размер 0 (Б157).
        if !dos_path.contains('*') && !dos_path.contains('?') {
            if super::path::resolve_device(dos_path).is_some() {
                let name = device_name(dos_path);
                let found = FoundFile {
                    name_83: name.clone(),
                    attr: ATTR_DEVICE,
                    time: 0,
                    date: 0,
                    size: 0,
                };
                let id = self.alloc_search_id();
                self.insert_search(SearchContext {
                    id,
                    dta_addr,
                    drive: drive_number(self.current_drive),
                    template: name_fcb(&name),
                    attr,
                    entries: vec![found.clone()],
                    index: 0,
                });
                return Ok(Some((id, found)));
            }
        }

        let (drive_letter, path_part) = if dos_path.len() >= 2 && dos_path.as_bytes()[1] == b':' {
            (
                dos_path.as_bytes()[0].to_ascii_uppercase() as char,
                &dos_path[2..],
            )
        } else {
            (self.current_drive, dos_path)
        };
        let is_absolute = path_part.starts_with('\\') || path_part.starts_with('/');
        let normalized = path_part.replace('\\', "/");
        let trimmed = normalized.trim_start_matches('/');
        let mut parts: Vec<&str> = trimmed.split('/').collect();
        let raw_mask = parts.pop().unwrap_or("");
        if raw_mask.is_empty() {
            self.drop_searches_at(dta_addr);
            return Ok(None);
        }
        let mask = raw_mask;
        let dir_comps: Vec<String> = parts
            .iter()
            .filter(|s| !s.is_empty() && **s != ".")
            .map(|s| s.to_string())
            .collect();

        let bare = !(dos_path.contains('\\')
            || dos_path.contains('/')
            || (dos_path.len() >= 2 && dos_path.as_bytes()[1] == b':'));

        let candidates: Vec<(char, Vec<String>, bool)> = if bare {
            self.search_candidates()
                .into_iter()
                .map(|(d, dir)| {
                    let comps = dir
                        .split(['\\', '/'])
                        .filter(|s| !s.is_empty())
                        .map(|s| s.to_string())
                        .collect();
                    (d, comps, true)
                })
                .collect()
        } else {
            let r = vec![(drive_letter, dir_comps, false)];
            r
        };

        let template = make_template(mask);

        for (drv, comps, from_search) in candidates {
            let driver = match self.drivers.get(&drv) {
                Some(d) => d,
                None => continue,
            };
            let dir_path = {
                let cwd = if from_search || is_absolute {
                    ""
                } else {
                    self.current_directories
                        .get(&drv)
                        .map(|s| s.as_str())
                        .unwrap_or("")
                };
                let base: Vec<&str> = cwd
                    .split(['\\', '/'])
                    .filter(|c| !c.is_empty() && *c != ".")
                    .collect();
                let comp_refs: Vec<&str> = comps.iter().map(|s| s.as_str()).collect();
                match super::path::walk(
                    &driver.root_path,
                    &base,
                    &comp_refs,
                    super::path::LastComponent::MustExist,
                ) {
                    Ok(p) => p,
                    Err(_) => continue,
                }
            };
            if !dir_path.is_dir() {
                continue;
            }

            let mut entries: Vec<FoundFile> = Vec::new();

            // "." и ".." есть в любом каталоге, кроме корня тома.
            if attr & ATTR_DIR != 0 && dir_path != driver.root_path {
                let (date, time) = fs::metadata(&dir_path)
                    .ok()
                    .and_then(|m| m.modified().ok())
                    .map(|t| self.dos_datetime(t))
                    .unwrap_or((0, 0));
                for dot in [".", ".."] {
                    if fcb_match(&name_fcb(dot), &template) {
                        entries.push(FoundFile {
                            name_83: dot.to_string(),
                            attr: ATTR_DIR,
                            time,
                            date,
                            size: 0, // Q125=A: размер каталога = 0
                        });
                    }
                }
            }

            if let Ok(read_dir) = fs::read_dir(&dir_path) {
                for entry in read_dir.flatten() {
                    let raw = entry.file_name().to_string_lossy().to_uppercase();
                    if !fcb_match(&name_fcb(&raw), &template) {
                        continue;
                    }
                    let md = match entry.metadata() {
                        Ok(m) => m,
                        Err(_) => continue,
                    };
                    let a = host_attr(&raw, &md);
                    if !attr_ok(a, attr) {
                        continue;
                    }
                    let (date, time) = md
                        .modified()
                        .ok()
                        .map(|t| self.dos_datetime(t))
                        .unwrap_or((0, 0));
                    entries.push(FoundFile {
                        name_83: dta_name(&raw),
                        attr: a,
                        time,
                        date,
                        size: if md.is_dir() { 0 } else { md.len() as u32 },
                    });
                }
            }

            if entries.is_empty() {
                continue;
            }
            let first = entries[0].clone();
            let id = self.alloc_search_id();
            self.insert_search(SearchContext {
                id,
                dta_addr,
                drive: drive_number(drv),
                template,
                attr,
                entries,
                index: 0,
            });
            return Ok(Some((id, first)));
        }

        self.drop_searches_at(dta_addr);
        Ok(None)
    }

    /// FindNext по id из DTA+0D. Адрес DTA здесь не участвует (Б262).
    pub fn find_next(&mut self, search_id: u16) -> Result<Option<FoundFile>, String> {
        let (next, exhausted) = match self.search_contexts.get_mut(&search_id) {
            Some(ctx) => {
                ctx.index += 1;
                if ctx.index >= ctx.entries.len() {
                    (None, true)
                } else {
                    (Some(ctx.entries[ctx.index].clone()), false)
                }
            }
            None => return Ok(None),
        };
        if exhausted {
            self.search_contexts.remove(&search_id);
        }
        Ok(next)
    }

    /// Заголовок для DTA+00h..14h (Б182).
    pub fn search_header(&self, search_id: u16) -> Option<SearchHeader> {
        self.search_contexts.get(&search_id).map(|c| SearchHeader {
            drive: c.drive,
            template: c.template,
            attr: c.attr,
            search_id: c.id,
        })
    }

    /// Атрибуты DOS для пути (INT 21h/AH=4300h) — тот же маппинг, что в поиске.
    pub fn path_attributes(&self, dos_path: &str) -> Result<u8, String> {
        let p = self.resolve_path(dos_path)?;
        let md = fs::metadata(&p).map_err(|e| e.to_string())?;
        let name = p
            .file_name()
            .map(|n| n.to_string_lossy().to_uppercase())
            .unwrap_or_default();
        Ok(host_attr(&name, &md))
    }
}

#[inline]
fn drive_number(letter: char) -> u8 {
    (letter.to_ascii_uppercase() as u8).saturating_sub(b'A') + 1
}

/// Атрибут — ВКЛЮЧАЮЩАЯ маска, а не фильтр «равно».
/// RO и archive проходят всегда; hidden/system/dir/label — только если запрошены.
#[inline]
fn attr_ok(entry: u8, want: u8) -> bool {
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

/// FCB-шаблон 8+3: паддинг пробелами, '*' раскрывается в '?' до конца поля.
fn make_template(mask: &str) -> [u8; 11] {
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

fn name_fcb(name: &str) -> [u8; 11] {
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
fn fcb_match(name: &[u8; 11], tpl: &[u8; 11]) -> bool {
    (0..11).all(|i| tpl[i] == b'?' || tpl[i] == name[i])
}

/// Имя для DTA: ASCIZ "NAME.EXT", без паддинга (подтверждено оракулом).
/// Обрезка 8.3 без манглинга — манглинг будет в T3.3.9 (Б158).
fn dta_name(name: &str) -> String {
    let up = name.to_ascii_uppercase();
    let (b, e) = match up.find('.') {
        Some(i) => (&up[..i], &up[i + 1..]),
        None => (up.as_str(), ""),
    };
    let b: String = b.chars().take(8).collect();
    let e: String = e.chars().take(3).collect();
    if e.is_empty() {
        b
    } else {
        let r = format!("{b}.{e}");
        r
    }
}

fn device_name(dos_path: &str) -> String {
    let p = if dos_path.len() >= 2 && dos_path.as_bytes()[1] == b':' {
        &dos_path[2..]
    } else {
        dos_path
    };
    let last = p.rsplit(['\\', '/']).next().unwrap_or(p);
    let base = last.split('.').next().unwrap_or(last);
    base.trim_end_matches(':').to_ascii_uppercase()
}

/// Совместимость: UTC-вариант (используется там, где нет доступа к FileSystem).
pub fn system_time_to_dos_datetime(t: SystemTime) -> (u16, u16) {
    system_time_to_dos_datetime_tz(t, 0)
}

/// Q126=A: сдвиг часового пояса задаётся конфигом (пока полем FileSystem).
pub fn system_time_to_dos_datetime_tz(t: SystemTime, tz_offset_minutes: i32) -> (u16, u16) {
    let secs = match t.duration_since(std::time::UNIX_EPOCH) {
        Ok(d) => d.as_secs() as i64,
        Err(e) => -(e.duration().as_secs() as i64),
    } + (tz_offset_minutes as i64) * 60;

    // DOS хранит год как (год-1980) в 7 битах: диапазон 1980..=2107.
    const DOS_EPOCH_SECS: i64 = 315_532_800; // 1980-01-01T00:00:00Z
    if secs < DOS_EPOCH_SECS {
        return (dos_date(1980, 1, 1), dos_time(0, 0, 0));
    }

    let mut days = secs / 86_400;
    let sod = secs % 86_400;
    let mut year: u64 = 1970;
    loop {
        let diy = if is_leap(year) { 366 } else { 365 };
        if days < diy {
            break;
        }
        days -= diy;
        year += 1;
        if year > 2107 {
            return (dos_date(2107, 12, 31), dos_time(23, 59, 58));
        }
    }
    let dim: [i64; 12] = [
        31,
        if is_leap(year) { 29 } else { 28 },
        31,
        30,
        31,
        30,
        31,
        31,
        30,
        31,
        30,
        31,
    ];
    let mut month: u64 = 1;
    for &d in dim.iter() {
        if days < d {
            break;
        }
        days -= d;
        month += 1;
    }
    (
        dos_date(year, month, days + 1),
        dos_time(sod / 3600, (sod % 3600) / 60, sod % 60),
    )
}

#[inline]
fn dos_date(y: u64, m: u64, d: i64) -> u16 {
    (((y - 1980) as u16) << 9) | ((m as u16) << 5) | (d as u16)
}

#[inline]
fn dos_time(h: i64, mi: i64, s: i64) -> u16 {
    ((h as u16) << 11) | ((mi as u16) << 5) | ((s / 2) as u16)
}

fn is_leap(year: u64) -> bool {
    year.is_multiple_of(4) && !year.is_multiple_of(100) || year.is_multiple_of(400)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Таблица истинности прямо из PROBE.OUT (DOSBox-X).
    #[test]
    fn dos_mask_truth_table_from_oracle() {
        let cases = [
            ("*.*", "A.TXT", true),
            ("*.*", "README", true),
            ("*", "README", true),
            ("*", "A.TXT", false),
            ("*.", "README", true),
            ("*.", "A.TXT", false),
            ("???.*", "A.TXT", true),
            ("???.*", "TEST.ASM", false),
            ("???.*", "README", false),
            ("READ*", "README", true),
            ("*.TXT", "A.TXT", true),
            ("*.TXT", "README", false),
        ];
        for (mask, name, want) in cases {
            assert_eq!(
                fcb_match(&name_fcb(name), &make_template(mask)),
                want,
                "{mask} vs {name}"
            );
        }
    }

    #[test]
    fn dta_name_is_asciz_not_padded() {
        assert_eq!(dta_name("a.txt"), "A.TXT");
        assert_eq!(dta_name("readme"), "README");
        assert_eq!(dta_name("probe_dt.asm"), "PROBE_DT.ASM");
        assert_eq!(dta_name("longfilename.txt"), "LONGFILE.TXT"); // манглинг — T3.3.9
    }

    #[test]
    fn attribute_mask_is_inclusive() {
        assert!(attr_ok(0x20, 0x00)); // archive проходит всегда
        assert!(attr_ok(0x01, 0x00)); // read-only тоже
        assert!(!attr_ok(0x10, 0x00)); // каталог — нет
        assert!(attr_ok(0x10, 0x10)); // запрошен — да
        assert!(attr_ok(0x20, 0x10)); // и файлы остаются
        assert!(!attr_ok(0x02, 0x00)); // hidden — нет
        assert!(attr_ok(0x02, 0x02));
        assert!(!attr_ok(0x20, 0x08)); // поиск метки тома не возвращает файлы
    }
}

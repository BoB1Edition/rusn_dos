// Ver: 13 File: crate/dos/src/filesystem/find/mod.rs
//! Поиск файлов по шаблону DOS (INT 21h/AH=4Eh/4Fh), DTA-контексты.

use std::fs;

use super::path;
use super::types::{FoundFile, SearchContext, SearchHeader};
use super::FileSystem;
use wildcard::{attr_ok, device_name, drive_number, fcb_match, make_template, name_fcb, ATTR_DEVICE, ATTR_DIR};

mod time;
#[cfg(test)]
mod tests;
mod wildcard;

const MAX_SEARCH_CONTEXTS: usize = 16;

pub use time::{system_time_to_dos_datetime, system_time_to_dos_datetime_tz};

pub use wildcard::host_attr_pub;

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
        if self.search_contexts.len() > MAX_SEARCH_CONTEXTS
            && let Some(oldest) = self
                .search_contexts
                .iter()
                .min_by_key(|(_, c)| c.id)
                .map(|(k, _)| *k)
        {
            self.search_contexts.remove(&oldest);
        }
    }

    pub fn path_attributes(&self, dos_path: &str) -> Result<u8, String> {
        let p = self.resolve_path(dos_path)?;
        let md = fs::metadata(&p).map_err(|e| e.to_string())?;
        let name = p
            .file_name()
            .map(|n| n.to_string_lossy().to_uppercase())
            .unwrap_or_default();
        let drive = self
            .drivers
            .iter()
            .find(|(_, d)| p.starts_with(&d.root_path))
            .map(|(k, _)| *k)
            .unwrap_or(self.current_drive);
        Ok(self.entry_attr(drive, &p, &name, &md))
    }

    /// INT 21h/AH=4Eh. `attr` — включающая маска из CX (Б156).
    pub fn find_first(
        &mut self,
        dos_path: &str,
        attr: u8,
        dta_addr: u32,
    ) -> Result<Option<(u16, FoundFile)>, String> {
        // DOS 3+: имя устройства без масок -> attr 40h, размер 0 (Б157).
        if !dos_path.contains('*')
            && !dos_path.contains('?')
            && super::path::resolve_device(dos_path).is_some()
        {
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

        let bare = super::search::is_bare_name(dos_path);
        let use_search = bare && self.open_search() == super::search::OpenSearch::Append;
        let candidates: Vec<(char, Vec<String>, bool)> = if use_search {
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
            vec![(drive_letter, dir_comps, false)]
        };

        let template = make_template(mask);

        for (drv, comps, from_search) in candidates {
            let root = match self.drivers.get(&drv) {
                Some(d) => d.root_path.clone(),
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
                match path::walk(
                    &root,
                    &base,
                    &comp_refs,
                    path::LastComponent::MustExist,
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
            if attr & ATTR_DIR != 0 && dir_path != root {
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
                    // Б265: служебные файлы эмулятора гость не видит.
                    if super::attr::is_internal(&raw) {
                        continue;
                    }
                    let path = entry.path();

                    // Б158: матчим и выдаём КОРОТКОЕ 8.3-имя (алиас из sidecar
                    // или сгенерированный), а не сырое имя хоста (оракул: M=LONG* -> ERR).
                    let short = self.short_name(drv, &path, &raw);
                    if !fcb_match(&name_fcb(&short), &template) {
                        continue;
                    }
                    let md = match entry.metadata() {
                        Ok(m) => m,
                        Err(_) => continue,
                    };
                    // Атрибуты: явные из sidecar имеют приоритет (Б157/Б169).
                    let a = self.entry_attr(drv, &path, &raw, &md);
                    if !attr_ok(a, attr) {
                        continue;
                    }
                    let (date, time) = md
                        .modified()
                        .ok()
                        .map(|t| self.dos_datetime(t))
                        .unwrap_or((0, 0));
                    entries.push(FoundFile {
                        name_83: short,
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
}

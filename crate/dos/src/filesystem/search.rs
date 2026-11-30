// Ver: 2 File: crate/dos/src/filesystem/search.rs
//! Политика поиска файлов ядром DOS (INT 21h/AH=3Dh, 4Eh).
//!
//! Реальный DOS по PATH НЕ ищет: PATH — обязанность оболочки (COMMAND.COM),
//! а поиск данных выполняет TSR APPEND.EXE. Поэтому по умолчанию `None` (Q82).

use std::path::PathBuf;

use super::path::{parse_search_path, resolve_path};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum OpenSearch {
    /// Чистое ядро DOS: только указанный каталог.
    #[default]
    None,
    /// Как с загруженным APPEND.EXE: cwd → каталог программы → APPEND (или PATH).
    Append,
}

impl OpenSearch {
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "none" => Some(Self::None),
            "append" => Some(Self::Append),
            _ => None,
        }
    }
}

/// «Голое» имя: без диска и без разделителей.
/// Б151: `.\x` и `..\x` — явно относительный путь, а не голое имя.
pub(super) fn is_bare_name(p: &str) -> bool {
    let p = p.trim();
    if p.is_empty() || matches!(p, "." | "..") {
        return false;
    }
    let b = p.as_bytes();
    if b.len() >= 2 && b[1] == b':' {
        return false;
    }
    !(p.contains('\\') || p.contains('/'))
}

impl super::FileSystem {
    /// Каталог исполняемого файла — используется только в режиме APPEND.
    pub fn set_program_location(&mut self, drive: char, dir: &str) {
        self.program_drive = drive.to_ascii_uppercase();
        self.program_dir = dir.trim_matches(['\\', '/']).to_string();
    }

    pub fn set_search_path_from_env(&mut self, path_value: &str) {
        self.search_path = parse_search_path(path_value);
    }

    pub fn set_append_path_from_env(&mut self, value: &str) {
        self.append_path = parse_search_path(value);
    }

    pub fn set_open_search(&mut self, mode: OpenSearch) {
        self.open_search = mode;
    }

    pub fn open_search(&self) -> OpenSearch {
        self.open_search
    }

    /// Каталоги поиска режима APPEND. В режиме None не вызывается.
    pub(super) fn search_candidates(&self) -> Vec<(char, String)> {
        let mut v = vec![(
            self.current_drive,
            self.current_directories
                .get(&self.current_drive)
                .cloned()
                .unwrap_or_default(),
        )];
        if !self.program_dir.is_empty() {
            v.push((self.program_drive, self.program_dir.clone()));
        }
        // APPEND имеет приоритет; если он не задан — берём PATH (цепочка Q76).
        if self.append_path.is_empty() {
            v.extend(self.search_path.iter().cloned());
        } else {
            v.extend(self.append_path.iter().cloned());
        }
        v
    }

    /// Разрешение пути при открытии (INT 21h/AH=3Dh).
    /// Б152: режим доступа на поиск не влияет — создание только через AH=3Ch.
    pub fn resolve_for_open(&self, dos_path: &str) -> Result<PathBuf, String> {
        if self.open_search == OpenSearch::None || !is_bare_name(dos_path) {
            return resolve_path(self, dos_path);
        }
        for (drive, dir) in self.search_candidates() {
            let full = if dir.is_empty() {
                let r = format!("{}:\\{}", drive, dos_path);
                r
            } else {
                let r = format!("{}:\\{}\\{}", drive, dir, dos_path);
                r
            };
            if let Ok(p) = resolve_path(self, &full)
                && p.is_file()
            {
                return Ok(p);
            }
        }
        Err(format!("File not found: {}", dos_path))
    }
}
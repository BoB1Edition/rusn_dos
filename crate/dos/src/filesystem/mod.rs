// Ver: 9 File: crate/dos/src/filesystem/mod.rs
use bus::Machine;
use std::{collections::HashMap, fs, path::{Path, PathBuf}};

mod device;
mod find;
pub mod path;
mod search;
mod types;
pub mod attr;
pub use search::OpenSearch;

pub use find::{system_time_to_dos_datetime, system_time_to_dos_datetime_tz};
pub use path::resolve_device;
use types::SearchContext;
pub use types::{DeviceKind, DiskDriver, FileHandle, FoundFile, SearchHeader};

/// Многодисковая файловая система DOS поверх каталогов хоста.
///
/// Хранит состояние эмуляции: смонтированные диски (`drivers`), текущие
/// каталоги по каждому диску, стандартные устройства DOS (CON/NUL/PRN/AUX/
/// COMx/LPTx/CLOCK$/EMMXXXX0), открытые дескрипторы и контексты поиска DTA.
#[derive(Debug)]
pub struct FileSystem {
    drivers: HashMap<char, DiskDriver>,
    current_directories: HashMap<char, String>,
    current_drive: char,
    open_files: HashMap<u16, FileHandle>,
    next_handle: u16,
    search_contexts: HashMap<u16, SearchContext>,
    next_search_id: u16,
    handle_paths: HashMap<u16, PathBuf>,
    program_drive: char,
    program_dir: String,
    search_path: Vec<(char, String)>,
    tz_offset_minutes: i32,
    attr: HashMap<char, attr::AttrStore>,
    attr_enabled: bool,
    open_search: search::OpenSearch,
    append_path: Vec<(char, String)>,
}

impl FileSystem {
    pub fn new() -> Self {
        let mut fs = Self {
            drivers: HashMap::new(),
            open_files: HashMap::new(),
            next_handle: 5,
            current_directories: HashMap::new(),
            current_drive: 'C',
            search_contexts: HashMap::new(),
            next_search_id: 0,
            handle_paths: HashMap::new(),
            program_drive: 'C',
            program_dir: String::new(),
            search_path: Vec::new(),
            tz_offset_minutes: 0,
            attr: HashMap::new(),
            attr_enabled: true,
            open_search: search::OpenSearch::None,
            append_path: Vec::new(),
        };
        fs.open_files.insert(0, FileHandle::Device(DeviceKind::Con)); // stdin
        fs.open_files.insert(1, FileHandle::Device(DeviceKind::Con)); // stdout
        fs.open_files.insert(2, FileHandle::Device(DeviceKind::Con)); // stderr
        fs.open_files
            .insert(3, FileHandle::Device(DeviceKind::Com(1))); // aux
        fs.open_files
            .insert(4, FileHandle::Device(DeviceKind::Lpt(1))); // prn

        fs
    }

    pub fn tz_offset_minutes(&self) -> i32 {
        self.tz_offset_minutes
    }

    pub fn add_driver(&mut self, driver: DiskDriver) -> Result<(), String> {
        if !driver.letter.is_ascii_alphabetic() {
            return Err(format!("Invalid drive letter: {}", driver.letter));
        }
        let letter = driver.letter.to_ascii_uppercase();
        if !driver.root_path.exists() {
            fs::create_dir_all(&driver.root_path)
                .map_err(|e| format!("Failed to create driver path: {}", e))?;
        }
        let store = attr::AttrStore::open(&driver.root_path, letter, self.attr_enabled);
        self.attr.insert(letter, store);
        self.drivers.insert(letter, driver);
        self.current_directories.insert(letter, String::new());
        Ok(())
    }

    pub fn set_current_drive(&mut self, drive_letter: char) {
        self.current_drive = drive_letter.to_ascii_uppercase();
    }

    pub fn get_current_drive(&self) -> char {
        self.current_drive
    }

    pub fn set_current_directory(&mut self, drive_letter: char, path: &str) -> Result<(), String> {
        let letter = drive_letter.to_ascii_uppercase();
        if !self.drivers.contains_key(&letter) {
            return Err(format!("Drive {} not mounted", letter));
        }
        let normalized = path.trim_matches(['\\', '/']).replace('/', "\\");
        self.current_directories.insert(letter, normalized);
        Ok(())
    }

    pub fn get_current_directory(&self, drive_letter: char) -> Option<&str> {
        self.current_directories
            .get(&drive_letter.to_ascii_uppercase())
            .map(|s| s.as_str())
    }

    /// Читает ASCIZ-строку имени файла по адресу DS:DX из памяти машины.
    pub fn extract_filename(&self, ds: u16, dx: u16, machine: &dyn Machine) -> String {
        let mut bytes = Vec::new();
        let base = ((ds as u32) << 4).wrapping_add(dx as u32);
        for i in 0..255u32 {
            let byte = machine.read_mem_u8(base.wrapping_add(i));
            if byte == 0 {
                break;
            }
            bytes.push(byte);
        }
        String::from_utf8_lossy(&bytes).to_string()
    }

    pub fn resolve_path(&self, dos_path: &str) -> Result<PathBuf, String> {
        path::resolve_path(self, dos_path)
    }

    pub fn resolve_path_for_create(&self, dos_path: &str) -> Result<PathBuf, String> {
        path::resolve_path_for_create(self, dos_path)
    }

    pub fn is_read_only(&self, drive_letter: char) -> bool {
        self.drivers
            .get(&drive_letter.to_ascii_uppercase())
            .is_none_or(|d| d.read_only)
    }

    pub fn handle_path(&self, handle: u16) -> Option<&PathBuf> {
        self.handle_paths.get(&handle)
    }

    pub fn set_tz_offset_minutes(&mut self, minutes: i32) {
        self.tz_offset_minutes = minutes;
    }

    pub fn dos_datetime(&self, t: std::time::SystemTime) -> (u16, u16) {
        system_time_to_dos_datetime_tz(t, self.tz_offset_minutes)
    }

    pub fn apply_config(&mut self, cfg: &emu_config::FilesystemConfig) {
        self.set_attr_store_enabled(!cfg.attr_store.trim().eq_ignore_ascii_case("off"));
        self.set_tz_offset_minutes(cfg.tz_offset_minutes);
        match OpenSearch::parse(&cfg.open_search) {
            Some(mode) => self.set_open_search(mode),
            None => log::warn!(
                "open_search '{}' не распознан, остаётся {:?}",
                cfg.open_search,
                self.open_search
            ),
        }
        self.set_append_path_from_env(&cfg.append_path.join(";"));
    }

    pub fn set_attr_store_enabled(&mut self, on: bool) {
        self.attr_enabled = on;
    }

    pub fn flush_attr(&mut self) {
        for st in self.attr.values_mut() {
            st.flush();
        }
    }

    /// Ключ sidecar: путь от корня тома, uppercase, '\'.
    fn rel_key(&self, drive: char, host: &Path) -> Option<String> {
        let root = &self.drivers.get(&drive)?.root_path;
        let rel = host.strip_prefix(root).ok()?;
        let parts: Vec<String> = rel
            .components()
            .map(|c| c.as_os_str().to_string_lossy().to_uppercase())
            .collect();
        if parts.is_empty() {
            None
        } else {
            Some(parts.join("\\"))
        }
    }

    /// Короткие имена, уже занятые в каталоге (натуральные 8.3 + выданные алиасы).
    fn used_short_names(&self, drive: char, dir: &Path) -> std::collections::HashSet<String> {
        let mut used = std::collections::HashSet::new();
        let Ok(rd) = std::fs::read_dir(dir) else { return used };
        for e in rd.flatten() {
            let n = e.file_name().to_string_lossy().to_uppercase();
            if attr::is_internal(&n) {
                continue;
            }
            if attr::is_valid_83(&n) {
                used.insert(n);
            } else if let Some(k) = self.rel_key(drive, &e.path()) {
                if let Some(s) = self.attr.get(&drive).and_then(|st| st.short(&k)) {
                    used.insert(s.to_string());
                }
            }
        }
        used
    }

    /// Детерминированный алиас без записи (используется и при обратном поиске).
    fn alias_readonly(&self, drive: char, host: &Path, up: &str) -> String {
        if attr::is_valid_83(up) {
            return up.to_string();
        }
        if let Some(k) = self.rel_key(drive, host) {
            if let Some(s) = self.attr.get(&drive).and_then(|st| st.short(&k)) {
                return s.to_string();
            }
        }
        let dir = host.parent().unwrap_or(Path::new(""));
        let used = self.used_short_names(drive, dir);
        let (p, e) = attr::alias_parts(up);
        for n in 1..=9999u32 {
            let cand = attr::make_alias(&p, &e, n);
            if !used.contains(&cand) {
                return cand;
            }
        }
        attr::make_alias(&p, &e, 1)
    }

    /// Короткое 8.3-имя для FindFirst/DTA; при генерации — персистим (Q78=A).
    pub fn short_name(&mut self, drive: char, host: &Path, name: &str) -> String {
        let up = name.to_ascii_uppercase();
        let short = self.alias_readonly(drive, host, &up);
        if !attr::is_valid_83(&up) {
            if let Some(k) = self.rel_key(drive, host) {
                if let Some(st) = self.attr.get_mut(&drive) {
                    st.set_short(&k, &short);
                }
            }
        }
        short
    }

    /// Обратный поиск: алиас -> реальное имя хоста (для open/chdir).
    pub fn host_name_for_alias(&self, drive: char, dir: &Path, alias: &str) -> Option<String> {
        let want = alias.to_ascii_uppercase();
        for e in std::fs::read_dir(dir).ok()?.flatten() {
            let raw = e.file_name().to_string_lossy().into_owned();
            if attr::is_internal(&raw) {
                continue;
            }
            let up = raw.to_ascii_uppercase();
            let short = self.alias_readonly(drive, &e.path(), &up);
            if short == want {
                return Some(raw);
            }
        }
        None
    }

    /// Атрибут записи: явный из sidecar, иначе вывод из хоста (Q79).
    pub fn entry_attr(&self, drive: char, host: &Path, name: &str, md: &std::fs::Metadata) -> u8 {
        let mut a = find::host_attr_pub(name, md);
        if let Some(k) = self.rel_key(drive, host) {
            if let Some(explicit) = self.attr.get(&drive).and_then(|st| st.attr(&k)) {
                a = explicit;
            }
        }
        if md.is_dir() {
            a |= 0x10;
        }
        a
    }

    /// INT 21h/AH=4301h — запись атрибутов в sidecar (Б169).
    pub fn set_path_attributes(&mut self, dos_path: &str, attr_bits: u8) -> Result<(), String> {
        let p = self.resolve_path(dos_path)?;
        let drive = self
            .drivers
            .iter()
            .find(|(_, d)| p.starts_with(&d.root_path))
            .map(|(k, _)| *k)
            .unwrap_or(self.current_drive);
        let key = self.rel_key(drive, &p).ok_or("Path outside mount")?;
        if let Some(st) = self.attr.get_mut(&drive) {
            st.set_attr(&key, attr_bits);
            st.flush();
        }
        Ok(())
    }
}

impl Default for FileSystem {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for FileSystem {
    fn drop(&mut self) {
        self.flush_attr();
    }
}
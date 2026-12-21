// Ver: 3 File: crate/dos/src/filesystem/types.rs

use std::path::PathBuf;

/// Смонтированный диск хоста, представленный DOS-буквой.
#[derive(Debug, Clone)]
pub struct DiskDriver {
    pub letter: char,
    pub root_path: PathBuf,
    pub read_only: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeviceKind {
    Con,
    Nul,
    Com(u8),
    Lpt(u8),
    Clock,
    Ems,
}

#[derive(Debug)]
pub enum FileHandle {
    Disk(std::fs::File),
    Device(DeviceKind),
}

/// Найденный по шаблону DTA-файл (INT 21h/AH=4Eh,4Fh).
#[derive(Debug, Clone)]
pub struct FoundFile {
    pub name_83: String,
    pub attr: u8,
    pub time: u16,
    pub date: u16,
    pub size: u32,
}

/// Заголовок поиска, который DOS пишет в DTA+00h..14h (Б182).
#[derive(Debug, Clone, Copy)]
pub struct SearchHeader {
    pub drive: u8,          // 1-based: 1=A, 3=C
    pub template: [u8; 11], // FCB 8+3, space-padded, '*' -> '?' (Q124=B)
    pub attr: u8,           // атрибут поиска из CX
    /// DTA+0D: id поиска. Реальное железо хранит здесь номер записи
    /// и пересканирует каталог; мы храним id (как DOSBox), чтобы
    /// FindNext работал после переноса DTA в другой буфер (Б262).
    pub search_id: u16,
}

/// Контекст активного поиска. Ключуется по id, а не по адресу DTA.
#[derive(Debug)]
pub struct SearchContext {
    pub id: u16,
    /// Адрес DTA, породившего поиск. Нужен ТОЛЬКО для очистки
    /// предыдущего поиска при новом FindFirst по тому же DTA.
    pub dta_addr: u32,
    pub drive: u8,
    pub template: [u8; 11],
    pub attr: u8,
    pub entries: Vec<FoundFile>,
    pub index: usize,
}
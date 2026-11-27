// Ver: 2 File: crate/dos/src/filesystem/types.rs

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
    pub drive: u8,            // 1-based: 1=A, 3=C
    pub template: [u8; 11],   // FCB 8+3, space-padded, '*' -> '?'
    pub attr: u8,             // атрибут поиска из CX
    pub entry_index: u16,     // индекс найденной записи
}

/// Контекст активного поиска. Записи готовятся сразу — это упрощает
/// синтез "." / ".." и removes borrow-проблемы при выдаче.
#[derive(Debug)]
pub struct SearchContext {
    pub drive: u8,
    pub template: [u8; 11],
    pub attr: u8,
    pub entries: Vec<FoundFile>,
    pub index: usize,
}
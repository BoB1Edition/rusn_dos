// Ver: 3 File: crate/dos/src/filesystem/device.rs

use std::fs::{File as StdFile, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};

use super::path::resolve_device;
use super::types::{DeviceKind, FileHandle};

impl super::FileSystem {
    fn drive_of_host_path(&self, path: &std::path::Path) -> Option<char> {
        let canon = path.canonicalize().ok();
        let probe = canon.as_deref().unwrap_or(path);
        for (letter, d) in &self.drivers {
            let root = d
                .root_path
                .canonicalize()
                .unwrap_or_else(|_| d.root_path.clone());
            if probe.starts_with(&root) {
                return Some(*letter);
            }
        }
        None
    }

    #[inline]
    fn write_denied(&self, path: &std::path::Path, fallback: char) -> bool {
        let drive = self.drive_of_host_path(path).unwrap_or(fallback);
        self.is_read_only(drive)
    }

    pub fn device_of(&self, handle: u16) -> Option<DeviceKind> {
        match self.open_files.get(&handle) {
            Some(FileHandle::Device(kind)) => Some(*kind),
            _ => None,
        }
    }

    pub fn open_file(&mut self, dos_path: &str, access_mode: u8) -> Result<u16, String> {
        if let Some(device) = resolve_device(dos_path) {
            let handle = self.next_handle;
            self.next_handle = self.next_handle.wrapping_add(1);
            if self.next_handle < 5 {
                self.next_handle = 5;
            }
            self.open_files.insert(handle, FileHandle::Device(device));
            log::info!("Opened virtual device: {:?}", device);
            return Ok(handle);
        }
        let local_path = self.resolve_for_open(dos_path, access_mode)?;

        // INT 21h/AH=3Dh ОТКРЫВАЕТ существующий файл. Создание — только AH=3Ch.
        if !local_path.exists() {
            return Err(format!("File not found: {}", dos_path));
        }
        if local_path.is_dir() {
            return Err(format!("Path is a directory: {}", dos_path));
        }
        if access_mode > 2 {
            return Err(format!("Invalid access mode: {}", access_mode));
        }
        if access_mode != 0 && self.write_denied(&local_path, self.current_drive) {
            return Err(format!("Access denied (read-only): {}", dos_path));
        }

        let file = match access_mode {
            0 => StdFile::open(&local_path),
            // Б174: было .create(true).truncate(true) — OPEN уничтожал файл.
            1 => OpenOptions::new().write(true).open(&local_path),
            _ => OpenOptions::new().read(true).write(true).open(&local_path),
        }
        .map_err(|e| format!("Failed to open file '{}': {}", local_path.display(), e))?;

        let handle = self.next_handle;
        self.next_handle = self.next_handle.wrapping_add(1);
        if self.next_handle < 5 {
            self.next_handle = 5;
        }
        log::info!("Opened file: {:?}:{:?}", local_path, file);
        self.handle_paths.insert(handle, local_path);
        self.open_files.insert(handle, FileHandle::Disk(file));
        Ok(handle)
    }

    pub fn create_file(&mut self, dos_path: &str, _attributes: u16) -> Result<u16, String> {
        if let Some(device) = resolve_device(dos_path) {
            let handle = self.next_handle;
            self.next_handle = self.next_handle.wrapping_add(1);
            if self.next_handle < 5 {
                self.next_handle = 5;
            }
            self.open_files.insert(handle, FileHandle::Device(device));
            log::info!("Created virtual device: {:?}", device);
            return Ok(handle);
        }
        let local_path = self.resolve_path(dos_path)?;
        if self.write_denied(&local_path, self.current_drive) {
            return Err(format!("Access denied (read-only): {}", dos_path));
        }
        let file = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .open(&local_path)
            .map_err(|e| format!("Failed to create file '{}': {}", local_path.display(), e))?;

        let handle = self.next_handle;
        self.next_handle = self.next_handle.wrapping_add(1);
        if self.next_handle < 5 {
            self.next_handle = 5;
        }
        log::info!("Created file: {:?}:{:?}", local_path, file);
        self.open_files.insert(handle, FileHandle::Disk(file));
        self.handle_paths.insert(handle, local_path);
        Ok(handle)
    }

    pub fn delete_file(&mut self, dos_path: &str) -> Result<(), String> {
        if resolve_device(dos_path).is_some() {
            return Err("Access denied: Cannot delete a device".to_string());
        }

        let local_path = self.resolve_path(dos_path)?;
        if self.write_denied(&local_path, self.current_drive) {
            return Err(format!("Access denied (read-only): {}", dos_path));
        }
        if local_path.is_dir() {
            return Err("Cannot delete directory with delete_file".to_string());
        }
        std::fs::remove_file(&local_path)
            .map_err(|e| format!("Failed to delete '{}': {}", local_path.display(), e))
    }

    pub fn close_file(&mut self, handle: u16) -> Result<(), String> {
        self.handle_paths.remove(&handle);
        if self.open_files.remove(&handle).is_none() {
            Err(format!("Invalid file handle {}", handle))
        } else {
            Ok(())
        }
    }

    pub fn read_file(&mut self, handle: u16, buffer: &mut [u8]) -> Result<u16, String> {
        let file = self
            .open_files
            .get_mut(&handle)
            .ok_or_else(|| format!("Invalid file handle {}", handle))?;

        match file {
            FileHandle::Disk(f) => {
                let bytes_read = f.read(buffer).map_err(|e| format!("Read error: {}", e))?;
                Ok(bytes_read as u16)
            }
            FileHandle::Device(DeviceKind::Con) => Ok(0),
            FileHandle::Device(_) => {
                // NUL, PRN, COM, CLOCK, EMS при чтении всегда возвращают EOF (0 байт)
                Ok(0)
            }
        }
    }

    pub fn write_file(&mut self, handle: u16, buffer: &[u8]) -> Result<u16, String> {
        let file = self
            .open_files
            .get_mut(&handle)
            .ok_or_else(|| format!("Invalid file handle {}", handle))?;

        match file {
            FileHandle::Disk(f) => {
                let bytes_written = f.write(buffer).map_err(|e| format!("Write error: {}", e))?;
                Ok(bytes_written as u16)
            }
            FileHandle::Device(DeviceKind::Con) => {
                let bytes_written = std::io::stdout()
                    .write(buffer)
                    .map_err(|e| format!("CON write error: {}", e))?;
                std::io::stdout().flush().ok();
                Ok(bytes_written as u16)
            }
            FileHandle::Device(DeviceKind::Nul) => {
                Ok(buffer.len() as u16) // NUL просто "съедает" данные
            }
            FileHandle::Device(DeviceKind::Lpt(_)) => {
                log::info!("[PRN/LPT OUTPUT] {}", String::from_utf8_lossy(buffer));
                Ok(buffer.len() as u16)
            }
            FileHandle::Device(DeviceKind::Com(_)) => {
                log::info!("[AUX/COM OUTPUT] {}", String::from_utf8_lossy(buffer));
                Ok(buffer.len() as u16)
            }
            FileHandle::Device(DeviceKind::Clock) | FileHandle::Device(DeviceKind::Ems) => {
                log::debug!("Write to CLOCK$/EMMXXXX0 ignored");
                Ok(buffer.len() as u16)
            }
        }
    }

    pub fn seek_file(&mut self, handle: u16, offset: i32, origin: u8) -> Result<u32, String> {
        let file = self
            .open_files
            .get_mut(&handle)
            .ok_or_else(|| format!("Invalid file handle {}", handle))?;

        match file {
            FileHandle::Disk(f) => {
                let whence = match origin {
                    0 => SeekFrom::Start(offset as u64),
                    1 => SeekFrom::Current(offset as i64),
                    2 => SeekFrom::End(offset as i64),
                    _ => return Err(format!("Invalid seek origin {}", origin)),
                };
                let new_pos = f.seek(whence).map_err(|e| format!("Seek error: {}", e))?;
                Ok(new_pos as u32)
            }
            FileHandle::Device(_) => {
                Ok(0) // Устройства не поддерживают позиционирование
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{DiskDriver, FileSystem};
    use std::path::PathBuf;

    fn tmp_tree(tag: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("rusn_dos_{}_{}", tag, std::process::id()));
        std::fs::create_dir_all(&p).unwrap();
        p
    }

    fn fs_with(root: PathBuf, ro: bool) -> FileSystem {
        let mut fs = FileSystem::new();
        fs.add_driver(DiskDriver { letter: 'C', root_path: root, read_only: ro }).unwrap();
        fs
    }

    /// Б174: OPEN в режиме write-only НЕ должен обнулять файл.
    #[test]
    fn open_write_only_does_not_truncate() {
        let root = tmp_tree("open1");
        std::fs::write(root.join("A.TXT"), b"KEEPME").unwrap();
        let mut fs = fs_with(root.clone(), false);
        let h = fs.open_file("C:\\A.TXT", 1).expect("open write-only");
        fs.close_file(h).unwrap();
        assert_eq!(std::fs::read(root.join("A.TXT")).unwrap(), b"KEEPME");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// Б174: OPEN несуществующего файла — ошибка, а не создание.
    #[test]
    fn open_missing_file_fails_and_does_not_create() {
        let root = tmp_tree("open2");
        let mut fs = fs_with(root.clone(), false);
        assert!(fs.open_file("C:\\NOPE.TXT", 2).is_err());
        assert!(!root.join("NOPE.TXT").exists());
        let _ = std::fs::remove_dir_all(&root);
    }

    /// Б175: create/delete на read-only томе запрещены.
    #[test]
    fn read_only_blocks_create_and_delete() {
        let root = tmp_tree("ro");
        std::fs::write(root.join("A.TXT"), b"x").unwrap();
        let mut fs = fs_with(root.clone(), true);
        assert!(fs.create_file("C:\\NEW.TXT", 0).is_err());
        assert!(fs.delete_file("C:\\A.TXT").is_err());
        assert!(root.join("A.TXT").exists());
        let _ = std::fs::remove_dir_all(&root);
    }
}
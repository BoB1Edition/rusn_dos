// Ver: 12 File: crate/emu_config/src/config/io.rs

use serde::{Deserialize, Serialize};

use crate::ConfigError;

use super::{in_range, one_of};

// ============================================================
// Диски: letter и path ОБЯЗАТЕЛЬНЫ (Q151)
// ============================================================
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct DriverConfig {
    pub letter: String,
    pub path: String,
    #[serde(default = "default_true")]
    pub read_only: bool,
    /// Разрешает зарезервированную букву R: как системный диск (Q153=A).
    #[serde(default)]
    pub mount_system: bool,
}

fn default_true() -> bool {
    true
}

impl Default for DriverConfig {
    fn default() -> Self {
        Self {
            letter: "Z".to_string(),
            path: "./".to_string(),
            read_only: true,
            mount_system: false,
        }
    }
}

// ============================================================
// Файловая система (проводка — T0.7.8)
// ============================================================
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct FilesystemConfig {
    pub open_search: String,
    pub append_path: Vec<String>,
    pub time_source: String,
    pub tz_offset_minutes: i32,
    pub attr_store: String,
}

impl Default for FilesystemConfig {
    fn default() -> Self {
        Self {
            open_search: "none".to_string(),
            append_path: vec![],
            time_source: "host".to_string(),
            tz_offset_minutes: 0,
            attr_store: "auto".to_string(),
        }
    }
}

impl FilesystemConfig {
    pub const OPEN_SEARCH: [&'static str; 2] = ["none", "append"];
    pub const ATTR_STORE: [&'static str; 2] = ["auto", "off"];
    pub const TIME_SOURCE: [&'static str; 2] = ["host", "fixed"];

    pub fn validate(&self) -> Result<(), ConfigError> {
        one_of(
            "filesystem",
            "open_search",
            &self.open_search,
            &Self::OPEN_SEARCH,
        )?;
        one_of(
            "filesystem",
            "attr_store",
            &self.attr_store,
            &Self::ATTR_STORE,
        )?;
        one_of(
            "filesystem",
            "time_source",
            &self.time_source,
            &Self::TIME_SOURCE,
        )?;
        in_range(
            "filesystem",
            "tz_offset_minutes",
            self.tz_offset_minutes,
            -1440,
            1440,
        )?;
        Ok(())
    }
}

// ============================================================
// Оболочка: cwd -> PATH, без program_dir (Q138=A)
// ============================================================
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct ShellConfig {
    pub exe_search: Vec<String>,
}

impl Default for ShellConfig {
    fn default() -> Self {
        Self {
            exe_search: vec!["cwd".to_string(), "path".to_string()],
        }
    }
}

impl ShellConfig {
    /// Q138=A: program_dir участвует только в APPEND, не в поиске команд.
    pub const EXE_SEARCH: [&'static str; 2] = ["cwd", "path"];

    pub fn validate(&self) -> Result<(), ConfigError> {
        for v in &self.exe_search {
            one_of("shell", "exe_search", v, &Self::EXE_SEARCH)?;
        }
        Ok(())
    }
}

// Ver: 12 File: crate/emu_config/src/config/run.rs

use serde::{Deserialize, Serialize};

use crate::ConfigError;

use super::{at_least, at_most, one_of};

// ============================================================
// Запуск
// ============================================================
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct RunConfig {
    pub program: String,
    pub startdir: String,
    pub workdir: String,
    pub args: Vec<String>,
    pub max_call_depth: u16,
}

impl Default for RunConfig {
    fn default() -> Self {
        Self {
            program: String::new(),
            startdir: "./".to_string(),
            workdir: String::new(),
            args: vec![],
            max_call_depth: 20,
        }
    }
}

impl RunConfig {
    pub fn validate(&self) -> Result<(), ConfigError> {
        at_least("run", "max_call_depth", self.max_call_depth as u32, 1)?;
        at_most("run", "max_call_depth", self.max_call_depth as u32, 255)?;
        Ok(())
    }
}

// ============================================================
// Инструменты (probe-харнесс, T0.5.9)
// ============================================================
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct ToolchainConfig {
    pub tasm_dir: String,
    pub dosbox_x: String,
}

impl Default for ToolchainConfig {
    fn default() -> Self {
        Self {
            tasm_dir: "./app/TASM/BIN".to_string(),
            dosbox_x: String::new(),
        }
    }
}

// ============================================================
// Лог
// ============================================================
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct LogConfig {
    pub level: String,
    pub trace_opcodes: bool,
    pub trace_dir: String,
    pub log_format: String,
    pub stop_report: String,
}

impl Default for LogConfig {
    fn default() -> Self {
        Self {
            level: "info".to_string(),
            trace_opcodes: true,
            trace_dir: "./logs".to_string(),
            log_format: "default".to_string(),
            stop_report: "json".to_string(),
        }
    }
}

impl LogConfig {
    pub const LEVEL: [&'static str; 6] = ["off", "error", "warn", "info", "debug", "trace"];
    pub fn validate(&self) -> Result<(), ConfigError> {
        one_of("log", "level", &self.level, &Self::LEVEL)?;
        Ok(())
    }
}

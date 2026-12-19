// Ver: 12 File: crate/emu_config/src/config/time.rs

use serde::{Deserialize, Serialize};

use crate::ConfigError;

use super::at_least;

// ============================================================
// Время
// ============================================================
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct TimeConfig {
    pub deterministic: bool,
    pub fps: u16,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub base_date: Option<String>,
}

impl Default for TimeConfig {
    fn default() -> Self {
        Self {
            deterministic: true,
            fps: 60,
            base_date: None,
        }
    }
}

impl TimeConfig {
    pub fn validate(&self) -> Result<(), ConfigError> {
        at_least("time", "fps", self.fps as u32, 1)?;
        Ok(())
    }
}

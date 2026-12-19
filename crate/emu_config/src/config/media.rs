// Ver: 12 File: crate/emu_config/src/config/media.rs

use serde::{Deserialize, Serialize};

use crate::ConfigError;

use super::at_least;

// ============================================================
// Видео: владелец размера ИГРОВОГО окна (Q162=A)
// ============================================================
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct VideoConfig {
    pub r#type: String,
    pub available_types: Vec<String>,
    pub width: u16,
    pub height: u16,
    pub vbe: bool,
    pub scale: u8,
    pub fullscreen: bool,
    pub keep_aspect: bool,
}

fn default_width() -> u16 {
    320
}
fn default_height() -> u16 {
    240
}

impl Default for VideoConfig {
    fn default() -> Self {
        Self {
            r#type: "vga".to_string(),
            available_types: vec!["vga".to_string(), "svga".to_string()],
            width: default_width(),
            height: default_height(),
            vbe: true,
            scale: 3,
            fullscreen: false,
            keep_aspect: true,
        }
    }
}

impl VideoConfig {
    pub fn validate(&self) -> Result<(), ConfigError> {
        at_least("video", "width", self.width as u32, 1)?;
        at_least("video", "height", self.height as u32, 1)?;
        at_least("video", "scale", self.scale as u32, 1)?;
        Ok(())
    }
}

// ============================================================
// Звук
// ============================================================
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct SoundConfig {
    pub r#type: String,
    pub available_types: Vec<String>,
}

impl Default for SoundConfig {
    fn default() -> Self {
        Self {
            r#type: "pc_speaker".to_string(),
            available_types: vec!["pc_speaker".to_string(), "sb16".to_string()],
        }
    }
}

// ============================================================
// GUI — оболочка лаунчера, БЕЗ размера окна (Q162=A)
// ============================================================
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct GuiConfig {
    pub show_stop_panel: bool,
}

impl Default for GuiConfig {
    fn default() -> Self {
        Self {
            show_stop_panel: true,
        }
    }
}

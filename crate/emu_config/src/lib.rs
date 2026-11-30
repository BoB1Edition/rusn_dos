// Ver: 3 File: ./crate/emu_config/src/lib.rs

use std::collections::HashMap;
use serde::{Deserialize, Serialize};
pub mod load;
pub use load::{ConfigError, Format};

// ============================================================
// Разрешение окна хоста
// ============================================================
#[derive(Debug, Clone, Copy, Deserialize, Serialize)]
pub struct Resolution {
    #[serde(default = "default_width")]
    pub width: u16,
    #[serde(default = "default_height")]
    pub height: u16,
}

fn default_width() -> u16 {
    320
}
fn default_height() -> u16 {
    240
}

impl Default for Resolution {
    fn default() -> Self {
        Self {
            width: default_width(),
            height: default_height(),
        }
    }
}

// ============================================================
// Драйверы (диски)
// ============================================================
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct DriverConfig {
    pub letter: String,
    pub path: String,
    #[serde(default = "default_true")]
    pub read_only: bool,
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
        }
    }
}

// ============================================================
// Машина: A20, EMS, DPMI, блокировки
// ============================================================
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct MachineConfig {
    #[serde(default)]
    pub a20_enable: bool,
    #[serde(default)]
    pub ems: bool,
    #[serde(default)]
    pub dpmi: bool,
    #[serde(default)]
    pub disable_change_flags: Vec<String>,
}

impl Default for MachineConfig {
    fn default() -> Self {
        Self {
            a20_enable: false,
            ems: false,
            dpmi: false,
            disable_change_flags: vec![],
        }
    }
}

impl MachineConfig {
    #[inline]
    pub fn is_feature_locked(&self, feature_name: &str) -> bool {
        self.disable_change_flags.iter().any(|f| f == feature_name)
    }
}

// ============================================================
// Видео
// ============================================================
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct VideoConfig {
    #[serde(default = "default_video_type")]
    pub r#type: String,
    #[serde(default = "default_available_video_types")]
    pub available_types: Vec<String>,
}

fn default_video_type() -> String {
    "vga".to_string()
}
fn default_available_video_types() -> Vec<String> {
    let ret = vec!["vga".to_string(), "svga".to_string()];
    ret
}

impl Default for VideoConfig {
    fn default() -> Self {
        Self {
            r#type: default_video_type(),
            available_types: default_available_video_types(),
        }
    }
}

// ============================================================
// Звук
// ============================================================
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct SoundConfig {
    #[serde(default = "default_sound_type")]
    pub r#type: String,
    #[serde(default = "default_available_sound_types")]
    pub available_types: Vec<String>,
}

fn default_sound_type() -> String {
    "pc_speaker".to_string()
}
fn default_available_sound_types() -> Vec<String> {
    let ret = vec!["pc_speaker".to_string(), "sb16".to_string()];
    ret
}

impl Default for SoundConfig {
    fn default() -> Self {
        Self {
            r#type: default_sound_type(),
            available_types: default_available_sound_types(),
        }
    }
}

// ============================================================
// CPU (задел на будущее)
// ============================================================
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct CpuConfig {
    #[serde(default = "default_cpu_name")]
    pub name: String,
    #[serde(default = "default_cpu_type")]
    pub r#type: String,
    #[serde(default = "default_cpu_features")]
    pub features: Vec<String>,
}

fn default_cpu_name() -> String {
    "x86".to_string()
}
fn default_cpu_type() -> String {
    "x86".to_string()
}
fn default_cpu_features() -> Vec<String> {
    let ret = vec!["default".to_string()];
    ret
}

impl Default for CpuConfig {
    fn default() -> Self {
        Self {
            name: default_cpu_name(),
            r#type: default_cpu_type(),
            features: default_cpu_features(),
        }
    }
}


#[derive(Debug, Clone, Serialize)]
#[serde(transparent)]
pub struct EnvironmentConfig {
    pub variables: HashMap<String, String>,
}

fn default_environment() -> EnvironmentConfig {
    let mut variables = HashMap::new();
    variables.insert("PATH".into(), "C:\\".into());
    variables.insert("COMSPEC".into(), "C:\\COMMAND.COM".into());
    variables.insert("PROMPT".into(), "$P$G".into());
    EnvironmentConfig { variables }
}

impl Default for EnvironmentConfig {
    fn default() -> Self {
        default_environment()
    }
}

impl EnvironmentConfig {
    pub fn get(&self, key: &str) -> Option<&str> {
        self.variables.get(&key.to_ascii_uppercase()).map(|s| s.as_str())
    }
}

impl<'de> Deserialize<'de> for EnvironmentConfig {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let mut raw: Vec<(String, String)> = HashMap::<String, String>::deserialize(deserializer)?
            .into_iter()
            .collect();
        // Q144=A: детерминированный порядок обхода. Побеждает лексикографически
        // больший ИСХОДНЫЙ ключ (побайтовое сравнение: 'p' > 'P').
        raw.sort_by(|a, b| a.0.cmp(&b.0));

        let mut variables: HashMap<String, String> = HashMap::new();
        let mut origin: HashMap<String, String> = HashMap::new();
        for (k, v) in raw {
            let key = k.to_ascii_uppercase();
            if let Some(prev_key) = origin.insert(key.clone(), k.clone()) {
                let prev_val = variables.get(&key).cloned().unwrap_or_default();
                log::warn!(
                    "[environment] два ключа '{}' и '{}' нормализуются в '{}'; \
                     используется '{}' = '{}', отброшено '{}' = '{}'",
                    prev_key, k, key, k, v, prev_key, prev_val
                );
            }
            variables.insert(key, v);
        }
        Ok(Self { variables })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Б269: ключи из конфига нормализуются, как и ключ запроса.
    #[test]
    fn environment_keys_are_case_insensitive() {
        let cfg: EnvironmentConfig = toml::from_str(r#"path = "C:\\TOOLS""#).unwrap();
        assert_eq!(cfg.get("PATH"), Some("C:\\TOOLS"));
        assert_eq!(cfg.get("path"), Some("C:\\TOOLS"));
        assert_eq!(cfg.get("PaTh"), Some("C:\\TOOLS"));
    }

    /// Формат файла не изменился: плоская карта, ключи как есть.
    #[test]
    fn environment_serializes_flat() {
        let mut variables = HashMap::new();
        variables.insert("PATH".to_string(), "C:\\".to_string());
        let text = toml::to_string(&EnvironmentConfig { variables }).unwrap();
        assert!(text.contains("PATH = "), "{text}");
        assert!(!text.contains("[variables]"), "{text}");
    }

    /// Б271 + Q144=A: коллизия разрешается детерминированно.
    /// 'p' (0x70) > 'P' (0x50) → побеждает строчный ключ.
    #[test]
    fn environment_duplicate_keys_are_deterministic() {
        let cfg: EnvironmentConfig = toml::from_str("path = \"A\"\nPATH = \"B\"\n").unwrap();
        assert_eq!(cfg.get("PATH"), Some("A"));
    }
}
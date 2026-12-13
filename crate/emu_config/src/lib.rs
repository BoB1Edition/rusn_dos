// Ver: 12 File: crate/emu_config/src/lib.rs
//! Схема конфига. Дефолты живут ТОЛЬКО в `impl Default` (T0.7.7).
//! Формат целевой (config_version = 2), обратная совместимость снята (Q163).

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

pub mod load;
pub use load::{ConfigError, Format};

pub const CONFIG_VERSION: u32 = 2;

fn one_of(section: &str, field: &str, value: &str, allowed: &[&str]) -> Result<(), ConfigError> {
    let v = value.trim();
    if allowed.iter().any(|a| v.eq_ignore_ascii_case(a)) {
        return Ok(());
    }
    Err(ConfigError::Validation(format!(
        "[{section}] {field} = \"{value}\" недопустимо; ожидается одно из: {}",
        allowed.join(", ")
    )))
}

fn at_least(section: &str, field: &str, value: u32, min: u32) -> Result<(), ConfigError> {
    if value >= min {
        return Ok(());
    }
    Err(ConfigError::Validation(format!(
        "[{section}] {field} = {value} недопустимо; минимум {min}"
    )))
}

fn at_most(section: &str, field: &str, value: u32, max: u32) -> Result<(), ConfigError> {
    if value <= max {
        return Ok(());
    }
    Err(ConfigError::Validation(format!(
        "[{section}] {field} = {value} недопустимо; максимум {max}"
    )))
}

fn in_range(section: &str, field: &str, value: i32, min: i32, max: i32) -> Result<(), ConfigError> {
    if (min..=max).contains(&value) {
        return Ok(());
    }
    Err(ConfigError::Validation(format!(
        "[{section}] {field} = {value} недопустимо; ожидается {min}..={max}"
    )))
}

// ============================================================
// CPU
// ============================================================
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct CpuConfig {
    pub model: String,
    pub fpu: bool,
}

impl Default for CpuConfig {
    fn default() -> Self {
        Self {
            model: "i486dx2".to_string(),
            fpu: true,
        }
    }
}

// ============================================================
// Машина
// ============================================================
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct MachineConfig {
    pub memory_kb: u32,
    pub a20_enable: bool,
    pub ems: bool,
    pub xms: bool,
    pub umb: bool,
    pub dpmi: bool,
    pub disable_change_flags: Vec<String>,
}

impl Default for MachineConfig {
    fn default() -> Self {
        Self {
            memory_kb: 15360,
            a20_enable: false,
            ems: false,
            xms: false,
            umb: false,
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

// ============================================================
// Провайдеры
// ============================================================
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct ProvidersConfig {
    pub shell: String,
    pub xms: String,
    pub ems: String,
    pub dpmi: String,
    pub mouse: String,
}

impl Default for ProvidersConfig {
    fn default() -> Self {
        Self {
            shell: "auto".to_string(),
            xms: "auto".to_string(),
            ems: "auto".to_string(),
            dpmi: "auto".to_string(),
            mouse: "auto".to_string(),
        }
    }
}

// ============================================================
// Прерывания
// ============================================================
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct InterruptsConfig {
    pub locked_vectors: Vec<u8>,
    pub pic_master_base: u8,
    pub pic_slave_base: u8,
}

impl Default for InterruptsConfig {
    fn default() -> Self {
        Self {
            locked_vectors: vec![],
            pic_master_base: 0x08,
            pic_slave_base: 0x70,
        }
    }
}

impl InterruptsConfig {
    /// Q210=A: на PC/AT базы всегда 08h/70h — от них зависит раскладка IVT.
    /// Свободная настройка сломала бы DOS-совместимость, поэтому поле не
    /// «настраивается», а ПРОВЕРЯЕТСЯ: иначе оно было бы мёртвым.
    pub const MASTER_BASE: u8 = 0x08;
    pub const SLAVE_BASE: u8 = 0x70;

    pub fn validate(&self) -> Result<(), ConfigError> {
        if self.pic_master_base != Self::MASTER_BASE {
            return Err(ConfigError::Validation(format!(
                "[interrupts] pic_master_base = {} не поддерживается; ожидается {}",
                self.pic_master_base,
                Self::MASTER_BASE
            )));
        }
        if self.pic_slave_base != Self::SLAVE_BASE {
            return Err(ConfigError::Validation(format!(
                "[interrupts] pic_slave_base = {} не поддерживается; ожидается {}",
                self.pic_slave_base,
                Self::SLAVE_BASE
            )));
        }
        Ok(())
    }
}

// ============================================================
// Порты
// ============================================================
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct PortsConfig {
    pub absent: Vec<u16>,
    pub planned: Vec<u16>,
}

impl Default for PortsConfig {
    fn default() -> Self {
        Self {
            absent: vec![0x201, 0x3F8, 0x2F8, 0x3E8, 0x2E8, 0x378, 0x278],
            planned: vec![0x00, 0x81, 0x70, 0x220],
        }
    }
}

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

// ============================================================
// Окружение: плоская карта, ключи регистронезависимы
// ============================================================
#[derive(Debug, Clone, Serialize)]
#[serde(transparent)]
pub struct EnvironmentConfig {
    pub variables: HashMap<String, String>,
}

impl Default for EnvironmentConfig {
    fn default() -> Self {
        let mut variables = HashMap::new();
        variables.insert("PATH".into(), "C:\\".into());
        variables.insert("COMSPEC".into(), "C:\\COMMAND.COM".into());
        variables.insert("PROMPT".into(), "$P$G".into());
        Self { variables }
    }
}

impl EnvironmentConfig {
    pub fn get(&self, key: &str) -> Option<&str> {
        self.variables
            .get(&key.to_ascii_uppercase())
            .map(|s| s.as_str())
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
        // Q144=A: детерминированный порядок. Побеждает лексикографически
        // больший ИСХОДНЫЙ ключ (побайтово: 'p' > 'P').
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
                    prev_key,
                    k,
                    key,
                    k,
                    v,
                    prev_key,
                    prev_val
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

    #[test]
    fn environment_keys_are_case_insensitive() {
        let cfg: EnvironmentConfig = toml::from_str(r#"path = "C:\\TOOLS""#).unwrap();
        assert_eq!(cfg.get("PATH"), Some("C:\\TOOLS"));
        assert_eq!(cfg.get("path"), Some("C:\\TOOLS"));
        assert_eq!(cfg.get("PaTh"), Some("C:\\TOOLS"));
    }

    #[test]
    fn environment_serializes_flat() {
        let mut variables = HashMap::new();
        variables.insert("PATH".to_string(), "C:\\".to_string());
        let text = toml::to_string(&EnvironmentConfig { variables }).unwrap();
        assert!(text.contains("PATH = "), "{text}");
        assert!(!text.contains("[variables]"), "{text}");
    }

    /// Б271 + Q144=A: 'p' (0x70) > 'P' (0x50) → побеждает строчный ключ.
    #[test]
    fn environment_duplicate_keys_are_deterministic() {
        let cfg: EnvironmentConfig = toml::from_str("path = \"A\"\nPATH = \"B\"\n").unwrap();
        assert_eq!(cfg.get("PATH"), Some("A"));
    }

    /// T0.7.7: пустая секция обязана совпадать с impl Default.
    #[test]
    fn empty_section_equals_default() {
        assert_eq!(
            toml::from_str::<CpuConfig>("").unwrap(),
            CpuConfig::default()
        );
        assert_eq!(
            toml::from_str::<MachineConfig>("").unwrap(),
            MachineConfig::default()
        );
        assert_eq!(
            toml::from_str::<VideoConfig>("").unwrap(),
            VideoConfig::default()
        );
        assert_eq!(
            toml::from_str::<SoundConfig>("").unwrap(),
            SoundConfig::default()
        );
        assert_eq!(
            toml::from_str::<FilesystemConfig>("").unwrap(),
            FilesystemConfig::default()
        );
        assert_eq!(
            toml::from_str::<ShellConfig>("").unwrap(),
            ShellConfig::default()
        );
        assert_eq!(
            toml::from_str::<TimeConfig>("").unwrap(),
            TimeConfig::default()
        );
        assert_eq!(
            toml::from_str::<ProvidersConfig>("").unwrap(),
            ProvidersConfig::default()
        );
        assert_eq!(
            toml::from_str::<InterruptsConfig>("").unwrap(),
            InterruptsConfig::default()
        );
        assert_eq!(
            toml::from_str::<PortsConfig>("").unwrap(),
            PortsConfig::default()
        );
        assert_eq!(
            toml::from_str::<RunConfig>("").unwrap(),
            RunConfig::default()
        );
        assert_eq!(
            toml::from_str::<ToolchainConfig>("").unwrap(),
            ToolchainConfig::default()
        );
        assert_eq!(
            toml::from_str::<LogConfig>("").unwrap(),
            LogConfig::default()
        );
        assert_eq!(
            toml::from_str::<GuiConfig>("").unwrap(),
            GuiConfig::default()
        );
    }

    #[test]
    fn partial_override_keeps_other_defaults() {
        let v: VideoConfig = toml::from_str(r#"type = "svga""#).unwrap();
        assert_eq!(v.r#type, "svga");
        assert_eq!(v.available_types, VideoConfig::default().available_types);

        let m: MachineConfig = toml::from_str("ems = true").unwrap();
        assert!(m.ems);
        assert_eq!(m.a20_enable, MachineConfig::default().a20_enable);
    }

    #[test]
    fn driver_requires_letter_and_path() {
        assert!(toml::from_str::<DriverConfig>("letter = \"C\"").is_err());
        assert!(toml::from_str::<DriverConfig>("path = \"./x\"").is_err());
        let d: DriverConfig = toml::from_str("letter = \"C\"\npath = \"./x\"").unwrap();
        assert_eq!(d.read_only, DriverConfig::default().read_only);
    }

    #[test]
    fn driver_mount_system_defaults_false() {
        let d: DriverConfig = toml::from_str("letter = \"R\"\npath = \"./test\"").unwrap();
        assert!(!d.mount_system);
        let d: DriverConfig =
            toml::from_str("letter = \"R\"\npath = \"./test\"\nmount_system = true").unwrap();
        assert!(d.mount_system);
    }

    #[test]
    fn cpu_empty_section_equals_default() {
        assert_eq!(
            toml::from_str::<CpuConfig>("").unwrap(),
            CpuConfig::default()
        );
    }

    #[test]
    fn cpu_partial_override_keeps_other_defaults() {
        let c: CpuConfig = toml::from_str("fpu = false").unwrap();
        assert!(!c.fpu);
        assert_eq!(c.model, CpuConfig::default().model);
    }

    /// Q164: опечатка в ключе — фатальная ошибка, а не молчаливое игнорирование.
    #[test]
    fn unknown_field_is_rejected() {
        assert!(toml::from_str::<VideoConfig>("widht = 1024").is_err());
        assert!(toml::from_str::<MachineConfig>("memorykb = 1024").is_err());
        assert!(
            toml::from_str::<DriverConfig>("letter=\"C\"\npath=\"./\"\nreadonly=false").is_err()
        );
    }

    /// Q162=A: размер игрового окна принадлежит [video].
    #[test]
    fn video_owns_window_size() {
        let v: VideoConfig = toml::from_str("width = 1024\nheight = 768").unwrap();
        assert_eq!((v.width, v.height), (1024, 768));
        assert_eq!(v.r#type, VideoConfig::default().r#type);
        assert!(toml::from_str::<GuiConfig>("width = 1024").is_err());
    }

    /// Q166: опечатка в словаре — ошибка, а не молчаливое поведение по умолчанию.
    #[test]
    fn filesystem_dictionary_is_enforced() {
        let ok: FilesystemConfig = toml::from_str(
            "open_search = \"append\"\nattr_store = \"off\"\ntime_source = \"fixed\"",
        )
        .unwrap();
        assert!(ok.validate().is_ok());

        let bad: FilesystemConfig = toml::from_str("open_search = \"apend\"").unwrap();
        let e = bad.validate().unwrap_err();
        assert!(e.to_string().contains("open_search"), "{e}");

        let bad: FilesystemConfig = toml::from_str("attr_store = \"on\"").unwrap();
        assert!(bad.validate().is_err());
        let bad: FilesystemConfig = toml::from_str("time_source = \"local\"").unwrap();
        assert!(bad.validate().is_err());
    }

    #[test]
    fn dictionary_is_case_and_space_insensitive() {
        let c: FilesystemConfig = toml::from_str("open_search = \" APPEND \"").unwrap();
        assert!(c.validate().is_ok());
    }

    #[test]
    fn shell_rejects_program_dir() {
        let s: ShellConfig = toml::from_str("exe_search = [\"cwd\", \"path\"]").unwrap();
        assert!(s.validate().is_ok());
        let s: ShellConfig =
            toml::from_str("exe_search = [\"cwd\", \"program_dir\", \"path\"]").unwrap();
        let e = s.validate().unwrap_err();
        assert!(e.to_string().contains("program_dir"), "{e}");
    }

    #[test]
    fn numeric_guards_reject_zero() {
        let v: VideoConfig = toml::from_str("width = 0").unwrap();
        assert!(v.validate().is_err());
        let v: VideoConfig = toml::from_str("height = 0").unwrap();
        assert!(v.validate().is_err());
        let v: VideoConfig = toml::from_str("scale = 0").unwrap();
        assert!(v.validate().is_err());
        let t: TimeConfig = toml::from_str("fps = 0").unwrap();
        assert!(t.validate().is_err());
    }

    #[test]
    fn numeric_guards_accept_defaults() {
        assert!(VideoConfig::default().validate().is_ok());
        assert!(TimeConfig::default().validate().is_ok());
    }

    #[test]
    fn run_depth_guard() {
        let ok: RunConfig = toml::from_str("max_call_depth = 20").unwrap();
        assert!(ok.validate().is_ok());
        let bad: RunConfig = toml::from_str("max_call_depth = 0").unwrap();
        assert!(bad.validate().is_err());
        let bad: RunConfig = toml::from_str("max_call_depth = 256").unwrap();
        assert!(bad.validate().is_err());
    }

    #[test]
    fn log_level_dictionary() {
        let ok: LogConfig = toml::from_str("level = \"debug\"").unwrap();
        assert!(ok.validate().is_ok());
        let bad: LogConfig = toml::from_str("level = \"verbose\"").unwrap();
        assert!(bad.validate().is_err());
    }
    #[test]
    fn tz_offset_guard() {
        for v in ["0", "180", "-720", "1440", "-1440"] {
            let c: FilesystemConfig = toml::from_str(&format!("tz_offset_minutes = {v}")).unwrap();
            assert!(c.validate().is_ok(), "{v} должно быть допустимо");
        }
        let bad: FilesystemConfig = toml::from_str("tz_offset_minutes = 1441").unwrap();
        let e = bad.validate().unwrap_err();
        assert!(e.to_string().contains("tz_offset_minutes"), "{e}");
        let bad: FilesystemConfig = toml::from_str("tz_offset_minutes = -99999").unwrap();
        assert!(bad.validate().is_err());
    }

    #[test]
    fn interrupts_bases_are_fixed() {
        assert!(InterruptsConfig::default().validate().is_ok());
        let bad: InterruptsConfig = toml::from_str("pic_master_base = 16").unwrap();
        let e = bad.validate().unwrap_err();
        assert!(e.to_string().contains("pic_master_base"), "{e}");
        let bad: InterruptsConfig = toml::from_str("pic_slave_base = 8").unwrap();
        assert!(bad.validate().is_err());
    }
}

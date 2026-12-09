// Ver: 1 File: crate/emu_config/src/load.rs
//! Единая загрузка конфига (T0.7.1): формат по содержимому, ошибки фатальны.
//! Владелец разбора — emu_config: иначе CLI и GUI дублировали бы детект формата.

use std::fmt;
use std::io;
use std::path::{Path, PathBuf};

use serde::de::DeserializeOwned;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Format {
    Toml,
    Json,
}

impl fmt::Display for Format {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Format::Toml => "TOML",
            Format::Json => "JSON",
        })
    }
}

#[derive(Debug)]
pub enum ConfigError {
    Io { path: PathBuf, source: io::Error },
    Toml { path: Option<PathBuf>, source: toml::de::Error },
    Json { path: Option<PathBuf>, source: serde_json::Error },
    Validation(String),
}

impl ConfigError {
    /// parse(&str) не знает имени файла — read() подставляет его в ошибку.
    fn with_path(self, path: &Path) -> Self {
        match self {
            Self::Toml { path: None, source } => Self::Toml { path: Some(path.to_path_buf()), source },
            Self::Json { path: None, source } => Self::Json { path: Some(path.to_path_buf()), source },
            other => other,
        }
    }

    pub fn is_not_found(&self) -> bool {
        let r = matches!(self, Self::Io { source, .. } if source.kind() == io::ErrorKind::NotFound);
        r
    }
}

fn place(p: &Option<PathBuf>) -> String {
    match p {
        Some(p) => format!("'{}'", p.display()),
        None => "<строка>".to_string(),
    }
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io { path, source } => write!(f, "конфиг '{}': {}", path.display(), source),
            Self::Toml { path, source } => write!(f, "конфиг {} (TOML): {}", place(path), source),
            Self::Json { path, source } => write!(f, "конфиг {} (JSON): {}", place(path), source),
            Self::Validation(msg) => write!(f, "конфиг: {}", msg),
        }
    }
}

impl std::error::Error for ConfigError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io { source, .. } => Some(source),
            Self::Toml { source, .. } => Some(source),
            Self::Json { source, .. } => Some(source),
            Self::Validation(_) => None,
        }
    }
}

/// TOML не может начинаться с '{' на верхнем уровне, поэтому детект однозначен.
/// Комментарии '#' и пустой текст дают TOML.
pub fn detect(text: &str) -> Format {
    let t = text.trim_start_matches('\u{feff}').trim_start();
    if t.starts_with('{') { Format::Json } else { Format::Toml }
}

pub fn parse<T: DeserializeOwned>(text: &str) -> Result<T, ConfigError> {
    match detect(text) {
        Format::Json => serde_json::from_str(text)
            .map_err(|source| ConfigError::Json { path: None, source }),
        Format::Toml => toml::from_str(text)
            .map_err(|source| ConfigError::Toml { path: None, source }),
    }
}

/// Отсутствие файла — ошибка. Политику «дефолтный файл может отсутствовать»
/// реализует вызывающий через read_if_exists (Q143=B).
pub fn read<T: DeserializeOwned>(path: &Path) -> Result<T, ConfigError> {
    let text = std::fs::read_to_string(path).map_err(|source| ConfigError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    parse(&text).map_err(|e| e.with_path(path))
}

pub fn read_if_exists<T: DeserializeOwned>(path: &Path) -> Result<Option<T>, ConfigError> {
    match read(path) {
        Ok(v) => Ok(Some(v)),
        Err(e) if e.is_not_found() => Ok(None),
        Err(e) => Err(e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::Deserialize;

    #[derive(Debug, Deserialize, PartialEq)]
    struct Probe {
        a: u32,
        #[serde(default)]
        b: String,
    }

    fn tmp(tag: &str) -> PathBuf {
        std::env::temp_dir().join(format!("rusn_cfg_{}_{}.txt", tag, std::process::id()))
    }

    #[test]
    fn detects_json_by_brace() {
        assert_eq!(detect("  \n {\"a\":1}"), Format::Json);
    }

    #[test]
    fn detects_toml_by_default() {
        assert_eq!(detect("# комментарий\na = 1"), Format::Toml);
        assert_eq!(detect(""), Format::Toml);
        assert_eq!(detect("\u{feff}a = 1"), Format::Toml);
    }

    #[test]
    fn parses_both_formats_to_same_value() {
        let t: Probe = parse("a = 1\nb = \"x\"").unwrap();
        let j: Probe = parse(r#"{"a":1,"b":"x"}"#).unwrap();
        assert_eq!(t, j);
    }

    /// Б102: битый конфиг — ошибка, а не молчаливые дефолты.
    #[test]
    fn broken_toml_is_error() {
        assert!(parse::<Probe>("a = ").is_err());
    }

    #[test]
    fn broken_json_is_typed_error() {
        let e = parse::<Probe>("{\"a\":").unwrap_err();
        assert!(matches!(e, ConfigError::Json { .. }));
    }

    #[test]
    fn read_missing_file_is_not_found() {
        let p = tmp("missing");
        let _ = std::fs::remove_file(&p);
        let e = read::<Probe>(&p).unwrap_err();
        assert!(e.is_not_found());
    }

    #[test]
    fn read_if_exists_missing_is_none() {
        let p = tmp("opt_missing");
        let _ = std::fs::remove_file(&p);
        assert!(read_if_exists::<Probe>(&p).unwrap().is_none());
    }

    #[test]
    fn read_json_file_ok() {
        let p = tmp("json_ok");
        std::fs::write(&p, r#"{"a":7}"#).unwrap();
        let v: Probe = read(&p).unwrap();
        assert_eq!(v, Probe { a: 7, b: String::new() });
        let _ = std::fs::remove_file(&p);
    }
}
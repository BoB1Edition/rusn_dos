// Ver: 12 File: crate/emu_config/src/config/mod.rs
//! Типы конфигурации по функциональным группам + общие валидаторы.

use crate::ConfigError;

mod machine;
mod media;
mod io;
mod time;
mod run;
mod environment;
#[cfg(test)]
mod tests;

pub use machine::{CpuConfig, InterruptsConfig, MachineConfig, PortsConfig, ProvidersConfig};
pub use media::{GuiConfig, SoundConfig, VideoConfig};
pub use io::{DriverConfig, FilesystemConfig, ShellConfig};
pub use time::TimeConfig;
pub use run::{LogConfig, RunConfig, ToolchainConfig};
pub use environment::EnvironmentConfig;

pub const CONFIG_VERSION: u32 = 2;

pub(crate) fn one_of(
    section: &str,
    field: &str,
    value: &str,
    allowed: &[&str],
) -> Result<(), ConfigError> {
    let v = value.trim();
    if allowed.iter().any(|a| v.eq_ignore_ascii_case(a)) {
        return Ok(());
    }
    Err(ConfigError::Validation(format!(
        "[{section}] {field} = \"{value}\" недопустимо; ожидается одно из: {}",
        allowed.join(", ")
    )))
}

pub(crate) fn at_least(
    section: &str,
    field: &str,
    value: u32,
    min: u32,
) -> Result<(), ConfigError> {
    if value >= min {
        return Ok(());
    }
    Err(ConfigError::Validation(format!(
        "[{section}] {field} = {value} недопустимо; минимум {min}"
    )))
}

pub(crate) fn at_most(
    section: &str,
    field: &str,
    value: u32,
    max: u32,
) -> Result<(), ConfigError> {
    if value <= max {
        return Ok(());
    }
    Err(ConfigError::Validation(format!(
        "[{section}] {field} = {value} недопустимо; максимум {max}"
    )))
}

pub(crate) fn in_range(
    section: &str,
    field: &str,
    value: i32,
    min: i32,
    max: i32,
) -> Result<(), ConfigError> {
    if (min..=max).contains(&value) {
        return Ok(());
    }
    Err(ConfigError::Validation(format!(
        "[{section}] {field} = {value} недопустимо; ожидается {min}..={max}"
    )))
}

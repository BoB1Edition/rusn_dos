// Ver: 12 File: crate/emu_config/src/lib.rs
//! Схема конфига. Дефолты живут ТОЛЬКО в `impl Default` (T0.7.7).
//! Формат целевой (config_version = 2), обратная совместимость снята (Q163).

pub mod load;
pub use load::{ConfigError, Format};

mod config;
pub use config::{
    CONFIG_VERSION,
    CpuConfig, MachineConfig, VideoConfig, SoundConfig, DriverConfig, FilesystemConfig,
    ShellConfig, TimeConfig, ProvidersConfig, InterruptsConfig, PortsConfig, RunConfig,
    ToolchainConfig, LogConfig, GuiConfig, EnvironmentConfig,
};

// Ver: 12 File: crate/emu_config/src/config/machine.rs

use serde::{Deserialize, Serialize};

use crate::ConfigError;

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

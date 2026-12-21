// Ver: 1 File: crate/emu_diag/src/format.rs
//! Форматы трассы и стоп-отчёта (Q43/Q59).

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

use super::StopReport;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TraceFormat {
    /// Текущий исторический вид: `0x1000:0x0100: CD 21`.
    #[default]
    Default,
    /// Layout LOGCPU DOSBox-X (cpuLogType=1). Полная реализация — T2.4.
    DosBox,
    /// Машиночитаемая трасса. Пока заглушка.
    Json,
    /// Фиксированный вид: `1000:00000100  CD 21`.
    Fixed,
}

impl TraceFormat {
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "default" | "def" => Some(Self::Default),
            "dosbox" | "dosbox-x" | "dosboxx" => Some(Self::DosBox),
            "json" => Some(Self::Json),
            "fixed" | "fix" => Some(Self::Fixed),
            _ => None,
        }
    }
    /// Формат ещё не реализован → warn + fallback (не halt: это лог, а не исполнение).
    pub fn is_stub(self) -> bool {
        let result = matches!(self, Self::DosBox | Self::Json);
        result
    }
    pub fn effective(self) -> Self {
        if self.is_stub() {
            Self::Default
        } else {
            self
        }
    }
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Default => "default",
            Self::DosBox => "dosbox",
            Self::Json => "json",
            Self::Fixed => "fixed",
        }
    }
}

impl FromStr for TraceFormat {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::parse(s).ok_or_else(|| {
            let result = format!("unknown log format '{s}' (expected: default|dosbox|json|fixed)");
            result
        })
    }
}

impl fmt::Display for TraceFormat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum StopFormat {
    #[default]
    Text,
    Json,
}

impl StopFormat {
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "text" => Some(Self::Text),
            "json" => Some(Self::Json),
            _ => None,
        }
    }
    pub fn render(self, r: &StopReport) -> String {
        match self {
            Self::Text => r.to_text(),
            Self::Json => r.to_json(),
        }
    }
}

impl FromStr for StopFormat {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::parse(s).ok_or_else(|| format!("unknown stop format '{s}' (expected: text|json)"))
    }
}

// Ver: 1 File: crate/emu_diag/src/kind.rs
//! Причина остановки (Q8=C: halt — сигнал о нашем пробеле).

use serde::{Deserialize, Serialize};

pub const EXIT_EMULATOR_STOP: u8 = 70;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StopKind {
    /// Однобайтовый опкод не реализован.
    Opcode,
    /// Двухбайтовый 0F xx не реализован.
    Opcode0F,
    /// x87 ESC-группа не реализована.
    FpuEsc,
    /// Вектор без нативного обработчика.
    Interrupt,
    /// Порт из класса Planned/Unknown (T0.6).
    Port,
    /// MMIO вне описанной карты (T0.6).
    Mmio,
    /// Опкод новее выбранной модели CPU (T2.0).
    ModelGate,
    /// Исключение при незаполненном векторе IVT (T0.3).
    ExceptionUnhandled,
    /// HLT при IF=0 — проснуться некому (T0.2).
    HaltedIfClear,
    /// Кодировка, определённая как #UD, но fault-инфраструктуры ещё нет.
    InvalidEncoding,
}

impl StopKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Opcode => "opcode",
            Self::Opcode0F => "opcode_0f",
            Self::FpuEsc => "fpu_esc",
            Self::Interrupt => "interrupt",
            Self::Port => "port",
            Self::Mmio => "mmio",
            Self::ModelGate => "model_gate",
            Self::ExceptionUnhandled => "exception_unhandled",
            Self::HaltedIfClear => "halted_if_clear",
            Self::InvalidEncoding => "invalid_encoding",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::Opcode => "OPCODE NOT IMPLEMENTED",
            Self::Opcode0F => "0F OPCODE NOT IMPLEMENTED",
            Self::FpuEsc => "x87 INSTRUCTION NOT IMPLEMENTED",
            Self::Interrupt => "INTERRUPT HAS NO HANDLER",
            Self::Port => "I/O PORT NOT IMPLEMENTED",
            Self::Mmio => "MMIO NOT MAPPED",
            Self::ModelGate => "OPCODE NOT AVAILABLE ON THIS CPU MODEL",
            Self::ExceptionUnhandled => "EXCEPTION WITH EMPTY IVT VECTOR",
            Self::HaltedIfClear => "HLT WITH IF=0",
            Self::InvalidEncoding => "INVALID INSTRUCTION ENCODING (#UD)",
        }
    }
}

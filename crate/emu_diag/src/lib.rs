// Ver: 4 File: crate/emu_diag/src/lib.rs

//! Диагностика эмулятора: единый отчёт об остановке и форматы трассы.
//! Лист-крейт: не знает про CPU/шину/DOS, хранит только простые данные.
//! Контекст заполняет тот слой, который им владеет (x86 → регистры/FPU,
//! dos → PSP/AH, bus → порт).

mod format;
mod kind;
mod report;
mod snap;
#[cfg(test)]
mod tests;

pub use format::{StopFormat, TraceFormat};
pub use kind::EXIT_EMULATOR_STOP;
pub use kind::StopKind;
pub use report::StopReport;
pub use snap::{
    DosSnap, FpuRegSnap, FpuSnap, ModRmSnap, PortSnap, PrefixSnap, RegsSnap,
};

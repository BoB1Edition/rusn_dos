// Ver: 23 File: crate/dos/src/system/mod.rs
//! Интеграционная шина DOS: DosSystem — материнская плата + CPU + файловая
//! система, шаг исполнения, кадр хост-цикла, нативные сервисы (gate),
//! состояние EMS/консоли/EXEC, SYSVARS/List of Lists.

mod ems;
mod types;
mod machine;
mod mem;
mod construct;
mod clock;
mod render;
mod step;
mod sysvars;
#[cfg(test)]
mod tests;

pub use ems::EmsState;
pub use types::{ConsoleInputState, ExecRequest};

use bus::Motherboard;
use emu_config::{EnvironmentConfig, MachineConfig, TimeConfig};
use x86::cpu::X86Cpu;

use crate::filesystem::FileSystem;
use crate::process::ProcessManager;

pub struct DosSystem {
    pub machine: Motherboard,
    pub cpu: X86Cpu,
    pub filesystem: FileSystem,
    pub ems: EmsState,
    pub first_mcb_segment: u16,
    frame_cycles: u64,
    clock_base_secs: i64,
    pub dta_segment: u16,
    pub dta_offset: u16,
    pub machine_config: MachineConfig,
    pub time_config: TimeConfig,
    pub console_input: ConsoleInputState,
    pub scale_buf: Vec<u32>,
    pub exit_code: u8,
    pub program_terminated: bool,
    pub environment: EnvironmentConfig,
    pub break_check: bool,
    pub exec_request: Option<ExecRequest>,
    pub child_exit_code: u8,
    pub child_exit_type: u8,
    pub process_manager: ProcessManager,
    pub sysvars_segment: u16,
    pub sysvars_offset: u16,
    pub suspended: Option<u8>,
}

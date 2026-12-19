// Ver: 23 File: crate/dos/src/system/construct.rs

use std::time::{SystemTime, UNIX_EPOCH};

use bus::{Motherboard};
use emu_config::{EnvironmentConfig, MachineConfig, TimeConfig};
use x86::cpu::X86Cpu;
use x86::instructions::stack;

use super::machine::CpuBus;
use super::{ConsoleInputState, DosSystem, EmsState};
use crate::filesystem::FileSystem;
use crate::process::ProcessManager;

pub(super) fn frame_budget_cycles(cpu_hz: u32, fps: u16) -> u64 {
    (cpu_hz as u64 / fps.max(1) as u64).max(1)
}

impl DosSystem {
    pub fn new(
        machine: Motherboard,
        cpu: X86Cpu,
        config: MachineConfig,
        time: TimeConfig,
        environment: EnvironmentConfig,
    ) -> Self {
        let mut machine = machine;
        machine.a20_enabled = config.a20_enable;
        let frame = frame_budget_cycles(machine.cpu_hz(), time.fps);
        let base = match time.base_date.as_deref() {
            Some(s) => match crate::calendar::parse_date(s) {
                Some((y, m, d)) => crate::calendar::unix_secs_from_date(y, m, d),
                None => {
                    log::warn!("base_date '{s}' не разобрана — эпоха от хоста");
                    SystemTime::now()
                        .duration_since(UNIX_EPOCH)
                        .map(|d| d.as_secs() as i64)
                        .unwrap_or(0)
                }
            },
            None => SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_secs() as i64)
                .unwrap_or(0),
        };
        Self {
            machine,
            cpu,
            filesystem: FileSystem::new(),
            ems: EmsState::default(),
            first_mcb_segment: 0x60,
            frame_cycles: frame,
            dta_segment: 0,
            dta_offset: 0x0080,
            machine_config: config,
            time_config: time,
            console_input: ConsoleInputState::default(),
            scale_buf: Vec::new(),
            exit_code: 0,
            clock_base_secs: base,
            program_terminated: false,
            environment: environment,
            break_check: false,
            exec_request: None,
            child_exit_code: 0,
            child_exit_type: 0,
            process_manager: ProcessManager::default(),
            sysvars_segment: 0,
            sysvars_offset: 0,
            suspended: None,
        }
    }

    pub fn suspend_for_key(&mut self, vector: u8) {
        self.suspended = Some(vector);
        log::debug!("INT {:02X}h waits for key (stub loop)", vector);
    }

    #[inline(always)]
    pub fn push16(&mut self, value: u16) {
        let mut bus = CpuBus {
            mem: &mut self.machine,
        };
        stack::push16(&mut self.cpu, &mut bus, value);
    }
}

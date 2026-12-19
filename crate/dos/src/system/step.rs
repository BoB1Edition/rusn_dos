// Ver: 23 File: crate/dos/src/system/step.rs

use bus::{Cpu, Display, Machine};
use x86::flags;

use crate::ivt;

use super::machine::CpuBus;
use super::DosSystem;

impl DosSystem {
    pub fn step(&mut self) {
        // Gate (Q231=B): CS:IP == вход трамплина нативного вектора →
        // сервис исполняется ДО выборки инструкции. Затем CPU сам
        // прогоняет стаб и настоящий IRET.
        if !self.cpu.is_halted() {
            let cs = self.cpu.registers.cs();
            let ip = self.cpu.registers.ip();
            if let Some(v) = ivt::native_vector_at(cs, ip) {
                self.run_native_service(v);
            }
        }
        {
            let mut bus = CpuBus {
                mem: &mut self.machine,
            };
            self.cpu.step(&mut bus);
        }
        // Арбитраж INTR на границе инструкции (после step: тень STI/MOV SS
        // уже перенесена в inhibit_interrupts).
        if self.cpu.is_stopped() || !self.cpu.can_accept_intr() || !self.machine.pic.has_pending() {
            return;
        }
        if let Some(vector) = self.machine.pic.acknowledge() {
            // Безусловно: возврат из IRQ ведёт на адрес в кадре, а не «за INT».
            self.cpu.resume();
            self.raise_interrupt(vector);
        }
    }

    /// Нативный сервис + патч образа флагов в кадре (Q235=B).
    /// Кадр после INT/pushf+call: [SP]=IP, [SP+2]=CS, [SP+4]=FLAGS.
    /// IRET снимает флаги ИЗ КАДРА, поэтому результат сервиса пишем туда —
    /// ровно так это делает настоящий DOS INT 21h.
    fn run_native_service(&mut self, vector: u8) {
        const STATUS: u16 = flags::CF | flags::PF | flags::AF | flags::ZF | flags::SF | flags::OF;
        let ss = self.cpu.registers.ss();
        let sp = self.cpu.registers.sp();
        let saved = self.read_u16(ss, sp.wrapping_add(4));
        self.dispatch(vector);
        let live = self.cpu.registers.flags();
        // IF/TF/DF/IOPL — из исходного кадра: прерывания после IRET
        // возвращаются в состояние вызывающего.
        self.write_u16(ss, sp.wrapping_add(4), (saved & !STATUS) | (live & STATUS));
    }

    pub fn dispatch(&mut self, vector: u8) {
        crate::interrupts::dispatch(self, vector);
    }

    #[inline(always)]
    pub fn raise_interrupt(&mut self, vector: u8) {
        // Один владелец механики кадра с INT n (R11).
        x86::instructions::system::push_frame(&mut self.cpu, &mut self.machine, vector);
    }

    pub fn step_frame(&mut self, mut display: Option<&mut dyn Display>) {
        const POLL_INTERVAL: usize = 256;
        let start = self.machine.cycles();
        let mut executed = 0usize;

        while !self.cpu.is_stopped()
            && self.machine.cycles().wrapping_sub(start) < self.frame_cycles
        {
            self.step();
            executed += 1;

            if self.exec_request.is_some() {
                let mut pm = std::mem::take(&mut self.process_manager);
                match pm.start_child(self) {
                    Ok(()) => {}
                    Err(code) => {
                        log::error!("EXEC failed, error code {}", code);
                        crate::interrupts::dos::misc::set_carry_flag(self, true);
                        self.cpu.registers.set_ax(code as u16);
                    }
                }
                self.process_manager = pm;
                continue;
            }

            if !self.process_manager.parent_stack.is_empty()
                && (self.cpu.is_stopped() || self.program_terminated)
            {
                let mut pm = std::mem::take(&mut self.process_manager);
                pm.finish_child(self);
                self.process_manager = pm;
                continue;
            }

            if executed % POLL_INTERVAL == 0 {
                if let Some(d) = display.as_deref_mut() {
                    if !d.is_open() {
                        self.cpu.mark_stopped();
                        return;
                    }
                    for (scancode, ascii) in d.poll_keys() {
                        self.machine.keyboard.push_key(scancode, ascii);
                    }
                }
            }
        }

        if self.machine.video.dirty {
            if let Some(d) = display.as_deref_mut() {
                self.render(d);
            } else {
                self.machine.video.dirty = false;
            }
        }
    }
}

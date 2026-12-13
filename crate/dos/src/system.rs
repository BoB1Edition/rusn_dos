// Ver: 16 File: crate/dos/src/system.rs

use std::time::{SystemTime, UNIX_EPOCH};

use bus::peripherals::video::{VideoMode, letterbox43, scale_into_rect};
use bus::{Cpu, Display, Machine, Motherboard};
use emu_config::{EnvironmentConfig, MachineConfig, TimeConfig};
use x86::cpu::X86Cpu;
use x86::flags;

use crate::filesystem::FileSystem;
use crate::ivt;
use crate::process::ProcessManager;

#[derive(Debug, Clone)]
pub struct SuspendedCall {
    pub vector: u8,
    pub cs: u16,
    pub ip: u16,
    pub flags: u16,
    pub sp: u16,
    pub ss: u16,
}

#[derive(Debug, Clone)]
pub struct EmsState {
    pub page_frame_segment: u16,
    pub total_pages: u16,
    pub free_pages: u16,
    pub next_handle: u16,
    pub handles: Vec<(u16, u16)>,
}

impl Default for EmsState {
    fn default() -> Self {
        Self {
            page_frame_segment: 0xD000,
            total_pages: 256,
            free_pages: 256,
            next_handle: 1,
            handles: Vec::new(),
        }
    }
}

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
    pub suspended: Option<SuspendedCall>,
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
}

/// T0.1.5: бюджет кадра в тактах CPU = cpu_hz / fps.
/// `fps.max(1)` — страховка от деления на ноль при ручном TimeConfig:
/// fps=0 трактуется как 1 (бюджет = секунда тактов), а не «бюджет = 1».
/// Из конфига fps ≥ 1 гарантирует TimeConfig::validate.
fn frame_budget_cycles(cpu_hz: u32, fps: u16) -> u64 {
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
            suspended: None,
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
        }
    }

    pub fn guest_clock(&self) -> (i64, u8) {
        let hz = self.machine.cpu_hz() as u64;
        if self.time_config.deterministic {
            let c = self.machine.cycles();
            (
                self.clock_base_secs + (c / hz) as i64,
                ((c % hz) * 100 / hz) as u8,
            )
        } else {
            match SystemTime::now().duration_since(UNIX_EPOCH) {
                Ok(d) => (d.as_secs() as i64, (d.subsec_millis() / 10) as u8),
                Err(_) => (self.clock_base_secs, 0),
            }
        }
    }

    pub fn guest_local_secs(&self) -> (i64, u8) {
        let (s, h) = self.guest_clock();
        (s + (self.filesystem.tz_offset_minutes() as i64) * 60, h)
    }

    #[inline(always)]
    pub fn push16(&mut self, value: u16) {
        let mut bus = CpuBus {
            mem: &mut self.machine,
        };
        x86::instructions::stack::push16(&mut self.cpu, &mut bus, value);
    }

    #[inline(always)]
    pub fn get_dta_addr(&self) -> u32 {
        ((self.dta_segment as u32) << 4) + self.dta_offset as u32
    }

    #[inline(always)]
    pub fn phys(segment: u16, offset: u16) -> u32 {
        ((segment as u32) << 4).wrapping_add(offset as u32)
    }

    #[inline(always)]
    pub fn read_u8(&self, segment: u16, offset: u16) -> u8 {
        self.machine.read_mem_u8(Self::phys(segment, offset))
    }

    #[inline(always)]
    pub fn read_u16(&self, segment: u16, offset: u16) -> u16 {
        self.machine.read_mem_u16(Self::phys(segment, offset))
    }

    #[inline(always)]
    pub fn write_u8(&mut self, segment: u16, offset: u16, value: u8) {
        self.machine
            .write_mem_u8(Self::phys(segment, offset), value);
    }

    #[inline(always)]
    pub fn write_u16(&mut self, segment: u16, offset: u16, value: u16) {
        self.machine
            .write_mem_u16(Self::phys(segment, offset), value);
    }

    #[inline(always)]
    pub fn read_phys_u8(&self, addr: u32) -> u8 {
        self.machine.read_mem_u8(addr)
    }

    #[inline(always)]
    pub fn read_phys_u16(&self, addr: u32) -> u16 {
        self.machine.read_mem_u16(addr)
    }

    #[inline(always)]
    pub fn read_phys_u32(&self, addr: u32) -> u32 {
        self.machine.read_mem_u32(addr)
    }

    #[inline(always)]
    pub fn write_phys_u8(&mut self, addr: u32, value: u8) {
        self.machine.write_mem_u8(addr, value);
    }

    #[inline(always)]
    pub fn write_phys_u16(&mut self, addr: u32, value: u16) {
        self.machine.write_mem_u16(addr, value);
    }

    #[inline(always)]
    pub fn write_phys_u32(&mut self, addr: u32, value: u32) {
        self.machine.write_mem_u32(addr, value);
    }

    pub fn step(&mut self) {
        {
            let mut bus = CpuBus {
                mem: &mut self.machine,
            };
            self.cpu.step(&mut bus);
        }
        if let Some(vector) = self.cpu.pending_interrupt.take() {
            self.dispatch(vector);
            return;
        }
        if self.cpu.is_stopped() || !self.cpu.can_accept_intr() || !self.machine.pic.has_pending() {
            return;
        }
        // Б309: пока гость припаркован в шиме INT 16h, обслуживаем ТОЛЬКО
        // нативные векторы. Guest-обработчик побежал бы с IP за INT 16h,
        // а вернуться ему некуда — трамплины появятся в T0.3.2.
        // Ненативный IRQ остаётся в IRR и дойдёт сразу после resume().
        if self.suspended.is_some() {
            match self.machine.pic.pending_vector() {
                Some(v) if ivt::is_internal(&self.machine, v) => {}
                _ => return,
            }
        }
        if let Some(vector) = self.machine.pic.acknowledge() {
            // Пробуждение — только если гость не припаркован в шиме:
            // тик таймера не отменяет ожидание клавиши.
            if self.suspended.is_none() {
                self.cpu.resume();
            }
            self.raise_interrupt(vector);
        }
    }

    pub fn dispatch(&mut self, vector: u8) {
        crate::interrupts::dispatch(self, vector);
    }

    pub fn raise_interrupt(&mut self, vector: u8) {
        if ivt::is_internal(&self.machine, vector) {
            self.dispatch(vector);
            return;
        }
        let flags = self.cpu.registers.flags();
        let cs = self.cpu.registers.cs();
        let ip = self.cpu.registers.ip();
        x86::instructions::stack::push16(&mut self.cpu, &mut self.machine, flags);
        x86::instructions::stack::push16(&mut self.cpu, &mut self.machine, cs);
        x86::instructions::stack::push16(&mut self.cpu, &mut self.machine, ip);

        let mut f = flags;
        f &= !(flags::IF | flags::TF);
        self.cpu.registers.set_flags(f);

        let addr = (vector as u32) * 4;
        let ip = self.machine.read_mem_u16(addr);
        let cs = self.machine.read_mem_u16(addr + 2);
        self.cpu.registers.set_cs(cs);
        self.cpu.registers.set_ip(ip);
    }

    pub fn take_frame(&mut self) -> Option<(Vec<u32>, usize, usize)> {
        if !self.machine.video.dirty {
            return None;
        }
        self.machine.video.dirty = false;
        let pal = self.machine.video.palette_rgb8();
        let (buffer, w, h) = match (self.machine.video.vbe_mode, self.machine.video.mode) {
            (Some(vbe), _) => {
                let buf = self.machine.video.render_vbe(vbe, &pal);
                let (w, h) = vbe.dims();
                (buf, w, h)
            }
            (None, VideoMode::Text80x25) => (self.machine.video.render_text(&pal), 640, 400),
            (None, VideoMode::Mode13h) => (self.machine.video.render_mode13(&pal), 320, 200),
            (None, m) => {
                let (w, h) = m.planar_dims().unwrap_or((320, 200));
                let buf = self.machine.video.render_planar(w, h, &pal);
                (buf, w, h)
            }
        };
        Some((buffer, w, h))
    }

    pub fn render(&mut self, display: &mut dyn Display) {
        let frame = self.take_frame();
        if let Some((buffer, w, h)) = frame {
            let (dw, dh) = display.size();
            if self.scale_buf.len() != dw * dh {
                self.scale_buf.resize(dw * dh, 0);
            }
            let (ox, oy, rw, rh) = letterbox43(dw, dh);
            scale_into_rect(&buffer, w, h, &mut self.scale_buf, dw, dh, ox, oy, rw, rh);
            display.update(&self.scale_buf, dw, dh);
        }
    }

    pub fn step_frame(&mut self, mut display: Option<&mut dyn Display>) {
        const POLL_INTERVAL: usize = 256;
        let start = self.machine.cycles();
        let mut executed = 0usize;
        let mut idle = 0usize;

        // is_stopped(), не halted: idle-HLT не должен завершать кадр (T0.2.4).
        while !self.cpu.is_stopped()
            && self.machine.cycles().wrapping_sub(start) < self.frame_cycles
        {
            // (1) Ожидание клавиши (DOS INT 16h). Инструкций нет, тактов нет.
            if self.suspended.is_some() {
                self.step(); // idle-квант + арбитраж IRQ0 → BDA
                // Опрос хоста — не на каждой итерации: иначе 275k pump'ов за кадр.
                if idle % POLL_INTERVAL == 0 {
                    if let Some(d) = display.as_deref_mut() {
                        d.pump_events();
                        if !d.is_open() {
                            self.cpu.mark_stopped();
                            return;
                        }
                        for (scancode, ascii) in d.poll_keys() {
                            self.machine.keyboard.push_key(scancode, ascii);
                        }
                        if self.machine.video.dirty {
                            self.render(d);
                        }
                    }
                }
                if self.machine.keyboard.has_key() {
                    if let Some(call) = self.suspended.take() {
                        log::debug!("Key available, re-dispatching INT {:02X}h", call.vector);
                        self.cpu.resume();
                        self.dispatch(call.vector);
                    }
                }
                idle += 1;
                continue;
            }

            // (2) Одна инструкция ИЛИ один idle-квант HLT (T0.2.4).
            self.step();
            executed += 1;

            // (3) EXEC: запуск ребёнка.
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

            // (4) Завершение ребёнка. is_stopped(), не halted:
            //     ребёнок в idle-HLT ещё жив.
            if !self.process_manager.parent_stack.is_empty()
                && (self.cpu.is_stopped() || self.program_terminated)
            {
                let mut pm = std::mem::take(&mut self.process_manager);
                pm.finish_child(self);
                self.process_manager = pm;
                continue;
            }

            // (5) Опрос ввода хоста.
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

    pub fn is_halted(&self) -> bool {
        self.cpu.halted
    }

    pub fn is_stopped(&self) -> bool {
        self.cpu.is_stopped()
    }

    pub fn suspend_for_key(&mut self, vector: u8) {
        self.suspended = Some(SuspendedCall {
            vector,
            cs: 0,
            ip: 0,
            flags: 0,
            sp: 0,
            ss: 0, // больше не используются
        });
        // Q219=B: ожидание — настоящий idle-HLT. Время идёт тем же квантом,
        // что и guest `sti; hlt`, а не отдельным add_cycles в step_frame.
        self.cpu.enter_idle();
        log::debug!("Suspended INT {:02X}h for key wait (idle)", vector);
    }

    pub fn init_sysvars(&mut self) {
        const SYSVARS_SEG: u16 = 0x0060;
        const SYSVARS_OFF: u16 = 0x0026;

        self.sysvars_segment = SYSVARS_SEG;
        self.sysvars_offset = SYSVARS_OFF;

        let base = ((SYSVARS_SEG as u32) << 4) + SYSVARS_OFF as u32;

        // -2: Segment of first MCB
        self.machine
            .write_mem_u16(base.wrapping_sub(2), self.first_mcb_segment);

        // 0: Pointer to first DPB (заглушка — 0xFFFF:0xFFFF)
        self.machine.write_mem_u32(base, 0xFFFFFFFF);

        // 4: Pointer to SFT (заглушка)
        self.machine.write_mem_u32(base + 4, 0xFFFFFFFF);

        // 8: Pointer to CLOCK$ device (заглушка)
        self.machine.write_mem_u32(base + 8, 0xFFFFFFFF);

        // 12: Pointer to CON device (заглушка)
        self.machine.write_mem_u32(base + 12, 0xFFFFFFFF);

        // 16: Max bytes per sector
        self.machine.write_mem_u16(base + 16, 512);

        // 18: Pointer to disk buffer info (заглушка)
        self.machine.write_mem_u32(base + 18, 0xFFFFFFFF);

        // 22: Pointer to CDS array (заглушка)
        self.machine.write_mem_u32(base + 22, 0xFFFFFFFF);

        // 26: Pointer to FCB SFT (заглушка)
        self.machine.write_mem_u32(base + 26, 0xFFFFFFFF);

        // 30: Number of FCB entries
        self.machine.write_mem_u16(base + 30, 16);

        // 32: Number of buffers
        self.machine.write_mem_u16(base + 32, 20);

        // 34: Number of lookahead buffers
        self.machine.write_mem_u16(base + 34, 0);

        // 36: Boot drive (3 = C:)
        self.machine.write_mem_u8(base + 36, 3);

        // 37: Dword-move flag
        self.machine.write_mem_u8(base + 37, 0);

        // 38: Extended memory size (KB)
        let ext_mem_kb = (crate::consts::DOS_MEMORY_SIZE / 1024).saturating_sub(1024) as u16;
        self.machine.write_mem_u16(base + 38, ext_mem_kb);

        log::info!(
            "SysVars initialized at {:04X}:{:04X}, first MCB = {:04X}",
            SYSVARS_SEG,
            SYSVARS_OFF,
            self.first_mcb_segment
        );
    }
}

struct CpuBus<'a> {
    mem: &'a mut Motherboard,
}

impl Machine for CpuBus<'_> {
    fn cycles(&self) -> u64 {
        self.mem.cycles()
    }
    fn add_cycles(&mut self, n: u64) {
        self.mem.add_cycles(n);
    }
    fn read_mem_u8(&self, addr: u32) -> u8 {
        self.mem.read_mem_u8(addr)
    }
    fn write_mem_u8(&mut self, addr: u32, val: u8) {
        self.mem.write_mem_u8(addr, val);
    }
    fn in_port(&mut self, port: u16) -> u8 {
        self.mem.in_port(port)
    }
    fn out_port(&mut self, port: u16, val: u8) {
        self.mem.out_port(port, val);
    }
    fn trigger_irq(&mut self, irq_line: u8) {
        self.mem.trigger_irq(irq_line);
    }
    fn handle_software_interrupt(&mut self, vector: u8) -> bool {
        ivt::is_internal(self.mem, vector)
    }
    fn is_halted(&self) -> bool {
        self.mem.is_halted()
    }
    fn halt(&mut self) {
        self.mem.halt();
    }
}

impl Machine for DosSystem {
    fn cycles(&self) -> u64 {
        self.machine.cycles()
    }
    fn add_cycles(&mut self, n: u64) {
        self.machine.add_cycles(n);
    }
    fn read_mem_u8(&self, addr: u32) -> u8 {
        self.machine.read_mem_u8(addr)
    }
    fn write_mem_u8(&mut self, addr: u32, val: u8) {
        self.machine.write_mem_u8(addr, val);
    }
    fn in_port(&mut self, port: u16) -> u8 {
        self.machine.in_port(port)
    }
    fn out_port(&mut self, port: u16, val: u8) {
        self.machine.out_port(port, val);
    }
    fn trigger_irq(&mut self, irq_line: u8) {
        self.machine.trigger_irq(irq_line);
    }
    fn handle_software_interrupt(&mut self, vector: u8) -> bool {
        ivt::is_internal(&self.machine, vector)
    }
    fn is_halted(&self) -> bool {
        self.cpu.halted
    }
    fn halt(&mut self) {
        self.cpu.mark_stopped();
    }
}

#[derive(Debug, Clone, Default)]
pub struct ConsoleInputState {
    pub active: bool,
    pub buffer_seg: u16,
    pub buffer_off: u16,
    pub max_chars: u8,
    pub current_count: u8,
}

#[derive(Debug, Clone)]
pub struct ExecRequest {
    pub path: String,
    pub env_seg: u16,
    pub cmdline_seg: u16,
    pub cmdline_off: u16,
    pub fcb1_seg: u16,
    pub fcb1_off: u16,
    pub fcb2_seg: u16,
    pub fcb2_off: u16,
}

#[cfg(test)]
mod tests {
    use super::*;
    use x86::model::CpuModel;

    fn sys() -> DosSystem {
        sys_with_time(TimeConfig::default())
    }

    fn sys_with_time(time: TimeConfig) -> DosSystem {
        let mut machine = Motherboard::new(0x40000, CpuModel::default().cpu_hz_nz());
        crate::ivt::init_ivt(&mut machine);
        let mut s = DosSystem::new(
            machine,
            X86Cpu::new(),
            MachineConfig::default(),
            time,
            EnvironmentConfig::default(),
        );
        s.cpu.registers.set_flags(flags::IF | 0x02);
        assert!(
            crate::ivt::is_internal(&s.machine, 0x08),
            "предусловие: INT 08h обязан быть нативным"
        );
        s
    }

    fn put_code(s: &mut DosSystem, bytes: &[u8]) {
        for (i, b) in bytes.iter().enumerate() {
            s.write_phys_u8(0x10000 + i as u32, *b);
        }
        s.cpu.registers.set_cs(0x1000);
        s.cpu.registers.set_ip(0);
        s.cpu.registers.set_ss(0x2000);
        s.cpu.registers.set_sp(0x1000);
    }

    fn spin_loop(s: &mut DosSystem) {
        put_code(s, &[0xEB, 0xFE]);
    }

    fn bda_ticks(s: &DosSystem) -> u16 {
        s.machine.read_mem_u16(0x46C)
    }

    #[test]
    fn irq0_reaches_bda_via_pic() {
        let mut s = sys();
        spin_loop(&mut s);
        // ~2.2 периода PIT channel 0 при 66 МГц (период ≈ 3.63 млн тактов).
        s.machine.add_cycles(8_000_000);
        s.step(); // арбитраж обязан признать IRQ0 и доставить вектор 08h
        assert!(bda_ticks(&s) > 0, "IRQ0 → PIC → IVT[08h] → тик BDA 0x46C");
    }

    #[test]
    fn frame_budget_is_measured_in_cycles() {
        // fps=1000 → бюджет 66_000 тактов вместо 1.1 млн: тест быстрый.
        let mut s = sys_with_time(TimeConfig {
            fps: 1000,
            ..TimeConfig::default()
        });
        spin_loop(&mut s);
        let before = s.machine.cycles();
        s.step_frame(None);
        let spent = s.machine.cycles() - before;
        assert!(spent >= s.frame_cycles, "кадр не выбрал бюджет: {spent}");
        assert!(
            spent < s.frame_cycles + 16,
            "перебор больше инструкции: {spent}"
        );
        assert!(!s.cpu.halted, "код бесконечный — кадр кончился по тактам");
    }

    /// Бюджет следует за fps; fps=0 не делит на ноль.
    #[test]
    fn frame_budget_follows_fps() {
        let hz = CpuModel::default().cpu_hz();
        assert_eq!(frame_budget_cycles(hz, 30), frame_budget_cycles(hz, 60) * 2);
        // Guard клампит ЗНАМЕНАТЕЛЬ: fps=0 ≡ fps=1 → бюджет = секунда тактов.
        // Из конфига fps ≥ 1 гарантирует TimeConfig::validate; это только страховка
        // для ручного TimeConfig в тестах.
        assert_eq!(frame_budget_cycles(hz, 0), hz as u64);
        assert_eq!(frame_budget_cycles(hz, 0), frame_budget_cycles(hz, 1));
        // Крайний делитель не даёт нулевой кадр.
        assert!(frame_budget_cycles(hz, u16::MAX) >= 1);
    }

    /// P4: одинаковый код и одинаковый бюджет → одинаковые такты.
    #[test]
    fn frame_budget_is_deterministic() {
        let t = TimeConfig {
            fps: 1000,
            ..TimeConfig::default()
        };
        let mut a = sys_with_time(t.clone());
        let mut b = sys_with_time(t);
        spin_loop(&mut a);
        spin_loop(&mut b);
        a.step_frame(None);
        b.step_frame(None);
        assert_eq!(a.machine.cycles(), b.machine.cycles());
        assert!(a.machine.cycles() > 0);
    }

    /// Б297: base_date на границе эпохи + отрицательный tz не даёт год < 1980.
    #[test]
    fn negative_tz_at_dos_epoch_clamps_year() {
        let mut s = sys_with_time(TimeConfig {
            base_date: Some("1980-01-01".into()),
            ..TimeConfig::default()
        });
        s.filesystem.set_tz_offset_minutes(-60);
        crate::interrupts::dos::misc::get_system_date(&mut s);
        assert_eq!(s.cpu.registers.cx(), 1980, "год не должен уйти в 1979");
        assert_eq!(s.cpu.registers.dh(), 1);
        assert_eq!(s.cpu.registers.dl(), 1);
        assert_eq!(s.cpu.registers.al(), 2, "1980-01-01 — вторник");
    }
    #[test]
    fn pic_bases_match_config_schema() {
        use bus::peripherals::pic::{MASTER_BASE, SLAVE_BASE};
        assert_eq!(MASTER_BASE, emu_config::InterruptsConfig::MASTER_BASE);
        assert_eq!(SLAVE_BASE, emu_config::InterruptsConfig::SLAVE_BASE);
    }

    #[test]
    fn sti_hlt_wakes_on_irq0() {
        let mut s = sys();
        put_code(&mut s, &[0xFB, 0xF4, 0xEB, 0xFE]); // sti; hlt; jmp $
        s.cpu.registers.set_flags(0x02); // IF=0 до STI
        // Подводим к границе периода PIT (~3.63 млн тактов), IRQ0 ещё нет.
        s.machine.add_cycles(3_600_000);
        assert_eq!(bda_ticks(&s), 0);
        for _ in 0..20_000 {
            s.step();
            if bda_ticks(&s) > 0 {
                break;
            }
        }
        assert!(bda_ticks(&s) > 0, "IRQ0 обязан разбудить HLT");
        assert!(!s.cpu.is_idle(), "после wake CPU не в idle");
        assert!(!s.cpu.is_stopped());
        assert_eq!(s.cpu.registers.ip(), 2, "IP за HLT — на jmp $");
    }

    /// HLT при IF=0 — фатальный останов с корректным kind.
    #[test]
    fn cli_hlt_is_fatal_stop() {
        let mut s = sys();
        put_code(&mut s, &[0xFA, 0xF4]); // cli; hlt
        s.step();
        s.step();
        assert!(s.cpu.is_stopped());
        assert!(!s.cpu.is_idle());
        assert_eq!(
            s.cpu.stop.as_ref().unwrap().kind,
            emu_diag::StopKind::HaltedIfClear
        );
    }

    /// Q215=A: idle продвигает время фиксированным квантом (P4).
    #[test]
    fn idle_hlt_advances_cycles() {
        let mut s = sys();
        put_code(&mut s, &[0xF4, 0xEB, 0xFE]);
        s.step(); // HLT при IF=1
        assert!(s.cpu.is_idle());
        let before = s.machine.cycles();
        for _ in 0..100 {
            s.cpu.step(&mut s.machine);
        }
        assert_eq!(s.machine.cycles() - before, 100 * x86::timing::IDLE_CYCLES);
        assert_eq!(s.cpu.registers.ip(), 1, "idle не двигает IP");
    }

    /// Idle не завершает кадр: бюджет выбирается полностью.
    #[test]
    fn idle_hlt_does_not_end_frame() {
        let mut s = sys_with_time(TimeConfig {
            fps: 1000,
            ..TimeConfig::default()
        });
        put_code(&mut s, &[0xF4]);
        s.step();
        let before = s.machine.cycles();
        s.step_frame(None);
        assert!(s.machine.cycles() - before >= s.frame_cycles);
        assert!(
            s.cpu.is_idle(),
            "кадр кончился по тактам, CPU всё ещё ждёт IRQ"
        );
    }

    /// Q219=B: ожидание клавиши двигает время, но НЕ исполняет guest-код.
    #[test]
    fn key_wait_advances_time_but_not_guest_code() {
        let mut s = sys_with_time(TimeConfig {
            fps: 1000,
            ..TimeConfig::default()
        });
        put_code(&mut s, &[0x40, 0x40, 0x40, 0x40]); // inc ax ×4 — маркер
        s.cpu.registers.set_ax(0);
        s.suspend_for_key(0x16);
        assert!(s.cpu.is_idle(), "ожидание — настоящий idle-HLT");
        let before = s.machine.cycles();
        s.step_frame(None);
        assert_eq!(
            s.cpu.registers.ax(),
            0,
            "гость не должен убегать за INT 16h"
        );
        assert!(
            s.machine.cycles() - before >= s.frame_cycles,
            "время обязано идти"
        );
        assert!(s.suspended.is_some(), "клавиши нет — ожидание продолжается");
        assert!(s.cpu.is_idle(), "тик таймера не отменяет ожидание");
    }

    /// Q219=B: IRQ0 во время ожидания доходит до BDA и не будит гостя.
    #[test]
    fn key_wait_services_irq0_without_waking() {
        let mut s = sys();
        put_code(&mut s, &[0x40, 0x40, 0x40, 0x40]);
        s.cpu.registers.set_ax(0);
        s.suspend_for_key(0x16);
        s.machine.add_cycles(3_600_000); // почти период PIT
        assert_eq!(bda_ticks(&s), 0);
        s.step_frame(None);
        assert!(
            bda_ticks(&s) > 0,
            "IRQ0 → PIC → int08 → BDA во время ожидания"
        );
        assert_eq!(s.cpu.registers.ax(), 0);
        assert!(s.suspended.is_some());
        assert!(s.cpu.is_idle());
    }

    /// Б309: guest-hooked IRQ отложен до пробуждения, запрос не потерян.
    #[test]
    fn key_wait_defers_guest_hooked_irq0() {
        let mut s = sys_with_time(TimeConfig {
            fps: 1000,
            ..TimeConfig::default()
        });
        put_code(&mut s, &[0x40, 0x40, 0x40, 0x40]);
        s.cpu.registers.set_ax(0);
        // гость перехватил INT 08h → вектор больше не нативный
        s.machine.write_mem_u16(0x08 * 4, 0x0000);
        s.machine.write_mem_u16(0x08 * 4 + 2, 0x2000);
        s.suspend_for_key(0x16);
        s.machine.add_cycles(3_600_000);
        s.step_frame(None);
        assert_eq!(s.cpu.registers.ax(), 0, "guest-обработчик не должен бежать");
        assert_eq!(
            bda_ticks(&s),
            0,
            "нативный тик не вызывается — вектор перехвачен"
        );
        assert_ne!(
            s.machine.pic.master_irr() & 1,
            0,
            "запрос обязан остаться в IRR до пробуждения"
        );
        assert!(s.suspended.is_some());
    }

    /// Б309: цепочка 1Ch не должна запускать guest-обработчик при парковке.
    #[test]
    fn key_wait_does_not_chain_guest_1c() {
        let mut s = sys_with_time(TimeConfig {
            fps: 1000,
            ..TimeConfig::default()
        });
        put_code(&mut s, &[0x40, 0x40, 0x40, 0x40]);
        s.cpu.registers.set_ax(0);
        // 08h остаётся нативным, 1Ch перехвачен гостем (IVT[1C] @ 0x70).
        s.machine.write_mem_u16(0x1C * 4, 0x0000);
        s.machine.write_mem_u16(0x1C * 4 + 2, 0x2000);
        s.suspend_for_key(0x16);
        let sp = s.cpu.registers.sp();
        s.machine.add_cycles(3_600_000);
        s.step_frame(None);
        assert!(bda_ticks(&s) > 0, "нативный тик 08h обязан пройти");
        assert_eq!(
            s.cpu.registers.cs(),
            0x1000,
            "guest-обработчик 1Ch не должен бежать"
        );
        assert_eq!(
            s.cpu.registers.sp(),
            sp,
            "кадр 1Ch не должен ложиться на стек"
        );
        assert_eq!(s.cpu.registers.ax(), 0);
        assert!(s.suspended.is_some());
    }
}

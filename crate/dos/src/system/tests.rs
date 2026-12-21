// Ver: 23 File: crate/dos/src/system/tests.rs

use bus::{Cpu, Machine};
use x86::flags;
use x86::model::CpuModel;

use crate::ivt;

use super::construct::frame_budget_cycles;
use super::*;

fn sys() -> DosSystem {
    sys_with_time(TimeConfig::default())
}

fn sys_with_time(time: TimeConfig) -> DosSystem {
    let mut machine = Motherboard::new(
        crate::consts::DOS_MEMORY_SIZE,
        CpuModel::default().cpu_hz_nz(),
    );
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
        crate::ivt::is_native(0x08) && crate::ivt::is_default(&s.machine, 0x08),
        "предусловие: INT 08h нативный и IVT указывает на наш трамплин"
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
    s.machine.add_cycles(8_000_000);
    for _ in 0..8 {
        s.step();
        if bda_ticks(&s) > 0 {
            break;
        }
    }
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
        if bda_ticks(&s) > 0 && s.cpu.registers.cs() == 0x1000 {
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

/// INT n кладёт настоящий кадр, IRET его снимает: SP и IP восстановлены.
#[test]
fn int21_pushes_real_frame_and_iret_returns() {
    let mut s = sys();
    // mov ah,1Ah ; mov dx,0200h ; int 21h ; nop
    put_code(&mut s, &[0xB4, 0x1A, 0xBA, 0x00, 0x02, 0xCD, 0x21, 0x90]);
    let sp = s.cpu.registers.sp();
    for _ in 0..16 {
        s.step();
        if s.cpu.registers.cs() == 0x1000 && s.cpu.registers.ip() == 7 { break; }
    }
    assert_eq!(s.cpu.registers.cs(), 0x1000);
    assert_eq!(s.cpu.registers.ip(), 7, "IRET вернул за INT 21h");
    assert_eq!(s.cpu.registers.sp(), sp, "кадр снят полностью");
    assert_eq!(s.dta_offset, 0x0200, "сервис реально исполнился");
    assert!(!s.cpu.is_stopped());
}

/// Q235=B: CF доходит через IRET (патч образа), IF восстановлен из кадра.
#[test]
fn service_carry_survives_iret_and_if_restored() {
    let mut s = sys();
    // mov ah,3Dh ; mov al,0 ; mov dx,0200h ; int 21h ; nop
    put_code(&mut s, &[0xB4, 0x3D, 0xB0, 0x00, 0xBA, 0x00, 0x02, 0xCD, 0x21, 0x90]);
    s.cpu.registers.set_ds(0x1000);
    for (i, b) in b"C:\\NOPE.TXT\0".iter().enumerate() {
        s.write_phys_u8(0x10200 + i as u32, *b); // DS=1000, DX=0200
    }
    let sp = s.cpu.registers.sp();
    for _ in 0..16 {
        s.step();
        if s.cpu.registers.cs() == 0x1000 && s.cpu.registers.ip() == 9 { break; }
    }
    assert!(flags::test_cf(s.cpu.registers.flags()), "открытие несуществующего → CF=1");
    assert!(flags::test_if(s.cpu.registers.flags()), "IF вызывающего восстановлен");
    assert_eq!(s.cpu.registers.sp(), sp);
}

/// Идиом цепочки pushf + call far [old_vector] даёт тот же результат.
#[test]
fn pushf_call_far_old_vector_runs_service() {
    let mut s = sys();
    // pushf ; call far [0200h] ; nop
    put_code(&mut s, &[0x9C, 0xFF, 0x1E, 0x00, 0x02, 0x90]);
    s.cpu.registers.set_ds(0x1000);
    s.write_phys_u16(0x10200, ivt::stub_ip(0x21));
    s.write_phys_u16(0x10202, ivt::BIOS_SEG);
    s.cpu.registers.set_ah(0x1A);
    s.cpu.registers.set_dx(0x0300);
    let sp = s.cpu.registers.sp();
    for _ in 0..16 {
        s.step();
        if s.cpu.registers.cs() == 0x1000 && s.cpu.registers.ip() == 5 { break; }
    }
    assert_eq!(s.cpu.registers.ip(), 5);
    assert_eq!(s.cpu.registers.sp(), sp, "pushf+call far снят IRET-ом");
    assert_eq!(s.dta_offset, 0x0300, "сервис вызван и по far-call пути");
}

/// Б313: цепочка 1Ch — инструкция CD 1C, тик ровно один.
#[test]
fn int08_chains_guest_1c_via_real_instruction() {
    let mut s = sys();
    spin_loop(&mut s);
    s.cpu.registers.set_ax(0);
    s.machine.write_mem_u16(0x1C * 4, 0x0000);
    s.machine.write_mem_u16(0x1C * 4 + 2, 0x2000);
    s.write_phys_u8(0x20000, 0x40); // inc ax
    s.write_phys_u8(0x20001, 0xCF); // iret
    s.machine.add_cycles(3_600_000);
    for _ in 0..50_000 {
        s.step();
        if s.cpu.registers.ax() == 1 { break; }
    }
    assert_eq!(s.cpu.registers.ax(), 1, "guest-обработчик 1Ch исполнен");
    assert_eq!(bda_ticks(&s), 1, "тик ровно один, не двойной");
}

/// Q234=B: ожидание — реальный idle внутри стаба, завершение по клавише.
#[test]
fn int16_waits_in_stub_and_completes_on_key() {
    let mut s = sys();
    put_code(&mut s, &[0xB4, 0x00, 0xCD, 0x16, 0x90]); // mov ah,0 ; int 16h ; nop
    let sp = s.cpu.registers.sp();
    for _ in 0..8 {
        s.step();
        if s.cpu.is_idle() { break; }
    }
    assert!(s.cpu.is_idle(), "HLT из стаба, а не из сервиса");
    assert!(s.suspended.is_some());
    assert_eq!(s.cpu.registers.cs(), ivt::BIOS_SEG);
    assert_eq!(s.cpu.registers.ip(), ivt::stub_ip(0x16) + 2, "IP за HLT");
    assert!(flags::test_if(s.cpu.registers.flags()), "STI из стаба разрешил IRQ");
    s.machine.keyboard.push_key(0x1E, b'a');
    s.machine.add_cycles(4_000_000); // форсируем IRQ0 → wake
    for _ in 0..200 {
        s.step();
        if s.cpu.registers.cs() == 0x1000 { break; }
    }
    assert_eq!(s.cpu.registers.ax(), 0x1E61, "сканкод+ASCII");
    assert_eq!(s.cpu.registers.ip(), 4);
    assert_eq!(s.cpu.registers.sp(), sp);
    assert!(s.suspended.is_none());
}

/// Q232=B: неперехваченное исключение → отчёт, а не тихий IRET.
#[test]
fn unhandled_exception_reports_not_silent_iret() {
    let mut s = sys();
    put_code(&mut s, &[0xF6, 0xF3]); // div bl, BL=0
    s.cpu.registers.set_ax(1);
    s.cpu.registers.set_bl(0);
    s.step();
    assert!(s.cpu.is_stopped());
    assert_eq!(
        s.cpu.stop.as_ref().unwrap().kind,
        emu_diag::StopKind::ExceptionUnhandled
    );
}

/// Q236=A: перехваченный вектор — настоящий переход к гостю.
#[test]
fn hooked_exception_jumps_to_guest_handler() {
    let mut s = sys();
    put_code(&mut s, &[0xF6, 0xF3]);
    s.cpu.registers.set_ax(1);
    s.cpu.registers.set_bl(0);
    s.machine.write_mem_u16(0x0000, 0x0000);
    s.machine.write_mem_u16(0x0002, 0x2000);
    s.write_phys_u8(0x20000, 0xCF);
    let sp = s.cpu.registers.sp();
    s.step();
    assert!(!s.cpu.is_stopped(), "гость имеет право перехватить");
    assert_eq!(s.cpu.registers.cs(), 0x2000);
    assert_eq!(s.cpu.registers.sp(), sp.wrapping_sub(6));
}

// Ver: 3 File: ./crate/x86/src/stop.rs

//! Единая точка построения отчёта и фатальной остановки (Q8=C).
//! Заменяет четыре прежних дубля halt-логики.

use crate::cpu::X86Cpu;
use crate::modrm::ModRm;
use emu_diag::{FpuRegSnap, FpuSnap, ModRmSnap, PrefixSnap, RegsSnap, StopKind, StopReport};

fn regs_snap(cpu: &X86Cpu) -> RegsSnap {
    let r = &cpu.registers;
    RegsSnap {
        eax: r.eax(), ebx: r.ebx(), ecx: r.ecx(), edx: r.edx(),
        esi: r.esi(), edi: r.edi(), ebp: r.ebp(), esp: r.esp(), eip: r.eip(),
        cs: r.cs(), ds: r.ds(), es: r.es(), ss: r.ss(), fs: r.fs(), gs: r.gs(),
        eflags: r.eflags(),
    }
}

fn prefix_snap(cpu: &X86Cpu) -> PrefixSnap {
    PrefixSnap {
        operand32: cpu.prefixes.has_operand_size,
        address32: cpu.prefixes.has_address_size,
        lock: cpu.prefixes.has_lock,
        rep: cpu.prefixes.rep_type,
        segment: cpu.prefixes.segment_override,
    }
}

fn fpu_snap(cpu: &X86Cpu) -> FpuSnap {
    let f = &cpu.fpu;
    let mut st = [FpuRegSnap::default(); 3];
    for (i, slot) in st.iter_mut().enumerate() {
        let v = f.st(i);
        *slot = FpuRegSnap { sign_exp: v.sign_exp, mant: v.mant };
    }
    FpuSnap { control: f.control, status: f.status, tags: f.tag_word(), top: f.top() as u8, st }
}

/// Собрать отчёт с полным контекстом CPU. Другие слои дополняют своими полями.
pub fn build(cpu: &X86Cpu, kind: StopKind, detail: impl Into<String>) -> StopReport {
    let mut r = StopReport::new(kind, detail, cpu.instruction_start_cs, cpu.instruction_start_ip);
    r.bytes = cpu.instruction_bytes.clone();
    r.prefixes = prefix_snap(cpu);
    r.regs = regs_snap(cpu);
    r.fpu = Some(fpu_snap(cpu));
    r.model = Some(cpu.model().name().to_string());
    r
}

pub fn finish(cpu: &mut X86Cpu, report: StopReport) {
    log::error!("{}", cpu.stop_format().render(&report));
    cpu.stop = Some(report);
    cpu.mark_stopped();
    let _ = cpu.tracer.flush();
}

pub fn halt(cpu: &mut X86Cpu, kind: StopKind, detail: impl Into<String>) {
    let report = build(cpu, kind, detail);
    finish(cpu, report);
}

pub fn halt_modrm(cpu: &mut X86Cpu, kind: StopKind, detail: impl Into<String>, modrm: &ModRm) {
    let mut report = build(cpu, kind, detail);
    report.modrm = Some(ModRmSnap {
        byte: (modrm.mod_field << 6) | (modrm.reg_field << 3) | modrm.rm_field,
        mod_: modrm.mod_field,
        reg: modrm.reg_field,
        rm: modrm.rm_field,
    });
    finish(cpu, report);
}

#[cfg(test)]
mod tests {
    use super::*;
    use emu_diag::StopFormat;

    /// Отчёт обязан показывать модель CPU (поле model было всегда None).
    #[test]
    fn build_fills_cpu_model() {
        let mut cpu = X86Cpu::new();
        cpu.set_model(crate::model::CpuModel::I80386);
        let r = build(&cpu, StopKind::Opcode, "test");
        assert_eq!(r.model.as_deref(), Some("i80386"));
    }

    #[test]
    fn stop_format_defaults_to_text_and_is_settable() {
        let mut cpu = X86Cpu::new();
        assert_eq!(cpu.stop_format(), StopFormat::Text);
        cpu.set_stop_format(StopFormat::Json);
        assert_eq!(cpu.stop_format(), StopFormat::Json);
    }

    /// Ровно то выражение, которое использует finish().
    #[test]
    fn stop_format_selects_rendering() {
        let mut cpu = X86Cpu::new();
        let r = build(&cpu, StopKind::Opcode0F, "0F AFh");
        assert!(cpu.stop_format().render(&r).starts_with("=== STOP:"));
        cpu.set_stop_format(StopFormat::Json);
        assert!(cpu.stop_format().render(&r).starts_with('{'));
    }
}
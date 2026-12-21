// Ver: 4 File: crate/x86/src/fpu/esc/d8.rs

use crate::cpu::X86Cpu;
use crate::fpu::{arith, convert};
use crate::modrm::ModRm;
use bus::Machine;

pub(super) fn dispatch_d8(cpu: &mut X86Cpu, machine: &mut dyn Machine, modrm: &ModRm, addr: Option<u32>) {
    let rm = cpu.fpu.rounding_mode();

    if modrm.is_register_mode() {
        let i = modrm.rm_field as usize;
        if !cpu.fpu.check_st(i) {
            return;
        }

        let st0 = cpu.fpu.st(0);
        let sti = cpu.fpu.st(i);

        let (result, flags) = match modrm.reg_field {
            0 => arith::add(st0, sti, rm),
            1 => arith::mul(st0, sti, rm),
            2 => {
                let (cmp_result, cmp_flags) = arith::cmp(st0, sti);
                cpu.fpu.set_cc_from_cmp(cmp_result);
                cpu.fpu.raise(cmp_flags);
                return;
            }
            3 => {
                let (cmp_result, cmp_flags) = arith::cmp(st0, sti);
                cpu.fpu.set_cc_from_cmp(cmp_result);
                cpu.fpu.raise(cmp_flags);
                let _ = cpu.fpu.pop();
                return;
            }
            4 => arith::sub(st0, sti, rm),
            5 => arith::sub(sti, st0, rm),
            6 => arith::div(st0, sti, rm),
            7 => arith::div(sti, st0, rm),
            _ => unreachable!(),
        };

        cpu.fpu.set_st(0, result);
        cpu.fpu.raise(flags);
    } else {
        let addr = addr.expect("Memory form must have address");
        let m32_bits = machine.read_mem_u32(addr);
        let m32 = convert::from_f32_bits(m32_bits);

        let st0 = cpu.fpu.st(0);

        let (result, flags) = match modrm.reg_field {
            0 => arith::add(st0, m32, rm),
            1 => arith::mul(st0, m32, rm),
            2 => {
                let (cmp_result, cmp_flags) = arith::cmp(st0, m32);
                cpu.fpu.set_cc_from_cmp(cmp_result);
                cpu.fpu.raise(cmp_flags);
                return;
            }
            3 => {
                let (cmp_result, cmp_flags) = arith::cmp(st0, m32);
                cpu.fpu.set_cc_from_cmp(cmp_result);
                cpu.fpu.raise(cmp_flags);
                let _ = cpu.fpu.pop();
                return;
            }
            4 => arith::sub(st0, m32, rm),
            5 => arith::sub(m32, st0, rm),
            6 => arith::div(st0, m32, rm),
            7 => arith::div(m32, st0, rm),
            _ => unreachable!(),
        };

        cpu.fpu.set_st(0, result);
        cpu.fpu.raise(flags);
    }
}

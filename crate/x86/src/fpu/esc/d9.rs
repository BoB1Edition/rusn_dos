// Ver: 4 File: crate/x86/src/fpu/esc/d9.rs

use crate::cpu::X86Cpu;
use crate::fpu::{F80, arith, control, convert};
use crate::modrm::ModRm;
use bus::Machine;

use super::not_impl;

pub(super) fn dispatch_d9(cpu: &mut X86Cpu, machine: &mut dyn Machine, modrm: &ModRm, addr: Option<u32>) {
    if modrm.is_register_mode() {
        dispatch_d9_reg(cpu, modrm);
    } else {
        dispatch_d9_mem(cpu, machine, modrm, addr);
    }
}

fn dispatch_d9_mem(cpu: &mut X86Cpu, machine: &mut dyn Machine, modrm: &ModRm, addr: Option<u32>) {
    let addr = addr.expect("D9 memory form must have address");
    match modrm.reg_field {
        0 => {
            let bits = machine.read_mem_u32(addr);
            let val = convert::from_f32_bits(bits);
            let _ = cpu.fpu.push(val);
        }
        2 => {
            if !cpu.fpu.check_st(0) {
                return;
            }
            let st0 = cpu.fpu.st(0);
            let (bits, flags) = convert::to_f32_bits(st0, cpu.fpu.rounding_mode());
            machine.write_mem_u32(addr, bits);
            cpu.fpu.raise(flags);
        }
        3 => {
            if !cpu.fpu.check_st(0) {
                return;
            }
            let st0 = cpu.fpu.st(0);
            let (bits, flags) = convert::to_f32_bits(st0, cpu.fpu.rounding_mode());
            machine.write_mem_u32(addr, bits);
            cpu.fpu.raise(flags);
            let _ = cpu.fpu.pop();
        }
        5 => control::fldcw(cpu, machine, addr),
        7 => control::fnstcw(cpu, machine, addr),
        _ => not_impl(cpu, 0xD9, modrm),
    }
}

fn dispatch_d9_reg(cpu: &mut X86Cpu, modrm: &ModRm) {
    match modrm.reg_field {
        0 => {
            let i = modrm.rm_field as usize;
            if !cpu.fpu.check_st(i) {
                return;
            }
            let val = cpu.fpu.st(i);
            let _ = cpu.fpu.push(val);
        }
        1 => {
            let i = modrm.rm_field as usize;
            if !cpu.fpu.check_st(0) || !cpu.fpu.check_st(i) {
                return;
            }
            let st0 = cpu.fpu.st(0);
            let sti = cpu.fpu.st(i);
            cpu.fpu.set_st(0, sti);
            cpu.fpu.set_st(i, st0);
        }
        2 => {
            if modrm.rm_field != 0 {
                not_impl(cpu, 0xD9, modrm);
            }
        }
        _ => dispatch_d9_unary(cpu, modrm),
    }
}

fn dispatch_d9_unary(cpu: &mut X86Cpu, modrm: &ModRm) {
    let op = (modrm.reg_field << 3) | modrm.rm_field;
    match op {
        0x20 => {
            if !cpu.fpu.check_st(0) {
                return;
            }
            let result = arith::neg(cpu.fpu.st(0));
            cpu.fpu.set_st(0, result);
        }
        0x21 => {
            if !cpu.fpu.check_st(0) {
                return;
            }
            let st0 = cpu.fpu.st(0);
            let result = F80::from_parts(false, st0.biased_exp(), st0.mant);
            cpu.fpu.set_st(0, result);
        }
        0x24 => {
            if !cpu.fpu.check_st(0) {
                return;
            }
            let (cmp_result, cmp_flags) = arith::ftst(cpu.fpu.st(0));
            cpu.fpu.set_cc_from_cmp(cmp_result);
            cpu.fpu.raise(cmp_flags);
        }
        0x25 => {
            if cpu.fpu.st_tag(0) == crate::fpu::state::Tag::Empty {
                cpu.fpu.set_cc(true, false, false, true); // Empty: C3=1, C2=0, C0=1, C1=0
                return;
            }
            let st0 = cpu.fpu.st(0);
            let (c3, c2, c0) = match st0.classify() {
                crate::fpu::f80::F80Class::Unnormal
                | crate::fpu::f80::F80Class::PseudoInfinity
                | crate::fpu::f80::F80Class::PseudoNaN => (false, false, false),
                crate::fpu::f80::F80Class::QNaN | crate::fpu::f80::F80Class::SNaN => {
                    (false, false, true)
                }
                crate::fpu::f80::F80Class::Normal => (false, true, false),
                crate::fpu::f80::F80Class::Infinity => (false, true, true),
                crate::fpu::f80::F80Class::Zero => (true, false, false),
                crate::fpu::f80::F80Class::Subnormal | crate::fpu::f80::F80Class::Denormal => {
                    (true, true, false)
                }
            };
            cpu.fpu.set_cc(c3, c2, st0.sign(), c0);
        }
        0x28 => {
            let _ = cpu.fpu.push(F80::one(false));
        }
        0x29 => {
            let _ = cpu.fpu.push(F80::log2_10());
        }
        0x2A => {
            let _ = cpu.fpu.push(F80::log2_e());
        }
        0x2B => {
            let _ = cpu.fpu.push(F80::pi());
        }
        0x2C => {
            let _ = cpu.fpu.push(F80::log10_2());
        }
        0x2D => {
            let _ = cpu.fpu.push(F80::ln2());
        }
        0x2E => {
            let _ = cpu.fpu.push(F80::zero(false));
        }
        0x3A => {
            if !cpu.fpu.check_st(0) {
                return;
            }
            let (result, flags) = arith::sqrt(cpu.fpu.st(0), cpu.fpu.rounding_mode());
            cpu.fpu.set_st(0, result);
            cpu.fpu.raise(flags);
        }
        0x3C => {
            if !cpu.fpu.check_st(0) {
                return;
            }
            let (result, flags) = arith::round_to_integer(cpu.fpu.st(0), cpu.fpu.rounding_mode());
            cpu.fpu.set_st(0, result);
            cpu.fpu.raise(flags);
        }
        _ => not_impl(cpu, 0xD9, modrm),
    }
}

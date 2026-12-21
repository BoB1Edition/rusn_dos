// Ver: 4 File: crate/x86/src/fpu/esc/dd.rs

use crate::cpu::X86Cpu;
use crate::fpu::{arith, convert};
use crate::modrm::ModRm;
use bus::Machine;

use super::not_impl;

pub(super) fn dispatch_dd(cpu: &mut X86Cpu, machine: &mut dyn Machine, modrm: &ModRm, addr: Option<u32>) {
    if modrm.is_register_mode() {
        let i = modrm.rm_field as usize;

        match modrm.reg_field {
            0 => {
                let phys = cpu.fpu.phys(i);
                cpu.fpu.set_tag(phys, crate::fpu::state::Tag::Empty);
            }

            2 => {
                if !cpu.fpu.check_st(0) {
                    return;
                }

                let st0 = cpu.fpu.st(0);
                cpu.fpu.set_st(i, st0);
            }

            3 => {
                if !cpu.fpu.check_st(0) {
                    return;
                }

                let st0 = cpu.fpu.st(0);
                cpu.fpu.set_st(i, st0);
                let _ = cpu.fpu.pop();
            }

            4 => {
                if !cpu.fpu.check_st(0) || !cpu.fpu.check_st(i) {
                    return;
                }

                let st0 = cpu.fpu.st(0);
                let sti = cpu.fpu.st(i);
                let (cmp_result, cmp_flags) = arith::cmp(st0, sti);
                cpu.fpu.set_cc_from_cmp(cmp_result);
                cpu.fpu.raise(cmp_flags);
            }

            5 => {
                if !cpu.fpu.check_st(0) || !cpu.fpu.check_st(i) {
                    return;
                }

                let st0 = cpu.fpu.st(0);
                let sti = cpu.fpu.st(i);
                let (cmp_result, cmp_flags) = arith::cmp(st0, sti);
                cpu.fpu.set_cc_from_cmp(cmp_result);
                cpu.fpu.raise(cmp_flags);
                let _ = cpu.fpu.pop();
            }

            _ => {
                not_impl(cpu, 0xDD, modrm);
            }
        }
    } else {
        let addr = addr.expect("Memory form must have address");

        match modrm.reg_field {
            0 => {
                let lo = machine.read_mem_u32(addr);
                let hi = machine.read_mem_u32(addr.wrapping_add(4));
                let bits = (lo as u64) | ((hi as u64) << 32);
                let val = convert::from_f64_bits(bits);
                let _ = cpu.fpu.push(val);
            }

            2 => {
                if !cpu.fpu.check_st(0) {
                    return;
                }

                let st0 = cpu.fpu.st(0);
                let (bits, flags) = convert::to_f64_bits(st0, cpu.fpu.rounding_mode());

                machine.write_mem_u32(addr, bits as u32);
                machine.write_mem_u32(addr.wrapping_add(4), (bits >> 32) as u32);

                cpu.fpu.raise(flags);
            }

            3 => {
                if !cpu.fpu.check_st(0) {
                    return;
                }

                let st0 = cpu.fpu.st(0);
                let (bits, flags) = convert::to_f64_bits(st0, cpu.fpu.rounding_mode());

                machine.write_mem_u32(addr, bits as u32);
                machine.write_mem_u32(addr.wrapping_add(4), (bits >> 32) as u32);

                cpu.fpu.raise(flags);
                let _ = cpu.fpu.pop();
            }

            7 => {
                machine.write_mem_u16(addr, cpu.fpu.status);
            }

            _ => {
                not_impl(cpu, 0xDD, modrm);
            }
        }
    }
}

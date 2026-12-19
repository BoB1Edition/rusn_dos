// Ver: 4 File: crate/x86/src/fpu/esc/misc.rs

use crate::cpu::X86Cpu;
use crate::fpu::control;
use crate::modrm::ModRm;
use bus::Machine;

use super::not_impl;

pub(super) fn dispatch_da(cpu: &mut X86Cpu, _machine: &mut dyn Machine, modrm: &ModRm, _addr: Option<u32>) {
    not_impl(cpu, 0xDA, modrm);
}

pub(super) fn dispatch_db(cpu: &mut X86Cpu, _machine: &mut dyn Machine, modrm: &ModRm, _addr: Option<u32>) {
    match modrm.reg_field {
        4 => {
            if modrm.is_register_mode() && modrm.rm_field == 3 {
                control::fninit(cpu);
            } else {
                not_impl(cpu, 0xDB, modrm);
            }
        }
        _ => not_impl(cpu, 0xDB, modrm),
    }
}

pub(super) fn dispatch_de(cpu: &mut X86Cpu, _machine: &mut dyn Machine, modrm: &ModRm, _addr: Option<u32>) {
    not_impl(cpu, 0xDE, modrm);
}

pub(super) fn dispatch_df(cpu: &mut X86Cpu, _machine: &mut dyn Machine, modrm: &ModRm, _addr: Option<u32>) {
    match modrm.reg_field {
        4 => {
            if modrm.is_register_mode() && modrm.rm_field == 0 {
                control::fnstsw_ax(cpu);
            } else {
                not_impl(cpu, 0xDF, modrm);
            }
        }
        _ => not_impl(cpu, 0xDF, modrm),
    }
}

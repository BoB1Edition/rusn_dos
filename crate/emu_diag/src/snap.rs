// Ver: 1 File: crate/emu_diag/src/snap.rs
//! Снимки состояния CPU/DOS/порта для отчёта об остановке.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct RegsSnap {
    pub eax: u32,
    pub ebx: u32,
    pub ecx: u32,
    pub edx: u32,
    pub esi: u32,
    pub edi: u32,
    pub ebp: u32,
    pub esp: u32,
    pub eip: u32,
    pub cs: u16,
    pub ds: u16,
    pub es: u16,
    pub ss: u16,
    pub fs: u16,
    pub gs: u16,
    pub eflags: u32,
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct PrefixSnap {
    pub operand32: bool,
    pub address32: bool,
    pub lock: bool,
    pub rep: Option<u8>,
    pub segment: Option<u16>,
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct ModRmSnap {
    pub byte: u8,
    #[serde(rename = "mod")]
    pub mod_: u8,
    pub reg: u8,
    pub rm: u8,
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct FpuRegSnap {
    pub sign_exp: u16,
    pub mant: u64,
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct FpuSnap {
    pub control: u16,
    pub status: u16,
    pub tags: u16,
    pub top: u8,
    pub st: [FpuRegSnap; 3],
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct PortSnap {
    pub port: u16,
    pub value: u8,
    pub write: bool,
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct DosSnap {
    pub ah: u8,
    pub al: u8,
    pub psp: u16,
    pub exit_code: u8,
}

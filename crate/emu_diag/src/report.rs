// Ver: 1 File: crate/emu_diag/src/report.rs
//! Отчёт об остановке: все слои кладут сюда снимки перед halt.

use std::fmt;

use serde::{Deserialize, Serialize};

use super::{DosSnap, FpuSnap, ModRmSnap, PortSnap, PrefixSnap, RegsSnap, StopKind};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StopReport {
    pub kind: StopKind,
    pub detail: String,
    /// Адрес НАЧАЛА инструкции (с префиксами), а не текущего IP.
    pub cs: u16,
    pub ip: u32,
    pub bytes: Vec<u8>,
    pub prefixes: PrefixSnap,
    pub modrm: Option<ModRmSnap>,
    pub regs: RegsSnap,
    pub fpu: Option<FpuSnap>,
    pub port: Option<PortSnap>,
    pub dos: Option<DosSnap>,
    pub model: Option<String>,
}

impl StopReport {
    pub fn new(kind: StopKind, detail: impl Into<String>, cs: u16, ip: u32) -> Self {
        Self {
            kind,
            detail: detail.into(),
            cs,
            ip,
            bytes: Vec::new(),
            prefixes: PrefixSnap::default(),
            modrm: None,
            regs: RegsSnap::default(),
            fpu: None,
            port: None,
            dos: None,
            model: None,
        }
    }

    pub fn bytes_hex(&self) -> String {
        let mut s = String::with_capacity(self.bytes.len() * 3);
        for (i, b) in self.bytes.iter().enumerate() {
            if i > 0 {
                s.push(' ');
            }
            s.push_str(&format!("{b:02X}"));
        }
        s
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self)
            .unwrap_or_else(|e| format!("{{\"error\":\"serialize failed: {e}\"}}"))
    }

    pub fn to_text(&self) -> String {
        let mut s = String::new();
        s.push_str(&format!("=== STOP: {} ===\n", self.kind.title()));
        s.push_str(&format!("Reason : {}\n", self.detail));
        s.push_str(&format!("CS:IP  : {:04X}:{:08X}\n", self.cs, self.ip));
        s.push_str(&format!("Bytes  : {}\n", self.bytes_hex()));
        if let Some(m) = &self.model {
            s.push_str(&format!("Model  : {m}\n"));
        }
        let p = &self.prefixes;
        s.push_str(&format!(
            "Prefix : 66={} 67={} lock={} rep={} seg={}\n",
            p.operand32,
            p.address32,
            p.lock,
            p.rep
                .map(|v| format!("{v:02X}"))
                .unwrap_or_else(|| "-".into()),
            p.segment
                .map(|v| format!("{v:04X}"))
                .unwrap_or_else(|| "-".into()),
        ));
        if let Some(m) = self.modrm {
            s.push_str(&format!(
                "ModRM  : {:02X} (mod={} reg={} rm={})\n",
                m.byte, m.mod_, m.reg, m.rm
            ));
        }
        let r = &self.regs;
        s.push_str(&format!(
            "EAX={:08X} EBX={:08X} ECX={:08X} EDX={:08X}\n",
            r.eax, r.ebx, r.ecx, r.edx
        ));
        s.push_str(&format!(
            "ESI={:08X} EDI={:08X} EBP={:08X} ESP={:08X}\n",
            r.esi, r.edi, r.ebp, r.esp
        ));
        s.push_str(&format!(
            "CS={:04X} DS={:04X} ES={:04X} SS={:04X} FS={:04X} GS={:04X} EFL={:08X}\n",
            r.cs, r.ds, r.es, r.ss, r.fs, r.gs, r.eflags
        ));
        if let Some(f) = self.fpu {
            s.push_str(&format!(
                "FPU    : CW={:04X} SW={:04X} TW={:04X} TOP={}\n",
                f.control, f.status, f.tags, f.top
            ));
            for (i, v) in f.st.iter().enumerate() {
                s.push_str(&format!("  ST({i}) = {:04X}:{:016X}\n", v.sign_exp, v.mant));
            }
        }
        if let Some(p) = self.port {
            s.push_str(&format!(
                "Port   : {:04X}h {} value={:02X}\n",
                p.port,
                if p.write { "OUT" } else { "IN" },
                p.value
            ));
        }
        if let Some(d) = self.dos {
            s.push_str(&format!(
                "DOS    : AH={:02X} AL={:02X} PSP={:04X} exit={}\n",
                d.ah, d.al, d.psp, d.exit_code
            ));
        }
        s.push_str("===========================");
        s
    }
}

impl fmt::Display for StopReport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_text())
    }
}

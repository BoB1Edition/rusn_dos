// Ver: 3 File: ./crate/emu_diag/src/lib.rs

//! Диагностика эмулятора: единый отчёт об остановке и форматы трассы.
//! Лист-крейт: не знает про CPU/шину/DOS, хранит только простые данные.
//! Контекст заполняет тот слой, который им владеет (x86 → регистры/FPU,
//! dos → PSP/AH, bus → порт).

use serde::{Deserialize, Serialize};
use std::fmt;
use std::str::FromStr;

// ============================================================
// Причина остановки (Q8=C: halt — сигнал о нашем пробеле)
// ============================================================

pub const EXIT_EMULATOR_STOP: u8 = 70;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StopKind {
    /// Однобайтовый опкод не реализован.
    Opcode,
    /// Двухбайтовый 0F xx не реализован.
    Opcode0F,
    /// x87 ESC-группа не реализована.
    FpuEsc,
    /// Вектор без нативного обработчика.
    Interrupt,
    /// Порт из класса Planned/Unknown (T0.6).
    Port,
    /// MMIO вне описанной карты (T0.6).
    Mmio,
    /// Опкод новее выбранной модели CPU (T2.0).
    ModelGate,
    /// Исключение при незаполненном векторе IVT (T0.3).
    ExceptionUnhandled,
    /// HLT при IF=0 — проснуться некому (T0.2).
    HaltedIfClear,
    /// Кодировка, определённая как #UD, но fault-инфраструктуры ещё нет.
    InvalidEncoding,
}

impl StopKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Opcode => "opcode",
            Self::Opcode0F => "opcode_0f",
            Self::FpuEsc => "fpu_esc",
            Self::Interrupt => "interrupt",
            Self::Port => "port",
            Self::Mmio => "mmio",
            Self::ModelGate => "model_gate",
            Self::ExceptionUnhandled => "exception_unhandled",
            Self::HaltedIfClear => "halted_if_clear",
            Self::InvalidEncoding => "invalid_encoding",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::Opcode => "OPCODE NOT IMPLEMENTED",
            Self::Opcode0F => "0F OPCODE NOT IMPLEMENTED",
            Self::FpuEsc => "x87 INSTRUCTION NOT IMPLEMENTED",
            Self::Interrupt => "INTERRUPT HAS NO HANDLER",
            Self::Port => "I/O PORT NOT IMPLEMENTED",
            Self::Mmio => "MMIO NOT MAPPED",
            Self::ModelGate => "OPCODE NOT AVAILABLE ON THIS CPU MODEL",
            Self::ExceptionUnhandled => "EXCEPTION WITH EMPTY IVT VECTOR",
            Self::HaltedIfClear => "HLT WITH IF=0",
            Self::InvalidEncoding => "INVALID INSTRUCTION ENCODING (#UD)",
        }
    }
}

// ============================================================
// Снимки состояния
// ============================================================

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

// ============================================================
// Отчёт
// ============================================================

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

// ============================================================
// Форматы (Q43/Q59)
// ============================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TraceFormat {
    /// Текущий исторический вид: `0x1000:0x0100: CD 21`.
    #[default]
    Default,
    /// Layout LOGCPU DOSBox-X (cpuLogType=1). Полная реализация — T2.4.
    DosBox,
    /// Машиночитаемая трасса. Пока заглушка.
    Json,
    /// Фиксированный вид: `1000:00000100  CD 21`.
    Fixed,
}

impl TraceFormat {
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "default" | "def" => Some(Self::Default),
            "dosbox" | "dosbox-x" | "dosboxx" => Some(Self::DosBox),
            "json" => Some(Self::Json),
            "fixed" | "fix" => Some(Self::Fixed),
            _ => None,
        }
    }
    /// Формат ещё не реализован → warn + fallback (не halt: это лог, а не исполнение).
    pub fn is_stub(self) -> bool {
        let result = matches!(self, Self::DosBox | Self::Json);
        result
    }
    pub fn effective(self) -> Self {
        if self.is_stub() { Self::Default } else { self }
    }
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Default => "default",
            Self::DosBox => "dosbox",
            Self::Json => "json",
            Self::Fixed => "fixed",
        }
    }
}

impl FromStr for TraceFormat {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::parse(s).ok_or_else(|| {
            let result = format!("unknown log format '{s}' (expected: default|dosbox|json|fixed)");
            result
        })
    }
}

impl fmt::Display for TraceFormat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum StopFormat {
    #[default]
    Text,
    Json,
}

impl StopFormat {
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "text" => Some(Self::Text),
            "json" => Some(Self::Json),
            _ => None,
        }
    }
    pub fn render(self, r: &StopReport) -> String {
        match self {
            Self::Text => r.to_text(),
            Self::Json => r.to_json(),
        }
    }
}

impl FromStr for StopFormat {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::parse(s).ok_or_else(|| format!("unknown stop format '{s}' (expected: text|json)"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trace_format_aliases() {
        assert_eq!(TraceFormat::parse("FIX"), Some(TraceFormat::Fixed));
        assert_eq!(TraceFormat::parse("fix"), Some(TraceFormat::Fixed));
        assert_eq!(TraceFormat::parse(" DOSBox-X "), Some(TraceFormat::DosBox));
        assert_eq!(TraceFormat::parse("nope"), None);
        assert_eq!(TraceFormat::default(), TraceFormat::Default);
    }

    #[test]
    fn stubs_fall_back_to_default() {
        assert!(TraceFormat::DosBox.is_stub());
        assert!(TraceFormat::Json.is_stub());
        assert_eq!(TraceFormat::DosBox.effective(), TraceFormat::Default);
        assert_eq!(TraceFormat::Fixed.effective(), TraceFormat::Fixed);
    }

    #[test]
    fn stop_format_parse() {
        assert_eq!(StopFormat::parse("JSON"), Some(StopFormat::Json));
        assert_eq!(StopFormat::parse("text"), Some(StopFormat::Text));
        assert_eq!(StopFormat::parse("xml"), None);
    }

    #[test]
    fn report_json_roundtrip() {
        let mut r = StopReport::new(StopKind::Opcode0F, "0F AFh", 0x1000, 0x0100);
        r.bytes = vec![0x0F, 0xAF, 0xC1];
        r.regs.eax = 0xDEAD_BEEF;
        r.modrm = Some(ModRmSnap {
            byte: 0xC1,
            mod_: 3,
            reg: 0,
            rm: 1,
        });
        let json = r.to_json();
        let back: StopReport = serde_json::from_str(&json).unwrap();
        assert_eq!(back.kind, StopKind::Opcode0F);
        assert_eq!(back.bytes, vec![0x0F, 0xAF, 0xC1]);
        assert_eq!(back.regs.eax, 0xDEAD_BEEF);
        assert_eq!(back.modrm.unwrap().mod_, 3);
        assert!(
            json.contains("\"mod\": 3"),
            "поле mod должно называться mod"
        );
    }

    #[test]
    fn report_text_has_key_fields() {
        let mut r = StopReport::new(StopKind::FpuEsc, "x87 D9h /7", 0x072F, 0x0123);
        r.bytes = vec![0xD9, 0x3E, 0x00, 0x02];
        r.fpu = Some(FpuSnap {
            control: 0x037F,
            status: 0x3800,
            tags: 0xFFFF,
            top: 7,
            st: Default::default(),
        });
        r.dos = Some(DosSnap {
            ah: 0x4B,
            al: 0,
            psp: 0x072F,
            exit_code: 0,
        });
        let t = r.to_text();
        assert!(t.contains("x87 INSTRUCTION NOT IMPLEMENTED"));
        assert!(t.contains("072F:00000123"));
        assert!(t.contains("D9 3E 00 02"));
        assert!(t.contains("CW=037F"));
        assert!(t.contains("AH=4B"));
    }
}

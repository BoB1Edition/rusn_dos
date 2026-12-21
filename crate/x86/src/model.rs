// Ver: 3 File: crate/x86/src/model.rs
//! Модель эмулируемого процессора (T0.7.3).
//! Семантика ISA принадлежит x86; имя модели в конфиге — строка (Q158=D).
//! Гейтинг опкодов по модели — T2.0, здесь только описание.
use std::num::NonZeroU32;

/// Константа частоты: ноль — ошибка КОМПИЛЯЦИИ, а не рантайма (Q188=B).
const fn hz(v: u32) -> NonZeroU32 {
    match NonZeroU32::new(v) {
        Some(v) => v,
        None => panic!("cpu_hz must be non-zero"),
    }
}

const HZ_I8086: NonZeroU32 = hz(4_770_000);
const HZ_I80186: NonZeroU32 = hz(8_000_000);
const HZ_I80286: NonZeroU32 = hz(12_000_000);
const HZ_I80386: NonZeroU32 = hz(33_000_000);
const HZ_I486DX2: NonZeroU32 = hz(66_000_000);
const HZ_PENTIUM: NonZeroU32 = hz(100_000_000);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CpuModel {
    I8086,
    I80186,
    I80286,
    I80386,
    I486Dx2,
    Pentium,
}

impl Default for CpuModel {
    fn default() -> Self {
        CpuModel::I486Dx2
    }
}

impl CpuModel {
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s.trim().to_ascii_lowercase().as_str() {
            "i8086" | "8086" => CpuModel::I8086,
            "i80186" | "80186" | "186" => CpuModel::I80186,
            "i80286" | "80286" | "286" => CpuModel::I80286,
            "i80386" | "80386" | "386" => CpuModel::I80386,
            "i486dx2" | "486dx2" | "486" => CpuModel::I486Dx2,
            "pentium" | "p5" | "586" => CpuModel::Pentium,
            _ => return None,
        })
    }

    pub fn name(self) -> &'static str {
        match self {
            CpuModel::I8086 => "i8086",
            CpuModel::I80186 => "i80186",
            CpuModel::I80286 => "i80286",
            CpuModel::I80386 => "i80386",
            CpuModel::I486Dx2 => "i486dx2",
            CpuModel::Pentium => "pentium",
        }
    }

    pub fn cpu_hz(self) -> u32 {
        self.cpu_hz_nz().get()
    }

    pub fn cpu_hz_nz(self) -> NonZeroU32 {
        match self {
            CpuModel::I8086 => HZ_I8086,
            CpuModel::I80186 => HZ_I80186,
            CpuModel::I80286 => HZ_I80286,
            CpuModel::I80386 => HZ_I80386,
            CpuModel::I486Dx2 => HZ_I486DX2,
            CpuModel::Pentium => HZ_PENTIUM,
        }
    }

    pub fn has_32bit(self) -> bool {
        let r = matches!(self, CpuModel::I80386 | CpuModel::I486Dx2 | CpuModel::Pentium);
        r
    }
    pub fn has_protected_mode(self) -> bool {
        !matches!(self, CpuModel::I8086 | CpuModel::I80186)
    }
    pub fn has_186_insns(self) -> bool {
        self != CpuModel::I8086
    }
    pub fn has_integrated_fpu(self) -> bool {
        let r = matches!(self, CpuModel::I486Dx2 | CpuModel::Pentium);
        r
    }
    /// CPUID — строго с Pentium (Q159). Поздние 486 SL не моделируем.
    pub fn has_cpuid(self) -> bool {
        self == CpuModel::Pentium
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_names_and_aliases() {
        assert_eq!(CpuModel::parse("i486dx2"), Some(CpuModel::I486Dx2));
        assert_eq!(CpuModel::parse("486"), Some(CpuModel::I486Dx2));
        assert_eq!(CpuModel::parse("  I80386 "), Some(CpuModel::I80386));
        assert_eq!(CpuModel::parse("Pentium"), Some(CpuModel::Pentium));
        assert_eq!(CpuModel::parse("z80"), None);
        assert_eq!(CpuModel::parse(""), None);
    }

    #[test]
    fn name_roundtrips() {
        for m in [
            CpuModel::I8086, CpuModel::I80186, CpuModel::I80286,
            CpuModel::I80386, CpuModel::I486Dx2, CpuModel::Pentium,
        ] {
            assert_eq!(CpuModel::parse(m.name()), Some(m));
        }
    }

    #[test]
    fn default_is_486() {
        assert_eq!(CpuModel::default(), CpuModel::I486Dx2);
    }

    #[test]
    fn frequencies_match_table() {
        assert_eq!(CpuModel::I8086.cpu_hz(), 4_770_000);
        assert_eq!(CpuModel::I486Dx2.cpu_hz(), 66_000_000);
        assert_eq!(CpuModel::Pentium.cpu_hz(), 100_000_000);
    }

    #[test]
    fn capability_boundaries() {
        assert!(!CpuModel::I80286.has_32bit());
        assert!(CpuModel::I80386.has_32bit());
        assert!(!CpuModel::I80186.has_protected_mode());
        assert!(CpuModel::I80286.has_protected_mode());
        assert!(!CpuModel::I8086.has_186_insns());
        assert!(CpuModel::I80186.has_186_insns());
        assert!(!CpuModel::I80386.has_integrated_fpu());
        assert!(CpuModel::I486Dx2.has_integrated_fpu());
        assert!(!CpuModel::I486Dx2.has_cpuid());
        assert!(CpuModel::Pentium.has_cpuid());
    }

    #[test]
    fn hz_table_is_nonzero() {
        for m in [
            CpuModel::I8086, CpuModel::I80186, CpuModel::I80286,
            CpuModel::I80386, CpuModel::I486Dx2, CpuModel::Pentium,
        ] {
            assert_eq!(m.cpu_hz_nz().get(), m.cpu_hz());
        }
    }
}
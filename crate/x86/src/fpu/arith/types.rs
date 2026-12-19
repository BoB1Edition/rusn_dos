// Ver: 1 File: crate/x86/src/fpu/arith/types.rs

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoundingMode {
    NearestEven,
    Down,
    Up,
    TowardZero,
}

impl RoundingMode {
    pub fn from_control(cw: u16) -> Self {
        match (cw >> 10) & 0x3 {
            0 => RoundingMode::NearestEven,
            1 => RoundingMode::Down,
            2 => RoundingMode::Up,
            _ => RoundingMode::TowardZero,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ExceptionFlags {
    pub invalid: bool,
    pub denormal: bool,
    pub div_zero: bool,
    pub overflow: bool,
    pub underflow: bool,
    pub precision: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CmpResult {
    Greater,
    Less,
    Equal,
    Unordered,
}

impl CmpResult {
    #[inline]
    pub fn condition_codes(self) -> (bool, bool, bool, bool) {
        match self {
            CmpResult::Greater => (false, false, false, false),
            CmpResult::Less => (false, false, false, true),
            CmpResult::Equal => (true, false, false, false),
            CmpResult::Unordered => (true, true, false, true),
        }
    }
}

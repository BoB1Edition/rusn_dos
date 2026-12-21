// Ver: 1 File: crate/x86/src/fpu/state/tag.rs

use crate::fpu::f80::{F80, F80Class};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tag {
    Valid,
    Zero,
    Special,
    Empty,
}

impl Tag {
    #[inline]
    pub fn bits(self) -> u8 {
        match self {
            Tag::Valid => 0b00,
            Tag::Zero => 0b01,
            Tag::Special => 0b10,
            Tag::Empty => 0b11,
        }
    }

    #[inline]
    pub fn from_bits(b: u8) -> Self {
        match b & 3 {
            0b00 => Tag::Valid,
            0b01 => Tag::Zero,
            0b10 => Tag::Special,
            _ => Tag::Empty,
        }
    }

    pub fn for_value(f: F80) -> Self {
        match f.classify() {
            F80Class::Zero => Tag::Zero,
            F80Class::Normal => Tag::Valid,
            _ => Tag::Special,
        }
    }
}

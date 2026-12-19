// Ver: 1 File: crate/x86/src/fpu/state/fpu.rs

use crate::fpu::f80::F80;

use super::super::arith::{ExceptionFlags, RoundingMode, CmpResult};
use super::tag::Tag;
use super::{CC_MASK, CTRL_DEFAULT, EXCEPT_MASK, STAT_C0, STAT_C1, STAT_C2, STAT_C3, STAT_DE, STAT_ES, STAT_IE, STAT_OE, STAT_PE, STAT_SF, STAT_UE, STAT_ZE, TOP_MASK, TOP_SHIFT};

pub struct FpuState {
    regs: [F80; 8],
    tags: u16,
    pub status: u16,
    pub control: u16,
    pub fip: u32,
    pub fcs: u16,
    pub fdp: u32,
    pub fds: u16,
    pub opcode: u16,
}

impl FpuState {
    pub fn new() -> Self {
        Self {
            regs: [F80::default(); 8],
            tags: 0xFFFF,
            status: 0,
            control: CTRL_DEFAULT,
            fip: 0,
            fcs: 0,
            fdp: 0,
            fds: 0,
            opcode: 0,
        }
    }

    pub fn finit(&mut self) {
        *self = Self::new();
    }

    #[inline]
    pub fn top(&self) -> usize {
        ((self.status >> TOP_SHIFT) & 7) as usize
    }

    #[inline]
    fn set_top(&mut self, t: usize) {
        self.status = (self.status & !TOP_MASK) | (((t & 7) as u16) << TOP_SHIFT);
    }

    #[inline]
    pub fn phys(&self, i: usize) -> usize {
        (self.top() + i) & 7
    }

    #[inline]
    pub fn tag_of(&self, phys: usize) -> Tag {
        Tag::from_bits(((self.tags >> ((phys & 7) * 2)) & 3) as u8)
    }

    #[inline]
    pub fn set_tag(&mut self, phys: usize, tag: Tag) {
        let shift = (phys & 7) * 2;
        self.tags = (self.tags & !(3u16 << shift)) | ((tag.bits() as u16) << shift);
    }

    #[inline]
    pub fn st_tag(&self, i: usize) -> Tag {
        self.tag_of(self.phys(i))
    }

    #[inline]
    pub fn st(&self, i: usize) -> F80 {
        self.regs[self.phys(i)]
    }

    #[inline]
    pub fn peek(&self) -> F80 {
        self.st(0)
    }

    pub fn set_st(&mut self, i: usize, value: F80) {
        let p = self.phys(i);
        self.regs[p] = value;
        self.set_tag(p, Tag::for_value(value));
    }

    #[inline]
    pub fn raw(&self, phys: usize) -> F80 {
        self.regs[phys & 7]
    }

    #[inline]
    pub fn set_raw(&mut self, phys: usize, value: F80) {
        self.regs[phys & 7] = value;
    }

    #[inline]
    pub fn tag_word(&self) -> u16 {
        self.tags
    }

    #[inline]
    pub fn set_tag_word(&mut self, tags: u16) {
        self.tags = tags;
    }

    pub fn push(&mut self, value: F80) -> Result<(), ()> {
        let target = (self.top() + 7) & 7;

        if self.tag_of(target) != Tag::Empty {
            self.stack_fault();
            return Err(());
        }

        self.set_top(target);
        self.regs[target] = value;
        self.set_tag(target, Tag::for_value(value));
        Ok(())
    }

    pub fn pop(&mut self) -> Result<F80, ()> {
        let t = self.top();

        if self.tag_of(t) == Tag::Empty {
            self.stack_fault();
            return Err(());
        }

        let value = self.regs[t];
        self.set_tag(t, Tag::Empty);
        self.set_top((t + 1) & 7);
        Ok(value)
    }

    pub fn check_st(&mut self, i: usize) -> bool {
        if self.st_tag(i) == Tag::Empty {
            self.stack_fault();
            return false;
        }
        true
    }

    fn stack_fault(&mut self) {
        self.status |= STAT_SF;
        self.raise(ExceptionFlags {
            invalid: true,
            ..ExceptionFlags::default()
        });
    }

    pub fn raise(&mut self, ex: ExceptionFlags) {
        let mut raised = 0u16;
        if ex.invalid {
            raised |= STAT_IE;
        }
        if ex.denormal {
            raised |= STAT_DE;
        }
        if ex.div_zero {
            raised |= STAT_ZE;
        }
        if ex.overflow {
            raised |= STAT_OE;
        }
        if ex.underflow {
            raised |= STAT_UE;
        }
        if ex.precision {
            raised |= STAT_PE;
        }

        self.status |= raised;

        let unmasked = raised & !self.control & EXCEPT_MASK;
        if unmasked != 0 {
            self.status |= STAT_ES;
        }
    }

    pub fn fnclex(&mut self) {
        self.status &= !(EXCEPT_MASK | STAT_ES | STAT_SF);
    }

    pub fn set_cc(&mut self, c3: bool, c2: bool, c1: bool, c0: bool) {
        self.status &= !CC_MASK;
        if c3 {
            self.status |= STAT_C3;
        }
        if c2 {
            self.status |= STAT_C2;
        }
        if c1 {
            self.status |= STAT_C1;
        }
        if c0 {
            self.status |= STAT_C0;
        }
    }

    pub fn set_cc_from_cmp(&mut self, res: CmpResult) {
        let (c3, c2, c1, c0) = res.condition_codes();
        self.set_cc(c3, c2, c1, c0);
    }

    #[inline]
    pub fn rounding_mode(&self) -> RoundingMode {
        RoundingMode::from_control(self.control)
    }

    #[inline]
    pub fn decstp(&mut self) {
        let t = self.top();
        self.set_top((t + 7) & 7);
    }

    #[inline]
    pub fn fincstp(&mut self) {
        let t = self.top();
        self.set_top((t + 1) & 7);
    }
}

impl Default for FpuState {
    fn default() -> Self {
        Self::new()
    }
}

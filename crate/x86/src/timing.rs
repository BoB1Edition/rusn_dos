// Ver: 2 File: crate/x86/src/timing.rs
//! Стоимость инструкции в тактах (T0.1.1, Q182=A — грубая модель).
//!
//! СЕЙЧАС: детерминизм и пропорциональность, НЕ абсолютная точность.
//! ПОТОМ (T0.1.7, после T2.0): точные таблицы SDM по модели CPU.
//!
//! Вызывается из cpu::step() ДО prefixes.clear() — префиксы ещё живы.
//! Модель CPU здесь сознательно не участвует: цена пока model-agnostic.

use crate::cpu::X86Cpu;

/// База: простая регистровая инструкция.
const BASE: u64 = 4;
/// Накладные на префикс (декодирование).
const PREFIX: u64 = 1;
/// 32-битный операнд на 16-битной шине: дополнительная выборка/запись.
const WIDE: u64 = 2;
/// LOCK: блокировка шины (грубо; точная цена зависит от чипсета).
const LOCK: u64 = 8;
/// Накладные на ОДНУ итерацию REP (проверка CX, прерываемость).
const REP_ITERATION: u64 = 2;
pub const IDLE_CYCLES: u64 = 4;

/// Приближение: повторяющиеся одинаковые префиксы (66 66) схлопываются
/// в один флаг. Точный учёт байтов — T0.1.7.
#[inline]
pub fn instruction_cycles(cpu: &X86Cpu) -> u64 {
    let p = &cpu.prefixes;
    let mut n = BASE;

    if p.has_operand_size {
        n += PREFIX + WIDE;
    }
    if p.has_address_size {
        n += PREFIX;
    }
    if p.segment_override.is_some() {
        n += PREFIX;
    }
    if p.has_rep {
        // Б206: одна итерация за step() → накладные ровно на итерацию.
        n += PREFIX + REP_ITERATION;
    }
    if p.has_lock {
        n += PREFIX + LOCK;
    }
    n
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base_cost_is_nonzero() {
        assert!(instruction_cycles(&X86Cpu::new()) > 0);
    }

    /// Префиксы удорожают инструкцию (свойство, не константа —
    /// тест переживёт переход на точные таблицы в T0.1.7).
    #[test]
    fn prefixes_add_cost() {
        let base = instruction_cycles(&X86Cpu::new());

        let mut cpu = X86Cpu::new();
        cpu.prefixes.has_operand_size = true;
        assert!(instruction_cycles(&cpu) > base, "0x66");

        let mut cpu = X86Cpu::new();
        cpu.prefixes.has_address_size = true;
        assert!(instruction_cycles(&cpu) > base, "0x67");

        let mut cpu = X86Cpu::new();
        cpu.prefixes.segment_override = Some(0x1234);
        assert!(instruction_cycles(&cpu) > base, "segment override");
    }

    #[test]
    fn rep_and_lock_add_cost() {
        let base = instruction_cycles(&X86Cpu::new());

        let mut cpu = X86Cpu::new();
        cpu.prefixes.has_rep = true;
        cpu.prefixes.rep_type = Some(0xF3);
        assert!(instruction_cycles(&cpu) > base, "REP iteration");

        let mut cpu = X86Cpu::new();
        cpu.prefixes.has_lock = true;
        assert!(instruction_cycles(&cpu) > base, "LOCK");
    }

    /// P4: чистая функция, никакого хост-времени и состояния.
    #[test]
    fn cost_is_pure_and_deterministic() {
        let mut cpu = X86Cpu::new();
        cpu.prefixes.has_operand_size = true;
        cpu.prefixes.has_rep = true;
        assert_eq!(instruction_cycles(&cpu), instruction_cycles(&cpu));
    }
}
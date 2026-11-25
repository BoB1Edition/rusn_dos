// Ver: 1 File: crate/x86/tests/integration_test.rs
use bus::{Cpu, Machine, Motherboard};
use x86::cpu::X86Cpu;

mod common;

#[test]
fn test_basic_cpu_execution() {
    // 1. Создаем "Материнскую плату" с 1 МБ памяти

    let (mut cpu, mut mb) = common::boot(&[0xB0, 0x42, 0x90, 0xF4]);
    common::run(&mut cpu, &mut mb, 10);

    // 3. Загружаем программу: MOV AL, 0x42 -> NOP -> HLT
    mb.write_mem_u8(0x00000, 0xB0); // MOV AL, imm8
    mb.write_mem_u8(0x00001, 0x42); // imm8 = 0x42
    mb.write_mem_u8(0x00002, 0x90); // NOP
    mb.write_mem_u8(0x00003, 0xF4); // HLT

    // 4. Запускаем выполнение
    let mut steps = common::run(&mut cpu, &mut mb, 10);

    // 5. Проверяем результаты
    assert!(cpu.is_halted(), "CPU should have halted");
    assert_eq!(cpu.registers.al(), 0x42, "AL should be 0x42");
    assert_eq!(steps, 3, "Should take exactly 3 steps (MOV, NOP, HLT)");
}
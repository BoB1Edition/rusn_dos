// Ver: 3 File: crate/x86/tests/integration_test.rs
mod common;
use bus::Cpu;

#[test]
fn test_basic_cpu_execution() {
    // MOV AL,0x42 -> NOP -> HLT
    let (mut cpu, mut mb) = common::boot(&[0xB0, 0x42, 0x90, 0xF4]);
    let steps = common::run(&mut cpu, &mut mb, 10);

    assert!(cpu.is_halted(), "CPU should have halted");
    assert_eq!(cpu.registers.al(), 0x42, "AL should be 0x42");
    assert_eq!(steps, 3, "Should take exactly 3 steps (MOV, NOP, HLT)");
}
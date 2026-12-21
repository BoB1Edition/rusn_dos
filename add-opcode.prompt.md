# Prompt: Добавить новый x86 опкод

## Контекст
Нужно добавить реализацию опкода/инструкции x86, который отсутствует в эмуляторе.

## Требования
1. Создать/изменить функцию в `crate/x86/src/instructions/<category>.rs` (или в `crate/x86/src/instructions/<category>/` для крупных модулей вроде `alu/`, `mov/`, `system/`)
2. Поддержать 8/16/32-bit варианты с учётом префикса `has_operand_size`
3. Корректно вычислять флаги (CF, PF, AF, ZF, SF, OF) через `compute_flags_*` или `compute_logical_flags_*`
4. ModRM разбирать через `ModRm::from_byte()`; адрес памяти — через `modrm.resolve_address(cpu, machine, addr32)`
5. Регистры читать/писать через `read_reg8/16/32`, `write_reg8/16/32`
6. Разбор флагов 0F-групп — через `execute_0f()`; фатальный останов (если не реализовано) — через `stop::halt`/`stop::halt_modrm` (НЕ свой `log + halted = true`)
7. Добавить вызов в `executor/mod.rs` (execute или execute_0f); такты добавит `timing::instruction_cycles()` автоматически (шаги добавлять НЕ надо, только для особых инструкций — в `timing.rs`)
8. Написать тест в `crate/x86/tests/` (обвязка `common/mod.rs`: `boot(&[bytes])`/`emit`/`set_ivt`/`run`; HLT `0xF4` в конце)
9. Для инструкций, меняющих стоимость (REP-циклы и т.п.), сверить такты через `mb.cycles()` (см. `cycles_test.rs`; P4 — без host-времени)
10. Обновить `docs/x86.md` (и `topopcodes.md` при необходимости)

## Проверка
```bash
cargo test -p x86
cargo clippy -p x86
```

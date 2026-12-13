# Prompt: Добавить новую периферию

## Контекст
Нужно добавить новое периферийное устройство в эмулятор.

## Требования
1. Создать файл в `crate/bus/src/peripherals/<name>.rs` (для сложных устройств — подкаталог, как `video/`)
2. Реализовать `Peripheral` trait из `crate::Peripheral`:
   - `port_read()` / `port_write()` для портов I/O
   - `mem_read()` / `mem_write()` для MMIO (если нужно)
   - `tick()` для периодических обновлений
3. Добавить `pub mod <name>;` в `crate/bus/src/peripherals/mod.rs`
4. Добавить поле в `Motherboard` в `motherboard.rs`
5. Инициализировать в `Motherboard::new()`
6. Пробросить порты в `in_port()` / `out_port()`
7. Для визуальных устройств, поддерживающих окно: `pump_events()` в `Display` trait (обновление кадра во время suspend)
8. Для **время-зависимой** периферии: шаг в `Motherboard::add_cycles()` (такты CPU → тики устройства,
   НЕ host-таймеры и НЕ `Peripheral::tick`); примеры — PIT (`advance`), video (`advance_cycles`), см. `docs/timing.md`. Опрос с клавиатурой/дисплеем — в `DosSystem::step_frame()`.

> Примечание: `Peripheral::tick()/mem_read()/mem_write()` не диспетчеризуются
> Motherboard автоматически (порты вызываются напрямую) — см. ERRORS.md #7. Не блокируйтесь на
> «чистой» трейт-диспетчеризации до её реализации.
> Тесты на модель пиши как юнит в `crate/bus/src/` (чистые функции/структуры, без host-времени).

## Проверка
```bash
cargo build
cargo clippy
cargo test --workspace
```

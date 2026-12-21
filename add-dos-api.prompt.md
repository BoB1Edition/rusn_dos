# Prompt: Добавить новую функцию DOS API

## Контекст
Нужно реализовать новую функцию INT 21h или другого прерывания DOS/BIOS.

## Требования
1. Добавить обработку в `crate/dos/src/interrupts/dos/<module>.rs` (console.rs, file_ops.rs, dir.rs, find.rs, memory.rs, exec.rs, misc.rs — или bios.rs/ems.rs)
2. Подключить в dispatch: `crate/dos/src/interrupts/dos/dispatch.rs` (для INT 21h) или `crate/dos/src/interrupts/mod.rs` (для нового вектора)
3. Следовать шаблону существующих функций: извлечь параметры из регистров, выполнить операцию, установить результат
4. Использовать `set_carry_flag(sys, true/false)` для указания ошибки
5. Для ввода с клавиатуры: проверять `sys.machine.keyboard.pop_key()`, вызывать `sys.suspend_for_key(0x21)` если буфер пуст
6. При необходимости: установить IVT запись в `ivt.rs`
7. Для работы с путями/именами — использовать `filesystem/path.rs` (`split`/`walk`/`walk_alias`/`LastComponent`)
   и `filesystem/attr.rs` (8.3-алиасы, DOS-атрибуты), НЕ писать ручные case-insensitive циклы
8. Для даты/времени (2Ah/2Ch/57h/даты файлов) — ТОЛЬКО через `crate::calendar`
   (`dos_datetime_from_unix`, `parse_date`, TZ-сдвиг); НЕ дублировать расчёт эпохи
9. Гостовое время брать через `sys.guest_clock()`/`guest_local_secs()` (P4, детерминизм)

## После реализации
Обновить: `docs/dos-api.md`, `docs/filesystem.md` (если касается путей/имён/атрибутов), `README.md`
(если пункт в списке возможностей), `TODO.md` (отметить готово), `STATUS.md` (сводный статус),
`topopcodes.md` (если функция входит в приоритетный список — напр. AH=71h, 39h/3Ah).
Изменения конфига/CLI — дополнительно `docs/config.md`.

## Проверка
```bash
cargo build
cargo clippy
cargo test --workspace
```

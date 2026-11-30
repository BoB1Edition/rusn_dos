# ERRORS.md — Найденные ошибки и проблемные места

> Проверка по состоянию кода на 30.11.2026 (ветка aibranch).
> Пути и номера строк даны "как найдено" и могут сдвинуться при правках.

## Новые замечания (30.11.2026)

### Конфигурация: собственный загрузчик вместо крейта `config` — РЕШЕНО

- **Файлы:** `crate/emu_config/src/load.rs` (новый), `crate/emu_config/src/lib.rs` (Ver 3),
  `src/app.rs` (Ver 7, `App::load_from_file`), `src/main.rs` (Ver 3).
- **Что было:** битый/отсутствующий конфиг молча подменялся дефолтами (`log::warn` + `Self::default()`),
  формат зависел от стороннего крейта `config` 0.15.27, `-w d:\` не переключал текущий диск.
- **Что стало (закрытые пункты):**
  - **Б99** — формат определяется содержимым: JSON (первый символ `{`), иначе TOML. `detect()`.
  - **Б102** — битый конфиг — фатальная ошибка (`ConfigError::Toml/Json`), НЕ дефолты.
  - **Q143=B** — явно указанный `-c FILE`, которого нет, — фатально; без `-c` отсутствие
    `config.toml` допустимо (`read_if_exists` → дефолты).
  - **Q144=A / Б271** — коллизия `path`/`PATH` в `[environment]` разрешается детерминированно
    (побеждает лексикографически больший ИСХОДНЫЙ ключ, `log::warn` при отбрасывании).
  - **Б269** — ключи environment нормализуются к верхнему регистру, `get()` регистронезависим.
  - **Б272** — `-w/--workdir` с явным диском (`d:\`, `c:\dir`) делает его ТЕКУЩИМ диском
    (`apply_workdir()` = `set_current_directory` + `set_current_drive`).
- **Тесты:** `load.rs` 8 юнит (`detects_json_by_brace`, `detects_toml_by_default`,
  `parses_both_formats_to_same_value`, `broken_toml_is_error`, `broken_json_is_typed_error`,
  `read_missing_file_is_not_found`, `read_if_exists_missing_is_none`, `read_json_file_ok`);
  `lib.rs` 3 (Б269/Б271/Q144); `app.rs` 4 новых (Q143, Б102, Б99, Б272).
- Подробности: `docs/config.md`, CHANGELOG [2026-11-30].

### 46. Ignored-тесты x86 «WRONG-BEHAVIOR / NOT-FIXED» — осознанные несоответствия

- **Файлы:** `crate/x86/tests/` — `alu_test.rs`, `group_test.rs`, `stack_test.rs`, `system_test.rs`
- **Severity:** LOW (тесты в `#[ignore]`, регрессию не ломают; фикс — отдельные задачи)
- **Список:**
  - Б13 / T2.1.3 — `arpl_in_real_mode_should_ud`: ARPL в real mode должен #UD, сейчас исполняется.
  - Б16 / T0.3.5 — `int1_halts_explicitly`: INT1 (0xF1) — это исключение #DB, а не halt.
  - Б203 / T2.2.2 — `das_*`: DAS при AL=9A, AF=0 должен давать AL=34, CF=1.
  - T0.3.7 — `pop_rm_invalid_reg_should_ud`: 0x8F /1 — неверная кодировка, должна #UD через `fault()`.
- Итого 5 ignored: alu 1, group 1, stack 1, system 2.

## Статус предыдущего отчёта (28.11.2026)

- ✅ **ИСПРАВЛЕНО #1** — RCL/RCR UB (`1u64 << 64`) — `shift.rs` на u128.
- ✅ **ИСПРАВЛЕНО #2** — SHLD/SHRD UB при `imm=0` — `bit.rs::double_shift()` возвращает no-op при `count == 0 || count > w` (юнит-тесты `shld_count_zero_is_noop`/`shld_word_count_over_width_is_noop`).
- ✅ **ИСПРАВЛЕНО #5** — `resolve_offset()` используется в `mov/imm.rs`.
- ✅ **ИСПРАВЛЕНО #8** — `inhibit_interrupts` — корректный shadow: `intr_shadow_arm` + коммит в конце `step()`; ровно одна инструкция подавления (MOV SS/POP SS/STI).
- ✅ **ИСПРАВЛЕНО #12** — `cf` в INC/DEC передаётся в `compute_flags_u32/u16`.
- ✅ **ИСПРАВЛЕНО #14** — `modify` grow: Err возвращает `max_available_at(...)` (не заниженный `mcb.size`).
- ✅ **ИСПРАВЛЕНО #16** — неиспользуемый импорт `MCB_SIGNATURE_LAST` в `psp.rs` убран.
- ✅ **ИСПРАВЛЕНО #19** — константы `ENV_SEGMENT` (2 шт.) удалены.
- ✅ **ИСПРАВЛЕНО #20 (частично)** — `init_drivers()` удалён из app.rs. Остался `--mount` (не обрабатывается).
- ✅ **ИСПРАВЛЕНО #29** — `leave()` обрабатывает 32-битный случай.
- ✅ **ИСПРАВЛЕНО #38** — `RUST_MIN_STACK` больше не нужен: тесты x86 используют `common/mod.rs`.
- ✅ **ИСПРАВЛЕНО #39** — начальные GDTR/IDTR limit = 0xFFFF (соответствует железу).
- ✅ **ИСПРАВЛЕНО #40** — **AH=29h (parse filename) переписан полностью** (28.11.2026): разбор диска/имени/расширения, флаги AL, `*`→`?`, пропуск ведущих разделителей, возврат SI. `interrupts/dos/misc.rs:312`.
- ⚠️ **НЕ ИСПРАВЛЕНО** остальное; см. актуальные пункты ниже.

## Новые замечания (28.11.2026)

### 43. INT 21h/AH=71h (LFN API) не подключён к диспетчеру

- **Файл:** `crate/dos/src/interrupts/dos/dispatch.rs` (`match ah`), файловый слой готов
- **Severity:** MEDIUM (для новейшего DOS-софта; классика не использует)
- **Описание:** файловая система уже умеет персистентные 8.3-алиасы и открытие по ним
  (`filesystem/attr.rs`, `short_name()`, `host_name_for_alias()`, `walk_alias()`), но функции
  AH=71h (FindFirst/FindNext/Open по длинному имени) в диспетчере не разобраны → CF=1/AX=1.
- **Исправление:** отдельная задача — разобрать AH=71h/AL=00h-0Fh на существующие
  `FileSystem`-методы.

### 44. Атрибуты не различаются по хост-файлу: хранятся в sidecar

- **Файл:** `crate/dos/src/filesystem/attr.rs`, `system.rs`/`file_ops.rs` (AH=43h)
- **Severity:** LOW (согласованное упрощение)
- **Описание:** AH=43h/AL=01 пишет атрибут только в `fs_attr.toml`; хост-атрибуты
  (readonly) не трогаются. При «голом» хосте атрибут выводится из host-metadata
  (`host_attr_pub`) и не переживает копирование каталога без sidecar.
- **Исправление:** по желанию — дублировать readonly/hidden в хост (chmod), но это ломает
  переносимость на read-only смонтированные тома.

### 45. `AttrStore::flush()` — best-effort merge при внешнем изменении sidecar

- **Файл:** `crate/dos/src/filesystem/attr.rs:170`
- **Severity:** LOW
- **Описание:** при изменении `fs_attr.toml` извне между сессиями файл перечитывается и
  чужие записи мержатся (свои сохраняются), но при сбое записи/переименования изменения
  молча теряются (лог `log::debug`). Без локов — только предупреждение.
- **Исправление:** при многопользовательском доступе к тому добавить файловую блокировку
  (или документировать однопользовательский режим).

## Критические (CRITICAL)

> Критических ошибок на текущий момент нет. Обе UB-проблемы shift/rotate закрыты:
> RCL/RCR — `u128`, SHLD/SHRD — неявный no-op при count=0/>width.

## Высокие (HIGH)

### 3. Bounds check: `text_buffer[idx]` без валидации cursor_row/cursor_col

- **Файл:** `crate/dos/src/interrupts/bios.rs:97` (INT 10h/AH=08h) и `:399-400` (`tty_write`)
- **Severity:** HIGH
- **Описание:** `idx = cursor_row as usize * 80 + cursor_col as usize` считается без проверки диапазона. Если guest напрямую пишет в CRTC регистры (0x0E/0x0F) без `sync_cursor_from_crtc()`, значения могут выйти за `text_buffer` (16384) — паника.
- **Исправление:** Заменить на `.get(idx).copied().unwrap_or(0)`.

### 4. PIC — цепочка прерываний мёртва

- **Файл:** `crate/bus/src/peripherals/pic.rs`
- **Severity:** HIGH
- **Описание:** `Pic::get_next_interrupt()` нигде не вызывается (grep по всему репо — только определение). Таймер (IRQ0) доставляет INT 08h напрямую через `raise_interrupt()`. Поля `master_irr`/`master_isr`/`slave_irr`/`slave_isr` остаются мёртвым кодом.
- **Исправление:** Либо подключить в цикл материнской платы, либо удалить.

### 6. Дублирование расчёта даты/високосного года (2 копии)

- **Файлы:**
  - `crate/dos/src/filesystem/find.rs:192` (`system_time_to_dos_datetime`)
  - `crate/dos/src/interrupts/dos/misc.rs:169` (`get_system_date`)
- **Severity:** HIGH
- **Описание:** Алгоритм `epoch seconds → (year, month, day)` повторён в двух местах почти дословно. Любое исправление бага в одном не применяется к другому.
- **Исправление:** Вынести в общую функцию в новый модуль `crate/dos/src/datetime.rs`.

### 7. `Peripheral` trait — вся диспетчеризация мёртва

- **Файл:** `crate/bus/src/peripheral.rs`
- **Severity:** HIGH
- **Описание:** `peripheral.tick()`, `mem_read()`, `mem_write()` никогда не вызываются Motherboard; I/O порты вызываются напрямую (`keyboard.port_read()` и т.д.).
- **Исправление:** Либо перейти на трейт-диспетчеризацию, либо удалить неиспользуемые методы.

## Средние (MEDIUM)

### 5. `run_window` — заглушка при запуске без подкоманды

- **Файл:** `src/main.rs:140-143`
- **Severity:** MEDIUM (running `rusn_dos`/`rusn_dos Win` → ПАНИКА из-за `todo!("run_window")`)
- **Описание:** `Commands::Win` и запуск без подкоманды вызывают `run_window()` — `todo!()` заглушка. Строка `Ok(())` недостижима. Реализация — отдельная задача.
- **Исправление:** Реализовать `run_window` (запуск конфига без программы) или убрать команду `Win`.

### 9. Небезопасный `unwrap()` в системе suspend/resume

- **Файл:** `crate/dos/src/system.rs:292`
- **Severity:** MEDIUM
- **Описание:** `self.suspended.take().unwrap().vector` — если `suspended == None` при `key == Some`, будет паника. Инвариант хрупкий.
- **Исправление:** `match self.suspended.take() { Some(s) => self.dispatch(s.vector), None => { /* лог */ } }`.

### 10. Прямой вывод в stdout в production коде

- **Файлы:**
  - `crate/dos/src/interrupts/dos/console.rs:125` — `println!()`
  - `crate/dos/src/interrupts/bios.rs:405-408` — `print!()` в `tty_write`
- **Severity:** MEDIUM
- **Описание:** Вывод минуя логгер; в оконном режиме не виден, в консольном засоряет.

### 11. Смешанные типы ошибок

- **Severity:** MEDIUM
- **Описание:** `Result<T, Box<dyn Error>>` в main.rs/app.rs, `Result<T, String>` в filesystem/runner, вообще без Result в обработчиках прерываний.
- **Исправление:** Единый тип ошибки для проекта.

### 12. Дублирование read/write helper'ов в group.rs

- **Файл:** `crate/x86/src/instructions/group.rs:438-452`
- **Severity:** MEDIUM
- **Описание:** `read16/write16` дублируют `read_rm16`/`write_rm16` из `alu/util.rs`.
- **Исправление:** Использовать общие функции из `alu::util`.

### 13. `INT 21h AH=48h` c `BX=0` обрабатывается неверно

- **Файлы:** `crate/dos/src/interrupts/dos/memory.rs:8-29`, `crate/dos/src/mcb.rs:59-99`
- **Severity:** MEDIUM
- **Описание:** По DOS, `AH=48h BX=0` означает «выделить самый большой доступный блок». Здесь `paragraphs = 0` передаётся прямо в `mcb::allocate`: при `size >= 0` (всегда) блок разрезается на дегенеративный нулевой блок (`owner=0x0001, size=0`) и возвращается сегмент без данных. BX при этом не заполняется максимальным размером.
- **Исправление:** В `allocate_memory_handler` обрабатывать BX=0 отдельно: `ax=max, cf=0, bx=max`.

### 15. Чрезмерно публичный API

- **Severity:** MEDIUM
- **Описание:**
  - `crate/dos/src/filesystem/types.rs` — `DeviceKind`, `FileHandle` — `pub` → `pub(crate)`
  - `crate/dos/src/filesystem/path.rs` — `resolve_device()` — `pub` → `pub(crate)`
  - `crate/dos/src/filesystem/find.rs` — `system_time_to_dos_datetime()` — `pub` → `pub(crate)`
  - `crate/x86/src/tracer.rs:96` — `struct NullTracer` — `pub` → `pub(crate)`
  - `crate/dos/src/consts.rs` — все `pub const` — `pub` → `pub(crate)`
  - `crate/x86/src/instructions/alu/core.rs` — `pub enum Width`, `pub enum Op` — `pub` → `pub(crate)`
  - `crate/bus/src/memory.rs` — `struct Memory`, `fn from_slice()` — `pub` → `pub(crate)`

## Низкие (LOW) — warnings компилятора и стиль

### 17. `base_val = 0u32` — присвоение, перезаписываемое до чтения

- **Файл:** `crate/x86/src/modrm.rs:85,185`
- **Исправление:** `let mut base_val;`.

### 18. Неиспользуемый параметр `dh` в `scale_into_rect`

- **Файл:** `crate/bus/src/peripherals/video/render.rs:117`
- **Исправление:** `_dh` или использовать. Функция также имеет `clippy::too_many_arguments` (11 параметров).

### 20. `--mount` объявлен в CLI, но не обрабатывается

- **Файл:** `src/main.rs:22`
- **Описание:** Флаг `--mount <L=path[:ro]>` не читается нигде (`init_drivers` уже удалён, диски монтируются через `make_drivers()` из config.toml). 
- **Исправление:** Подключить: парсить `L=path[:ro]` и добавлять в `App.drivers` перед `make_drivers()`, либо удалить флаг.

### 22. `init_memory_map()` — мёртвый код

- **Файл:** `crate/dos/src/mcb.rs:36`
- **Описание:** `init_memory_map` нигде не вызывается — все загрузчики вручную строят цепочку MCB (`prog_mcb`/`free_mcb`). Удалить или подключить.

### 30. `mov_rm16_sreg`/`mov_sreg_rm16` — только 16-битные формы

- **Файл:** `crate/x86/src/instructions/mov/imm.rs:8-54`
- **Описание:** По-прежнему только 16-битные (MOV sreg, r/m16). 32-битные формы (0F 8E/8C) не реализованы (реальный x86 позволяет 32-битные REX.w только в long mode; в 32-битном защищённом — 8C/8E без 66). Приоритет низкий.

## Остались валидными пункты из более ранних отчётов (сверка)

- #28 (`платформенные заглушки`) — 6 крейтов JVM/NES/SNES/MegaDrive/Saturn/Dreamcast с `step()/load_rom()/load_class()` — по-прежнему заглушки.
- #31 (BSR/BSF, INT1, WAIT) — **частично устарел**: AAA/AAS РЕАЛИЗОВАНЫ (25.11.2026). BSF/BSR (0F BC/BD), `IMUL 0F AF` — по-прежнему отсутствуют → halt `StopKind::Opcode0F`. `int1` (`interrupt.rs:74-81`) — halt-stub (не #DB); `wait` (`misc.rs:15`) — no-op.
- #33 (EXEC: не обнуляются Entry-регистры ребёнка) — **АКТУАЛЬНО, с оговоркой**: с 28.11.2026 `finalize_child_context()` вызывает `init_program_flags()` (EFLAGS = IF|0x02, TF/DF сброшены), но AX/BX/CX/DX/SI/DI/BP по-прежнему не обнуляются (ребёнок видит регистры родителя). `loader/mod.rs` `finalize_child_context`; `com_loader.rs::load_in_place`; `exe_loader.rs::load_in_place`.
- #34 (TESTEXEC.ASM: `PB_ENV DW 0,0` — нестандартный 8-байтовый блок) — **АКТУАЛЬНО** (`test/testexec.asm:20-23`), безвредно, но нестандартно. `DW 0` хватило бы.
- #35 (EXE: `e_maxep` не влияет на распределение) — **АКТУАЛЬНО**: `exe_loader.rs:103` (`mem_paragraphs = MAX_MCB_SEGMENT - PSP_SEGMENT`), `:268` (`required_paragraphs = 0x10 + prog_paragraphs`, где BSS = `e_minep*16`); `e_maxep` парсится (`exe_header.rs:11`) но не используется.
- #36 (MCB: `dump_chain` на каждый сбой AH=48/49/4A) — **АКТУАЛЬНО** (`memory.rs:26,39,54`) — засоряет логи. Перевести на `log::trace`.
- #37 (`executed += 1` в ветке suspended, `system.rs:297`) — **АКТУАЛЬНО**: бюджет инструкций тратится в ожидании ввода. Косметика.
- #23/#24/#25/#26/#27 (clippy-стиль: `needless_range_loop`, `manual_memcpy`, `manual_is_multiple_of`, `identity_op`, `collapsible_if`) — по-прежнему есть, точные файлы сдвинулись. Часть ушла в рефакторингах.

## Новые замечания (24-25.11.2026)

### 41. `execute_esc` при #NM и unmasked-исключении делает `halted = true` вместо исключения

- **Файл:** `crate/x86/src/fpu/esc.rs:16-26, 60-74`
- **Severity:** MEDIUM (для real-mode DOS-приложений, не использующих FPU-исключения, не критично)
- **Описание:** При CR0.EM/TS (Device Not Available) и при unmasked исключении (незамаскированный флаг в SW при ненулевом ieee_flags) CPU останавливается halt'ом, а не должен выдавать #NM через IRQ-механизм. Пока в real-mode программ с FPU-интенсивностью нет — оставлено как сознательное упрощение.

### 42. Трансцендентные x87 отсутствуют

- **Файл:** `crate/x86/src/fpu/arith.rs`, `esc.rs`
- **Severity:** LOW
- **Описание:** FSIN/FCOS/FSINCOS/FPTAN/FPATAN/F2XM1/FYL2X/FYL2XP1 не реализованы (необработанные ESC → `StopKind::FpuEsc`). Для реальных DOS COUNT-программ с тригонометрией — блокер.

## Итог

| Категория | Кол-во |
|-----------|--------|
| CRITICAL | 0 (было 2; RCL/RCR и SHLD/SHRD закрыты) |
| HIGH | 4 (#3 bounds, #4 PIC, #6 дата, #7 Peripheral) |
| MEDIUM | 9 (#5 run_window, #9-#13, #15, #41, #43 LFN-диспетчер) |
| LOW | 9 (#17, #18, #20, #22, #30, #42, #44 sidecar-атрибуты, #45 flush-merge, #46 ignored-тесты WRONG-BEHAVIOR) + clippy-стиль (#23-#27) |
| Актуальные из старого | #28, #31, #33, #34, #35, #36, #37 |
| Закрыто в 30.11.2026 | Б99, Б102, Б269, Б271, Б272, Q143=B, Q144=A (конфиг/workdir, см. выше) |
| Тестов падает (x86) | 0 (199 юнит + 56 интеграционных; обвязка common/mod.rs, RUST_MIN_STACK не нужен; +5 ignored WRONG-BEHAVIOR) |
| Тестов падает (dos) | 0 (36 интеграционных + 12 юнит) |
| Тестов падает (emu_diag) | 0 (5 юнит) |
| Тестов падает (emu_config) | 0 (11 юнит) |
| Тестов падает (bin rusn_dos) | 0 (6 — все тесты app.rs: workdir/конфиг) |

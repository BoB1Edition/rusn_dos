# ERRORS.md — Найденные ошибки и проблемные места

> Проверка по состоянию кода на **19.12.2026** (ветка aibranch, коммит e200e15 «фикс»,
> предшествующий 9452c41 «w6 close»). Период 13–19.12: IVT-трамплины/gate/IRET, FramePacer.
> Пути и номера строк даны "как найдено" и могут сдвинуться при правках.
> Реестр сквозной нумерации; свежие пункты нумеруются дальше от прошлых.

## Новые замечания (19.12.2026)

### Прерывания: IVT-трамплины + gate + настоящий IRET (T0.3.1…T0.3.3) — РЕШЕНО

- **Файлы:** `crate/dos/src/ivt.rs` (Ver 4; стабы/`NATIVE_VECTORS`/`EXCEPTION_VECTORS`),
  `crate/x86/src/instructions/system/interrupt.rs` (Ver 4; `push_frame`/`fault`),
  `crate/dos/src/system.rs` (Ver 23; gate/`run_native_service`), `crate/bus/src/machine.rs`
  (Ver 3; `exception_unhandled`), `crate/x86/src/cpu.rs` (Ver 11; `pending_interrupt` удалён).
- **Что было:** нативные обработчики вызывались из `step()` через
  `handle_software_interrupt()`/`pending_interrupt` БЕЗ кадра (разные пути для
  INT n и нативных сервисов); «внутренний» определялся по `CS=0xF000`; ожидание
  клавиши — Rust-idle-цикл в `step_frame` с re-dispatch; цепочка 1Ch делалась
  far-коллом вручную с guard'ом на парковку (Б309); INT1 — halt-заглушка (Б16);
  неперехваченное исключение — «тихий» возврат/цикл.
- **Что стало (закрытые пункты):**
  - **T0.3.1–T0.3.3/Q231=B** — IVT трамплины `F000:0200..05FF` реальными
    инструкциями; INT n всегда кладёт настоящий кадр (`push_frame`, R11);
    нативный сервис исполняется по gate (CS:IP == вход стаба); возврат — настоящий
    IRET. `pending_interrupt` удалён.
  - **Q235=B** — статус-флаги результата пишутся в образ кадра (`run_native_service`),
    IF/TF/DF/IOPL — из исходного кадра.
  - **Q232=B/Q236=A** — неперехваченное исключение → `StopKind::ExceptionUnhandled`
    (отчёт вместо тихого IRET/цикла); `Machine::exception_unhandled()`.
  - **Б16/T0.3.5** — INT1 (0xF1) — настоящий debug trap (`software_interrupt(1)`),
    прежний halt-stub закрыт; ignored-тест переведён в нормальный
    (`int1_delivers_debug_trap`).
  - **Б313** — цепочка 1Ch из 08h — стаб-инструкцией `int 1Ch` (ровно один тик).
  - **Q234=B** — ожидание клавиши — реальный цикл `sti;hlt;jmp -4` в стабе 16h;
    `suspended: Option<u8>`, Rust-ветка suspend в `step_frame` удалена (закрыт и
    прежний «Б309 guard» как отдельный механизм — в HLT стаба guest-обработчик
    1Ch не может бежать сам по себе).
- **Тесты:** `ivt.rs` 8 юнит, `system.rs` юнит 13→24 (кадр/IRET/CF-патч/chain 1Ch/
  ожидание 16h/исключения), `system_test.rs` — INT1.

### Хост-цикл: FramePacer (`emu_host`, T0.1.8) — РЕШЕНО

- **Файлы:** `crate/emu_host/` (новый крейт, юнит-тесты 5), `src/app.rs` (Ver 25),
  `crate/dos/src/bat/runner/flow.rs` (Ver 4), `Cargo.toml` (root Ver 8).
- **Что было:** троттлинг — `window.set_target_fps()` (minifb) + 10ms-`thread::sleep`
  при ожидании клавиши; хост-FPS не синхронизирован с бюджетом тактов.
- **Что стало:** `FramePacer::wait()` раз в конце итерации хост-цикла (жёсткая
  сетка дедлайнов, догон до `MAX_LAG_FRAMES=4`, сброс при паузе хоста).
  Единственное легальное применение `Instant` (P4); `DosSystem` о крейте не знает.

### Новые lint-замечания (к уже открытым #47–#50)

Вывод `cargo clippy --workspace` (19.12.2026) всё ещё не чист. Количество по
классам: `collapsible_if` ≈19, `manual div_ceil` ≈6, `manual is_multiple_of` ≈5,
`too_many_arguments` ≈6, `needless`-касты ≈7, `identical/неэффективные операции` ≈6,
`useless format width` ≈3, `manual Range::contains` ≈5, «if можно через while let» 1,
неиспользуемые `machine`/`addr`/`dh`/`mut` в fpu/modrm/render, `Default for Keyboard`
не реализован, а также new: **unused workspace dependency `toml`/`serde_json`
в корневом Cargo.toml** (объявлены в workspace.dependencies, но крейты их тянут
сами). Внутренние места сдвинулись — см. #49/#50 и поиск по коду.

## Новые замечания (13.12.2026)

### Время: PIT 8254 + PIC 8259A + такты CPU + гостовые часы — РЕШЕНО

- **Файлы:** `crate/bus/src/peripherals/pit.rs` (Ver 2), `pic.rs` (Ver 5),
  `motherboard.rs` (Ver 8, `cycles`/`cpu_hz`/`add_cycles`),
  `crate/x86/src/timing.rs` (новый), `crate/x86/src/model.rs` (Ver 3, `cpu_hz_nz`),
  `crate/dos/src/system.rs` (Ver 16), `crate/dos/src/calendar.rs` (новый),
  `crate/emu_config/src/lib.rs` (Ver 12: `TimeConfig`, базы PIC),
  `crate/dos/src/interrupts/bios.rs` (INT 1Ah/08h), `misc.rs` (2Ah/2Ch).
- **Что было:** PIT — wall-clock заглушка на `port_read` (младший байт host-ms),
  таймер доставлял INT 08h напрямую из `tick_timer()` (~54ms); PIC —
  `get_next_interrupt()` мёртв; дата/время — дубли важного алгоритма в find.rs и
  misc.rs; RDTSC возвращал 0; INT 1Ah/01h игнорировался; `step_frame` крутил
  фиксированные 50 000 инструкций; host-время использовалось внутри модели.
- **Что стало (закрытые пункты):**
  - **#4** — PIC-цепочка построена: фронт PIT канала 0 → `pic.trigger_irq(0)` →
    арбитраж в `step()` → `raise_interrupt(08h)` → `handle_int08` (BDA + EOI).
    `get_next_interrupt()` заменён на `pending_vector()`/`acknowledge()`
    (каскад, spurious IRQ7, EOI-ротация, ICW/OCW). Прямой доставки INT 08h нет (Q194=A).
  - **#6** — дубли расчёта даты/високосного года: `calendar.rs` (Hinnant),
    потребляется find.rs и misc.rs; `MAX 1980..2107` кламп, TZ-сдвиг (Б297).
  - **#14/RDTSC** — `0F 31` возвращает `machine.cycles()` (Б14), не 0.
  - **INT 1Ah/00h** — BDA `0x046C` + midnight `0x0470` (Q197=A); **01h** — запись.
  - **Б41-дуальность PIT tick** — удалены оба `tick()` (inherent + трейтовый);
    PIT тактируется из `Motherboard::add_cycles`.
  - P4: модель не использует `Instant` (кроме эпохи `base_date`/недетерминированного режима).
- **Тесты:** `pit.rs` 9 юнит, `pic.rs` 11, `motherboard.rs` 3, `system.rs` 13
  (IRQ0→BDA, бюджет кадра, idle-HLT, Б309), `calendar.rs` 7, `cycles_test.rs` 5.

### 47. `cargo clippy` — заглушки-крейты тянут неиспользуемую зависимость `bus`

- **Файлы:** `crate/{nes,megadrive,snes,jvm,saturn,dreamcast}/Cargo.toml` (`bus = { path = "../bus" }`)
- **Severity:** LOW (lint; проявляется как 6 × `unused dependency 'bus'` в выводе сборки)
- **Исправление:** либо удалить зависимость, либо заменить на dev-dependency,
  либо начать наконец использовать `bus` в скелетах систем.

### 48. `emu_config` manifest — semver-метаданные у `toml`

- **Файл:** `crate/emu_config/Cargo.toml` — `toml = "1.2.3+spec-1.1.0"`
- **Severity:** LOW (предупреждение сборки)
- **Исправление:** `"1.2.3"` (метаданные `+spec…` игнорируются серым компилятором).

### 49. x86 style-warnings (clippy/rustc)

- **Severity:** LOW
- `modrm.rs:85,185` — `let mut base_val = 0u32;` (перезаписывается до чтения) → `let mut base_val;`

> ✅ RESOLVED при разбиении `arith/` и `esc/`+`convert/` (19.12.2026):
> `fpu/arith.rs:316` (mut sticky), `fpu/convert.rs:418` (mut sig), `fpu/convert.rs`
> (лишние `as u32`, BCD-циклы), `fpu/esc.rs:510` (`dispatch_df` → `_machine`/`_addr`).

### 50. `bus` style-warnings

- **Файл:** `crate/bus/src/peripherals/video/render.rs:106` — `dh` не используется
  в `scale_into_rect` → `_dh` (был #18; до сих пор).

## Новые замечания (13.12.2026) — закрочки периода 30.11–13.12

- ✅ **#5 (RESOLVED)** — `run_window()` РЕАЛИЗОВАН (`src/app.rs`): `Win` и запуск без
  подкоманды открывают окно и крутят `pump_events()`; `todo!()` убран.
- ✅ **#20 (RESOLVED)** — `--mount X=PATH[,ro|rw]` обрабатывается:
  `App::upsert_mount()` добавляет/перезаписывает диск, `R=` = разрешение
  зарезервированной буквы (`mount_system`). Применяется через `apply_cli_overrides`
  (`src/main.rs`).
- ✅ **#9 (RESOLVED)** — `self.suspended.take().unwrap()` заменён на
  `if let Some(call) = self.suspended.take() { ... }` (system.rs).
- ✅ **#37 (OBSOLETED)** — бюджет «инструкций» убран: `step_frame()` исполняет бюджет
  тактов; ожидание клавиши — idle-кванты (Q219=B, время идёт, guest-код нет).
- Дежурный тик BDA и EOI при парковке продолжают работать; цепочка INT 1Ch в
  guest-код во время `suspended` отложена (Б309, фикс 13.12.2026 в `bios.rs`).

## Статус предыдущего отчёта (30.11.2026)

- ✅ **ИСПРАВЛЕНО #1** — RCL/RCR UB (`u128`), **#2** — SHLD/SHRD imm-0 no-op.
- ✅ **ИСПРАВЛЕНО #4** — PIC: полный каскад, подключён (см. выше).
- ✅ **ИСПРАВЛЕНО #5** — `run_window()` реализован.
- ✅ **ИСПРАВЛЕНО #6** — дубли даты: `calendar.rs`.
- ✅ **ИСПРАВЛЕНО #8** — `inhibit_interrupts` shadow.
- ✅ **ИСПРАВЛЕНО #9** — unwrap в suspend/resume (см. выше).
- ✅ **ИСПРАВЛЕНО #12** — CF в INC/DEC.
- ✅ **ИСПРАВЛЕНО #14** — `modify` grow: `max_available_at`.
- ✅ **ИСПРАВЛЕНО #16** — неиспользуемый импорт MCB_SIGNATURE_LAST.
- ✅ **ИСПРАВЛЕНО #19** — константы ENV_SEGMENT удалены.
- ✅ **ИСПРАВЛЕНО #20** — `--mount` работает.
- ✅ **ИСПРАВЛЕНО #29** — `leave()` 32-bit.
- ✅ **ИСПРАВЛЕНО #38** — RUST_MIN_STACK не нужен.
- ✅ **ИСПРАВЛЕНО #39** — начальные GDTR/IDTR = 0xFFFF.
- ✅ **ИСПРАВЛЕНО #40** — AH=29h (parse filename) переписан.
- ⚠️ остальное — см. актуальные пункты ниже.

## Актуальные пункты

## Критические (CRITICAL)

> Критических ошибок нет. Обе UB-проблемы shift/rotate закрыты.

## Высокие (HIGH)

### 3. Bounds check: `text_buffer[idx]` без валидации cursor_row/cursor_col

- **Файл:** `crate/dos/src/interrupts/bios.rs:401-403` (`tty_write`), `:97` (INT 10h/AH=08h)
- **Severity:** HIGH (открыт)
- **Описание:** `idx = cursor_row as usize * 80 + cursor_col as usize` считается без
  проверки диапазона. Если guest пишет напрямую в CRTC (0x0E/0x0F) без
  `sync_cursor_from_crtc()`, значения могут выйти за `text_buffer` — паника.
- **Исправление:** `.get(idx).copied().unwrap_or(0)`.

### 7. `Peripheral` trait — диспетчеризация tick/mem/mem_write мёртва

- **Файл:** `crate/bus/src/peripheral.rs`
- **Severity:** HIGH (открыт; значимость снизилась)
- **Описание:** `tick()`, `mem_read()`, `mem_write()` не вызываются Motherboard
  (порты диспетчеризуются напрямую). PIT/PIC больше НЕ используют `tick()`
  (тактируются из `add_cycles`), но трейт-методы остались неиспользуемыми.
- **Исправление:** либо перейти на трейт-диспетчеризацию, либо удалить методы.

## Средние (MEDIUM)

### 10. Прямой вывод в stdout в production коде

- **Файлы:** `crate/dos/src/interrupts/dos/console.rs:125` — `println!()`;
  `bios.rs:407-414` — `print!()` в `tty_write`
- **Severity:** MEDIUM (в консольном режиме засоряет, в оконном не виден)
- **Исправление:** перевести на логгер / буфер окна.

### 11. Смешанные типы ошибок

- **Описание:** `Result<T, Box<dyn Error>>` в src/, `Result<T, String>` в
  filesystem/runner, вообще без Result в обработчиках прерываний.
- **Исправление:** единый тип ошибки.

### 12. Дублирование read/write helper'ов в group.rs

- **Файл:** `crate/x86/src/instructions/group.rs:438-452` (`write16`/`read16`)
- **Severity:** MEDIUM — дублируют `read_rm16`/`write_rm16` из `alu/util.rs`.
- **Исправление:** использовать `alu::util`.

### 13. `INT 21h AH=48h` c `BX=0` обрабатывается неверно

- **Файлы:** `crate/dos/src/interrupts/dos/memory.rs:8-29`, `crate/dos/src/mcb/`
- **Severity:** MEDIUM
- **Описание:** `BX=0` («выделить самый большой блок») трактуется буквально:
  `paragraphs=0` → дегенеративный нулевой блок; `BX` не заполняется максимумом.
- **Исправление:** в `allocate_memory_handler` обработать BX=0 отдельно:
  `ax=max, cf=0, bx=max`.

### 15. Чрезмерно публичный API

- **Severity:** MEDIUM — `filesystem/types.rs` (`DeviceKind`, `FileHandle`),
  `path.rs` (`resolve_device`), `find.rs` (`system_time_to_dos_datetime`),
  `tracer.rs` (`NullTracer`), `consts.rs` (`pub const`), `alu/core.rs`
  (`Width`, `Op`), `memory.rs` (`Memory`, `from_slice`) — местами `pub` → `pub(crate)`.

### 41. `execute_esc` при #NM и unmasked-исключении делает `halted = true` вместо исключения

- **Файл:** `crate/x86/src/fpu/esc.rs`
- **Severity:** MEDIUM (для real-mode DOS-приложений без FPU-интенсивности некритично)
- **Описание:** CR0.EM/TS (#NM) и незамаскированное исключение → halt+лог, а не
  доставка #NM через IRQ/исключение. Сознательное упрощение.

### 43. INT 21h/AH=71h (LFN API) не подключён к диспетчеру

- **Файл:** `crate/dos/src/interrupts/dos/dispatch.rs` — файловый слой готов
  (персистентные 8.3-алиасы, открытие/поиск по ним), диспетчер AH=71h → CF=1/AX=1.
- **Исправление:** разобрать AH=71h/AL=00h-0Fh на существующие `FileSystem`-методы.

## Низкие (LOW)

### 17. `base_val = 0u32` в `modrm.rs` (два места)

- **Файл:** `crate/x86/src/modrm.rs:85,185` — присвоение, перезаписываемое до чтения.
- **Исправление:** `let mut base_val;`.

### 18. Неиспользуемый параметр `dh` в `scale_into_rect`

- **Файл:** `crate/bus/src/peripherals/video/render.rs:106` — `_dh`; 11 параметров
  (`clippy::too_many_arguments`).

### 22. `init_memory_map()` — мёртвый код

- **Файл:** `crate/dos/src/mcb/chain.rs:9` — не вызывается нигде (цепочка MCB строится
  вручную в загрузчиках). Удалить или подключить.

### 30. `mov_rm16_sreg`/`mov_sreg_rm16` — только 16-битные формы

- **Файл:** `crate/x86/src/instructions/mov/imm.rs:8-54`. 32-битные (0F 8E/8C)
  в защищённом режиме не реализованы. Низкий приоритет.

### 36. `mcb::dump_chain` на каждый сбой AH=48/49/4A

- **Файлы:** `crate/dos/src/interrupts/dos/memory.rs` — засоряет логи. → `log::trace`.

### 42. Трансцендентные x87 отсутствуют

- **Файл:** `crate/x86/src/fpu/arith.rs`, `esc.rs` — FSIN/FCOS/FSINCOS/FPTAN/
  FPATAN/F2XM1/FYL2X/FYL2XP1 (→ `StopKind::FpuEsc`). Блокер для COUNT-приложений
  с тригонометрией.

### 44. Атрибуты не различаются по хост-файлу: хранятся в sidecar

- **Файл:** `crate/dos/src/filesystem/attr.rs` — AH=43h/AL=01 пишет только в
  `fs_attr.toml`; при «голом» хосте атрибут выводится из host-metadata и не
  переживает копирование без sidecar. Согласованное упрощение.

### 45. `AttrStore::flush()` — best-effort merge при внешнем изменении sidecar

- **Файл:** `crate/dos/src/filesystem/attr.rs:170` — сбои записи молча теряются
  (только `log::debug`); без локов. Документировать однопользовательский режим.

### 46. Ignored-тесты x86 «WRONG-BEHAVIOR / NOT-FIXED»

- **Файлы:** `crate/x86/tests/` — alu 1, group 2, stack 1 = **4 ignored**
- Б13/T2.1.3 `arpl_in_real_mode_should_ud`; T0.3.7 `fe_ff_invalid_encodings_should_ud`
  (FE /2, FF /7) и `pop_rm_invalid_reg_should_ud` (8F /1); Б203/T2.2.2 `das_*`.
- Все осознанные; регрессию не ломают. **Б16 (INT1)** закрыт 19.12 — переведён
  в нормальный тест `int1_delivers_debug_trap`.

### 47–50. Lint-замечания (новые, 13.12.2026)

См. выше: unused `bus` в 6 заглушках, semver-метаданные `toml` в emu_config,
style-warnings в x86 (modrm/fpu/esc) и bus (render). Плюс старые clippy-пункты
#23–#27 (`needless_range_loop`, `manual_memcpy`, `manual_is_multiple_of`,
`identity_op`, `collapsible_if`) — частично ушли в рефакторингах, точные места сдвинулись.

## Остались валидными пункты из более ранних отчётов

- **#28** — 6 крейтов JVM/NES/SNES/MegaDrive/Saturn/Dreamcast — заглушки.
- **#31** — BSF/BSR (0F BC/BD) и IMUL 0F AF отсутствуют (→ `StopKind::Opcode0F`);
  WAIT (0x9B) — no-op. INT1 (0xF1) 19.12.2026 РЕАЛИЗОВАН как debug trap
  (`software_interrupt`→IVT[1]) — из этого пункта удалён.
- **#33** — EXEC: Entry-регистры ребёнка (AX..BP) не обнуляются (флаги — IF|0x02,
  TF/DF сброшены ч/з `init_program_flags`). `loader/mod.rs::finalize_child_context`.
- **#34** — `test/testexec.asm:20-23` `PB_ENV DW 0,0` — нестандартный 8-байтовый
  блок (безвреден).
- **#35** — EXE: `e_maxep` парсится, но не влияет на распределение
  (`exe_loader.rs:103,268`).

## Итог (19.12.2026)

| Категория | Кол-во |
|-----------|--------|
| CRITICAL | 0 (было 2; RCL/RCR и SHLD/SHRD закрыты) |
| HIGH | 2 (#3 bounds, #7 Peripheral) — было 4; закрыты #4 PIC, #6 дата, Б16 INT1 |
| MEDIUM | 7 (#10, #11, #12, #13, #15, #41, #43) |
| LOW | #17, #18, #22, #30, #36, #42, #44, #45, #46 + lint #23–#27 и новые (#47–#50 + классы 19.12) |
| Актуальные из старого | #28, #31, #33, #34, #35 |
| Закрыто в период 13–19.12 | **Б16 INT1, T0.3.x трамплины/gate/IRET, FramePacer** (+ ранее #4, #5, #6, #9, #20, #37, RDTSC Б14, INT 1Ah, calendar Q200) |
| Тестов падает (workspace) | 0 (468 passed; +4 ignored WRONG-BEHAVIOR в x86) |
| Тестов по крейтам | x86 212 юнит + 70 инт (+4 ign); dos 44 юнит + 42 инт; bus 27; emu_config 28; emu_diag 5; emu_host 5; bin 35 |
| clippy | не чист (стиль + unused deps, см. #47–#50 и классы 19.12) |

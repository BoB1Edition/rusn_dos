# Changelog — rusn_dos

All notable changes to this project are documented here.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

## [2026-11-25] — x87 FPU, единый stop-report, тесты (aibranch)

### Added

- **x87 FPU** — новый модуль `crate/x86/src/fpu/` (`mod.rs`, `f80.rs`, `arith.rs`, `convert.rs`, `state.rs`, `control.rs`, `esc.rs`): программная эмуляция 80-битного расширенного формата `F80` (знак/экспонента 15 бит/мантисса 64 бита), базовые арифметические операции (`FADD/FSUB/FMUL/FDIV/FSQRT/FABS/FCHS/FCOM/FTST`), конверсия (`FILD/FIST/FST/FSTP` из/в i16/i32/i64/f32/f64/BCD), округление (4 режима), статус/контроль/теги, ESC-диспетчер `execute_esc()` для опкодов D8–DF с `#NM` при CR0.EM/TS. Полный список — `docs/x87-fpu.md`.
- **`emu_diag` крейт** — новый лист-крейт диагностики (не зависит от CPU/шины/DOS): `StopKind`, `StopReport` (текст/JSON), снапшоты регистров/префиксов/ModRM/FPU/порта/DOS, `TraceFormat` (default/dosbox/json/fixed), `StopFormat`. Единый формат отчёта об остановке.
- **`stop.rs` (x86)** — единая точка построения фатального отчёта: `stop::build()`/`stop::finish()`/`stop::halt()`/`stop::halt_modrm()` вместо четырёх дублей halt-логики; отчёт кладётся в `cpu.stop`, логируется, halted=true.
- **Тесты**: интеграционные для DOS — `crate/dos/tests/loader_test.rs` (5), `int21_file_test.rs` (2), `path_test.rs` (7, путь/регистрозависимость/..); общая обвязка `crate/x86/tests/common/mod.rs` (`boot`/`boot_at`/`emit`/`set_ivt`/`pushed_frame`/`run`); все тесты x86 рефакторизованы на неё. Юнит-тесты в `emu_diag` (5), `tracer.rs` (4), `bit.rs` (7, incl. `shld_count_zero_is_noop`/`shld_word_count_over_width_is_noop`), `shift.rs` (4), `group.rs` (12).
- **Тестовая программа** `test/test_fpu.asm` — проверка x87.

### Changed

- **AAA (0x37)/AAS (0x3F) РЕАЛИЗОВАНЫ** — `crate/x86/src/instructions/alu/bcd.rs:50-96` (ранее отсутствовали; теперь все четыре BCD: DAA/DAS/AAA/AAS).
- **SHLD/SHRD: исправлен UB при imm=0 и count>width** — `bit.rs` `double_shift()`: `count == 0 || count > w` → no-op (никакого `(32-imm)` сдвига). Юнит-тесты `shld_count_zero_is_noop`, `shld_word_count_over_width_is_noop`.
- **Начальное состояние GDTR/IDTR = 0xFFFF/0** — `cpu.rs` (`X86Cpu::new`), соответствует железу 80386+; фикс теста `lgdt_lidt_sgdt_smsw_live_on_cpu` (SGDT пишет limit 0xFFFF).
- **`inhibit_interrupts`** — корректная реализация shadow (`intr_shadow_arm` + коммит в конце `step()`): подавление ровно на одну инструкцию после STI/MOV SS/POP SS. Тесты `mov_test`/`stack_test` больше не падают.
- **`tracer.rs`** переписан на формат-зависимую запись (`TraceFormat`), аллокации на инструкцию отсутствуют; `FileTracer`/`NullTracer`.
- **IIRC:** для MOVZX/MOVSX 16→16 сохраняется старшая часть назначения (upper-preserve); `bit.rs` рефакторизован (BT/BTS/BTR/BTC + SHLD/SHRD в одном файле).
- **INT 21h/AH=57h** расширен: AL=02/04 (get access/create date-time), AL=03/05 (set — no-op CF=0) — `file_ops.rs`.
- **INT 21h/AH=33h** расширен: AL=02 (swap), AL=05 (boot drive), AL=06 (версия DOS 6.22) — `misc.rs`.
- **`dispatch.rs` (dos interrupts)** — `stop::build`/`DosSnap` для необработанных векторов (вместо прежнего лога).

### Fixed

- Тесты x86 перестали требовать `RUST_MIN_STACK` (обвязка `common/mod.rs` использует `Motherboard::new(MEM_SIZE)` с 1MB, а не полноразмерный стек).
- `docs/*`, `README.md`, `AGENTS.md` и т.д. синхронизированы (SYSVARS = `60:0026`, см. ниже).
- Мелочи clippy в рамках рефакторинга (не все — см. ERRORS.md).

### Notes

- **SYSVARS/List of Lists** — адрес `60:0026` (а НЕ `0000:0040`, как было ошибочно написано в README/CHANGELOG). `init_sysvars()` в `system.rs:367`.
- **BSF/BSR (0F BC/BD)** и **IMUL двухоперандный (0F AF)** — по-прежнему НЕ реализованы (halt через `StopKind::Opcode0F`).
- **EXEC Entry-regs (#33), e_maxep (#35), AH=48h BX=0 (#13), MKDIR/RMDIR/59h/5Ch/71h, INT 33h mouse** — не фиксировались, см. ERRORS.md.

## [Unreleased]

### Added

- **ProcessManager (`crate/dos/src/process.rs`)** — жизненный цикл EXEC вынесен из `system.rs`: `start_child()`/`finish_child()`, снимок родителя в `ParentSnapshot` (регистры, tracer, DTA, first_mcb_segment, console_input, break_check, child_psp_segment), `current_psp`, отдельный tracer ребёнка (`logopcode_<имя>.txt`), поддержка вложенного EXEC через `parent_stack`.
- **SYSVARS / List of Lists** — `DosSystem::init_sysvars()` заполняет блок по адресу `60:0026` (сегмент первого MCB, DPB/SFT/CDS заглушки, размер сектора, boot drive, extended memory). Вызывается из `loader::load_executable()`; INT 21h/AH=52h возвращает `sysvars_segment:offset`.
- **INT 21h расширения**: AH=38h (get/set country info, code=1/USA), AH=50h (set PSP), AH=51h/62h (get PSP), AH=52h (get List of Lists), AH=57h (get/set file time-date; get — реальные timestamps, set — no-op CF=0).
- **PSP-хелперы в `loader/mod.rs`**: `load_executable_in_place`, `prepare_child_psp`, `write_command_tail`, `write_fcb_block`, `resolve_child_env_seg` (наследование окружения через PSP+0x2C при env=0), `finalize_mcb_owner`, `setup_child_segments`, `push_child_return`, `finalize_child_context`, `clear_psp`.
- **MCB-аллокатор** (e34ed4c/93605c5): защита от зацикливания цепочки, `max_available()`/`max_available_at()`, коалесценция соседних свободных блоков, grow в `modify`.
- **RCL/RCR без UB** (5a75460): `shift.rs` переведён на `u128` (вместо `1u64 << 64`).
- **BAT-разбиение**: `bat/runner.rs` → подкаталог `bat/runner/` (`exec.rs`, `commands.rs`, `resolve.rs`, `flow.rs`, `types.rs`, `util.rs`); `run_bat` принимает `PumpFn`.

### Changed

- `INT 21h/AH=30h` возвращает AL=06, BH=16 (версия DOS 6.22) без CF.
- EXEC-код перемещён из `system.rs` в `process.rs` (DosSystem::parent_stack → `process_manager.parent_stack`).
- `loader/mod.rs` — PSP/command-tail/FCB код выделен в публичные хелперы (используются обоими загрузчиками и EXEC).
- `test.sh` — добавлены диски C: и Z:, прогоны `tlink.exe`, `build.bat`, `fail.bat`, `recurce.bat`, `chain.bat hello`, `grep.com ?`.

### Fixed

- RCL/RCR 32-bit: нет паники `attempt to shift left with overflow` (5a75460).
- **`sys.suspended.take().unwrap()`** — оставлен как есть (важно: ветка гонки существует, см. ERRORS.md #9).

## [2026-11-03] — «много хороших изменений» (95190f0)

### Added

- **BAT-интерпретатор уровня COMMAND.COM**: новый модуль `crate/dos/src/bat/` (`mod.rs` + `runner.rs`). Встроенные команды — `echo`/`echo.`/`echo off|on`, `cd`/`chdir`, `cls`, `goto`, `if errorlevel N`, `if exist`, `set` (включая вывод списка), `pause`, `call` (внешний .BAT, depth-controlled), `exit [code]`, `rem`, смена диска (`C:`). Раскрытие `%0`–`%9` и `%VAR%` (`%%` → `%`). Маршрутизация `.BAT`/`.CMD` в `src/app.rs` (ветка `is_bat()`).
- **EXEC (INT 21h/AH=4Bh/AL=00) + AH=4Dh**: новый модуль `crate/dos/src/interrupts/dos/exec.rs` — `exec_program()` (парсит параметрический блок ES:BX, ставит `ExecRequest`, CF/AX проставляются после возврата ребёнка) и `get_return_code()`. Жизненный цикл ребёнка: `start_child()`/`finish_child()`, снимок родителя в `ParentSnapshot` (память + CPU + DTA + break_check), копирование command tail и FCB в PSP ребёнка, поддержка вложенных EXEC через `parent_stack`. Тест: `test/testexec.asm`.
- **EnvironmentConfig**: новый тип в `crate/emu_config` — прозрачная обёртка `HashMap<String, String>` над секцией `[environment]` config.toml (PATH/COMSPEC/PROMPT). Методы `get()` (case-insensitive), `path_entries()` (дробит PATH на пары (диск, каталог)). `build_environment_block()` в `crate/dos/src/loader/psp.rs` теперь принимает `&EnvironmentConfig` и динамически вычисляет сегмент блока окружения (возвращает его вместо константы).
- **Поиск программ по PATH**: `App::resolve_program_path()` (src/app.rs) — если файл не найден как есть и не содержит точки, подставляются .COM/.EXE/.BAT и ищутся по каталогам PATH. В `crate/dos/src/filesystem.rs` добавлены `set_program_location()`, `set_search_path_from_env()`, `search_candidates()`, `resolve_for_open()` (для "голых" имён при INT 21h/AH=3Dh; режим создания — всегда в CWD), `find_first()` перебирает каталоги поиска, а не один каталог.
- **INT 21h/AH=33h** (`break_check_handler` в `misc.rs`): AL=00 get / AL=01 set / AL=02 swap break-check, AL=05 boot drive, AL=06 версия DOS 6.22.
- **`CpuConfig`**: тип в `emu_config` (name/type/features). **`MachineConfig::disable_change_flags`**: блокировка изменения флагов конфигурации из гостевых программ (используется INT 15h A20).
- **`DosSystem::program_terminated`, `exec_request`, `child_exit_code/type`, `break_check`, `environment`**: новые поля.
- **Экспорт кода выхода программы**: `App::run()` и `App::run_with_graphics()` возвращают `Result<u8, ...>`; `main` выходит с кодом программы (или 1 при ошибке эмулятора) через `process::exit()` (после `run_main()`, чтобы RAII-гарды raw-mode успели отработать).
- **Валидация `--max-call-depth`**: диапазон 1..=255 (ошибка иначе).
- **Тесты**: `test/chain.bat` (params, SET, errorlevel, CALL), `test/fail.bat` (errorlevel + goto + exit code), `test/build.bat` (TASM сборка в DOS), `test/recurce.bat` (рекурсия через максимальную глубину CALL), `test/testexec.asm` (INT 21h/AH=4Bh). `test.sh` расширен BAT-прогонами.

### Changed

- **Загрузчики COM/EXE**: `load_executable()`, `ComLoader::exec()`, `ExeLoader::exec()`, `DosSystem::new()` принимают `&EnvironmentConfig`; `build_environment_block()` строит блок из переменных, а не хардкод-строки.
- **INT 21h/AH=00h и AH=4Ch**: теперь выставляют также `cpu.halted = true` (раньше только `program_terminated`).
- **`App::init_drivers()`** заменена на `make_drivers()` (диски для BAT-ветки) + монтирование по одному в `.run()`/`.run_with_graphics()`.

### Fixed

- **`DosSystem::new()`**: параметр `environment` обязателен — согласованы все места создания системы (загрузчики, BAT-интерпретатор, EXEC).

## [Previous Releases — see git log]

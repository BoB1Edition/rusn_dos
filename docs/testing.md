# Тестирование — как устроены тесты в rusn_dos

Сводка по организации тестов: где какие тесты живут, как писать новые, чем
запускать, какие существуют оракулы. Актуальные количества — в `STATUS.md`.

## Общая картина (13.12.2026)

`cargo test --workspace` — **451 passed, 0 failed, 5 ignored** (ignored — только
осознанные «WRONG-BEHAVIOR» тесты x86, см. ERRORS.md #46).

| Крейт/бинарник | Юнит (в src) | Интеграционные (`tests/`) |
|----------------|--------------|---------------------------|
| `bus` | 27 (PIC 11, PIT 9, Motherboard 3, …) | — |
| `x86` | 212 (+ 5 ignored в интеграционных) | 69, из них 5 ignored (alu 1, group 1, stack 1, system 2) |
| `dos` | 33 | 42 (find 5, fs_config 3, int21_file 2, int21_find 1, lfn 7, loader 8, open_search 9, path 7) |
| `emu_config` | 28 | — |
| `emu_diag` | 5 | — |
| `rusn_dos` (bin) | 35 (тесты `app.rs`/`main.rs`) | — |
| `gui`, заглушки (nes/megadrive/snes/jvm/saturn/dreamcast) | 0 | — |

## Интеграционные тесты x86 (`crate/x86/tests/`)

Обвязка — `tests/common/mod.rs`:

- `boot(&[bytes])` — код в `CODE_SEG 0x0800`, стек `0x1000`, **вне IVT и стека** →
  тесты не требуют `RUST_MIN_STACK` и не зависят от полноразмерной видеопамяти.
- `boot_at`, `emit` (сборка байтов), `set_ivt`, `pushed_frame`, `run(cpu, mb, n)`
  (шаги до halt); `Motherboard` на 1 МБ.

Интеграционные файлы: `alu_test`, `control_test`, `cycles_test` (такты/тайминг),
`extended_test`, `group_test`, `integration_test`, `mov_test`, `stack_test`,
`string_test` (строки + REP), `system_test` (префиксы/MOV CR/SETcc/…).

Шаблон теста на опкод:

```rust
let (mut cpu, mut mb) = common::boot(&[0xB8, 0x34, 0x12, 0xF4]); // mov ax, 1234; hlt
common::run(&mut cpu, &mut mb, 16);
assert_eq!(cpu.registers.ax(), 0x1234);
```

Последовательность обычно завершают `HLT (0xF4)`.

## Юнит-тесты (внутри модулей src)

`#[cfg(test)] mod tests` прямо в файле, `X86Cpu::new()` + `Motherboard::new(size)`
(или 1 МБ), вызов функции вручную, проверка регистров/флагов/памяти.
Примеры крупных наборов:
- `x86/src/fpu/` — arith 59, convert 42, f80 12, state 19, control 4, esc 34;
- `x86/src/instructions/` — bit/shift/group/system и др.;
- `bus/src/peripherals/pit.rs`, `pic.rs`, `motherboard.rs`;
- `dos/src/system.rs` — тайминг/прерывания (бюджет кадра, idle-HLT, Б309);
- `dos/src/calendar.rs`, `filesystem/` (attr 4, find 2, loader 2, exe_header 1, device 3…).

## Интеграционные тесты DOS (`crate/dos/tests/`)

| Файл | Что проверяет |
|------|---------------|
| `path_test.rs` | единый резолвер `split`/`walk` (case-insensitive, `..`, диски) |
| `find_test.rs` | шаблоны `*`/`?`, атрибуты, DTA |
| `lfn_test.rs` | 8.3-алиасы: персистентность, невидимость sidecar |
| `loader_test.rs` | загрузка COM/EXE, Entry-флаги |
| `int21_file_test.rs`, `int21_find_test.rs` | INT 21h файлы/FindFirst |
| `open_search_test.rs` | открытие «голых» имён, поиск по PATH/каталогу программы |
| `fs_config_test.rs` | `FileSystem::apply_config` (open_search/append/tz/attr_store) |

Тесты используют temp-каталоги (`std::env::temp_dir()`) — повторяемы, не зависят
от рабочего дерева. `FileSystem` при тестах часто создаётся с
`set_attr_store_enabled(false)` (Q85), чтобы не писать sidecar.

## DOS-зонды и оракулы

- `test/*.asm` — исходники DOS-программ (TASM): `test_fpu.asm` (x87),
  `probe_dta.asm` (DTA/FindFirst), `probedt2.asm` (сверка 8.3-алиасов с DOSBox-X
  `PROBE2.OUT`), `testexec.asm` (EXEC).
- `app/test/` — собранные `.com`/`.exe`/`.bat`.
- `test/chain.bat`, `fail.bat`, `build.bat` (TASM-сборка в DOS), `recurce.bat`
  (проверка `--max-call-depth`).
- `test.sh` — скрипт прогона целевых программ (build + run, диски C:/Z:).
  Целевые игры для разбора полёта: X-COM, Biing!.

## Конфигурация и эмуляция (`emu_config`, bin)

- `emu_config` — 28 юнит: `load.rs` (детект формата TOML/JSON, ошибки),
  `lib.rs` (дефолты секций, словари, числовые guard'ы, `deny_unknown_fields`,
  environment-ключи Б269/Б271, базы PIC).
- Бинарник — 35 тестов в `src/app.rs`/`src/main.rs`: загрузка конфига
  (Q143=B/Б102/Б99/Б272, неизвестные секции, версия), монтирование дисков
  (`mount_plan`/`upsert_mount`/auto-монтирование C:/R:), workdir, trace_file,
  CLI-оверрайды в `main.rs`.

## Запуск

```bash
cargo test --workspace          # всё (451 passed / 0 failed / 5 ignored)
cargo test -p x86 -p dos -p bus -p emu_config -p emu_diag
cargo test -p x86 -- --ignored  # WRONG-BEHAVIOR (осознанные несоответствия)
cargo test <имя_теста>          # один тест
cargo test -p x86 tests::cycles_test  # по пути
cargo clippy --workspace        # линт (НИЖЕ — текущее состояние)
```

Текущее состояние линта `cargo clippy --workspace`: **не чист** (см. ERRORS.md —
остались стилевые warnings `base_val`, `dh`, unused `machine`/`addr` в `esc.rs`,
unused dependency `bus` в 6 крейтах-заглушках, ворнинг манифеста `emu_config`
про semver-метаданные `toml`).

## Когда какой тест писать

- Новый опкод / флаг: тест в `crate/x86/tests/` (+ юнит, если есть чистая функция).
- Новая функция INT 21h: интеграционный тест в `crate/dos/tests/` + зонд.
- Новый чип/порт (bus): юнит-тесты на модель (как PIT/PIC).
- Тайминг-изменение: тест на такты должен быть детерминированным — указывать
  число шагов/бюджет, а не запрашивать хост-время.
- Регрессия на баг: тест-«регрессия» рядом с фиксом, имя теста отражает баг
  (например `shld_count_zero_is_noop`).

## Правила

1. **Не зависеть от хост-скорости.** Никаких `Instant`-таймаутов в юнит/интеграционных
   тестах; «реальные» тайминги — только через такты (`machine.cycles()`).
2. **RUST_MIN_STACK не нужен** — обвязка `common/mod.rs` (1 МБ Motherboard).
3. Имена тестов — по смыслу (связь с задачей: Б…/Q…/T…).
4. Temp-каталоги — с уникальным суффиксом (`process::id()`), уборка через `remove_dir_all`.
5. Ignored-тесты — только осознанные несоответствия (ignored WRONG-BEHAVIOR),
   каждая с номером в ERRORS.md.

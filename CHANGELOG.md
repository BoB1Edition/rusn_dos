# Changelog — rusn_dos

All notable changes to this project are documented here.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

## [2026-12-19] — Прерывания через IVT-трамплины + gate, FramePacer (emu_host), INT1 как trap (aibranch)

> Коммиты периода: 9452c41 «w6 close» (17.12) — FramePacer/emu_host;
> e200e15 «фикс» (19.12) — трамплины/gate/IRET-механика. Предыдущий период —
> см. «Время: PIT 8254 и PIC 8259A» ниже.

### Added

- **IVT-трамплины (T0.3.1–T0.3.3)** — `crate/dos/src/ivt.rs`, Ver 4:
  таблица стабов `F000:0200..F000:05FF` (4 байта × 256) с **реальными
  инструкциями** (P7 — не «выдуманный опкод»): `90 90 90 CF` по умолчанию,
  `CD 1C 90 CF` для вектора 08h (цепочка INT 1Ch настоящей инструкцией, Б313),
  `FB F4 EB FC` (`sti; hlt; jmp $-4`) для 16h — цикл ожидания клавиши
  реальным гостевым кодом (Q234=B). Общий IRET-эпилог `F000:00FE`.
- **INT n всегда кладёт настоящий кадр** (Q231=B, R11 `push_frame`) — нативного
  «короткого пути» без кадра нет; возврат из сервиса — настоящий IRET.
  Единственный владелец механики кадра: `x86::instructions::system::push_frame`.
- **Gate-исполнение нативных сервисов** — `DosSystem::step()`: CS:IP == входу
  стаба нативного вектора → `run_native_service()` исполняется ДО выборки
  инструкции; таблица `ivt::NATIVE_VECTORS` (12 векторов: 08,09,10,12,15,16,
  1A,1C,20,21,2F,67) — единственный владелец ответа «что обслуживаем сами»
  (Q230=A); паритет с `dispatch` закреплён тестом `native_table_matches_dispatch`.
- **Патч флагов в кадре (Q235=B)** — сервис выставляет CF/ZF/… в живых флагах,
  `run_native_service` пишет образ статус-флагов в `[SP+4]` кадра, IRET снимает
  их оттуда; IF/TF/DF/IOPL — из исходного кадра (состояние вызывающего).
- **Неперехваченное исключение → отчёт** — `Machine::exception_unhandled()`
  (заменил `handle_software_interrupt`); real-mode таблица исключений
  `ivt::EXCEPTION_VECTORS` (00,01,03,04,05,06,07; IRQ0/#DF и NMI исключены);
  `fault()` при неперехваченном векторе → `StopKind::ExceptionUnhandled`
  (Q232=B, Q236=A), а не тихий IRET/цикл.
- **INT1 (0xF1) — debug trap** — `software_interrupt(cpu, machine, 1)`:
  настоящий кадр + переход по IVT[1] (закрыт halt-stub Б16/T0.3.5; тест
  `int1_delivers_debug_trap` в `system_test.rs`).
- **Новый крейт `emu_host` (T0.1.8)** — `FramePacer`: жёсткая сетка дедлайнов
  (strict grid), период из `[time] fps`, догон до `MAX_LAG_FRAMES`=4 кадров,
  сброс сетки при большей паузе (рывка после перетаскивания/паузы нет).
  Единственное легальное применение `Instant` в проекте (P4) — троттлинг
  хост-цикла; `DosSystem` о крейте не знает. Используется в консольном/
  графическом `App::run*` и `bat::runner::flow::child_loop` (взамен
  `set_target_fps` (10ms)-sleep). Юнит-тесты: 5.
- **IVT-юнит-тесты** (8 в `ivt.rs`): раскладка стабов, реальные инструкции,
  `native_vector_at` только входов, перехват по `is_default`, таблица исключений,
  паритет dispatch/NATIVE_VECTORS, сортировка.
- **system.rs — новые юнит-тесты**: кадр/IRET для INT 21h
  (`int21_pushes_real_frame_and_iret_returns`), CF в кадре
  (`service_carry_survives_iret_and_if_restored`), путь `pushf+call far`,
  цепочка 1Ch ровно один тик (`int08_chains_guest_1c_via_real_instruction`),
  ожидание 16h в стабе (`int16_waits_in_stub_and_completes_on_key`),
  неперехваченное/перехваченное исключение.

### Changed

- `Machine::handle_software_interrupt(&mut, u8) -> bool` → **`exception_unhandled(&self, u8) -> bool`** (default false: голая машина/тесты x86 всегда кладут настоящий кадр). `crate/bus/src/machine.rs` Ver 3.
- `X86Cpu.pending_interrupt` **удалён** (механика «нативный обработчик атомарно, без кадра» не нужна — теперь всё через кадр); `interrupt.rs` Ver 4.
- `DosSystem.suspended` — `Option<u8>` (только вектор); ожидание клавиши больше
  не крутит Rust-idle-цикл в `step_frame` — гость сам висит в стабе
  `sti;hlt;jmp -4` (Q234=B). Ветка `suspended` в `step_frame()` удалена.
- `INT 08h`: цепочка 1Ch вынесена из Rust в стаб-инструкцию `int 1Ch`;
  прежний ручной «guard 1Ch при парковке» (Б309) удалён — в HLT стаба
  guest-обработчик 1Ch не может бежать сам по себе.
- `INT 16h`: AH=00h/10h — completion через `IRET_EPILOGUE` (ожидание — вход
  стаба); AH=02h/12h объединены (Al=shift_flags).
- `INT 1Ch` в `dispatch` — `log::trace` (был info).
- Workspace корня: в зависимости подняты `serde_json`/`toml`; `emu_host` добавлен
  в члены; dos/x86 на `edition.workspace`/`rust-version.workspace`.
- `bat/runner/flow.rs` `child_loop` — `FramePacer::wait()` вместо
  suspend-sleep; `app.rs` — pacer в `run()`/`run_with_graphics()`/`run_window()`.
- **Разбиение `fpu/arith.rs` на каталог `fpu/arith/`** (`types.rs` — RoundingMode/
  ExceptionFlags/CmpResult; `util.rs` — Unpacked, GRS-сдвиги, round_pack/round_single;
  `basic.rs` — add/sub/mul/div/sqrt/neg; `cmp.rs` — cmp/ftst; `integer.rs` —
  round_to_integer; `tests.rs` — 59 юнит-тестов). API сохранён: `arith::add` и другие
  пути в `esc.rs`/`convert.rs`/`state.rs` работают через re-export'ы `arith/mod.rs`.
  Заодно убран лишний `mut sticky` в `add` (был ERRORS.md #49).
- **Тот же рефакторинг для ещё 7 больших файлов (R9b)**:
  - `fpu/esc.rs` → `esc/` (`mod.rs` — execute_esc/not_impl/CR0_*; `d8`, `d9`, `dc`,
    `dd` — диспетчеры по группам опкодов; `misc` — DA/DB/DE/DF; `tests.rs` 34).
    Выброшены `unused machine`/`addr` в `dispatch_df` (был ERRORS.md #49).
  - `fpu/convert.rs` → `convert/` (`mod.rs` re-export'ы; `util` — Norm/round_shift/
    should_increment/from_u64_mag; `int`, `float`, `bcd`; `tests.rs` 42). Исправлены
    clippy-замечания (`as u32`, BCD-циклы, `mut sig` — был ERRORS.md #49).
  - `fpu/state.rs` → `state/` (`mod.rs` — биты STAT_*/CTRL_* + re-export'ы;
    `tag.rs` — Tag; `fpu.rs` — FpuState; `tests.rs` 19).
  - `x86/instructions/group.rs` → `group/` (`mod.rs` re-export'ы; `f6f7`, `ff`,
    `util` — общие read/write/mul_flags/div_checked/idiv_checked; `tests.rs` 15).
    Дубли read16/write16 убраны через общий `util.rs`.
  - `emu_config/src/lib.rs` → типы в `config/` (`mod.rs` — валидаторы + re-export'ы;
    `machine` (Cpu/Machine/Providers/Interrupts/Ports), `media` (Video/Sound/Gui),
    `io` (Driver/Filesystem/Shell), `time`, `run` (Run/Toolchain/Log), `environment`,
    `tests.rs` 26). Публичный путь `emu_config::*` сохранён.
  - `dos/src/system.rs` → `system/` (`mod.rs` — структура DosSystem; `ems`,
    `types` (ConsoleInputState/ExecRequest), `machine` (CpuBus/Machine impls),
    `mem`, `construct` (new/push16/suspend_for_key), `clock`, `render`,
    `step` (step/step_frame/native-gate), `sysvars`, `tests.rs` 19).
  - `bus/peripherals/video/core.rs` → `core/` (`mod.rs` — VideoMemory/new/consts;
    `timing` (advance_cycles/input_status_1), `mode`, `crtc`, `mmio`, `palette`,
    `tests.rs` 4).
  Все внешние пути (`crate::system::*`, `emu_config::*`, `arith::*`, `convert::*`,
  `group::group_f6`…) сохранены re-export'ами; тесты и поведение не изменены.
- **Разбиение ещё 9 файлов (R9c)**:
  - `fpu/esc/tests.rs` → `esc/tests/` (`mod.rs` + `d8`/`d9`/`dc`/`dd`/`misc`, 34 теста);
  - `fpu/arith/tests.rs` → `arith/tests/` (`mod.rs` + `basic`/`mul`/`div`/`sqrt`/`cmp`, 59);
  - `bus/peripherals/pic.rs` → `pic/` (`mod.rs` — Pic/Chip/базы; `cascade.rs`;
    `ports.rs` — Peripherals; `tests.rs` 11);
  - `dos/interrupts/bios.rs` → `bios/` (`mod.rs` re-export'ы; `video`, `input`,
    `memory`, `clock`, `tty`);
  - `dos/mcb.rs` → `mcb/` (`mod.rs` — MCB/сигнатуры; `chain.rs`; `alloc.rs`;
    `modify.rs`; `query.rs`);
  - `dos/filesystem/find.rs` → `find/` (`mod.rs` — FindFirst/Next, контексты;
    `wildcard.rs`; `time.rs`; `tests.rs` 2);
  - `emu_diag/src/lib.rs` → `kind.rs` (StopKind/EXIT_EMULATOR_STOP), `snap.rs`,
    `report.rs`, `format.rs` (+ `lib.rs` re-export'ы всех публичных путей);
  - `x86/executor.rs` → `executor/` (`mod.rs` + `one.rs` — 1-байтовый диспетчер,
    `two.rs` — 0F);
  - `x86/instructions/alu/inst.rs` → `alu/inst/` (`mod.rs` re-export'ы;
    `binop.rs` — rm/r-формы, `imm.rs` — AL/AX/EAX,imm).
  Публичные пути (`crate::mcb::*`, `filesystem::find::*`, `emu_diag::*`,
  `crate::executor::{execute,execute_0f}`, `alu::*`) сохранены re-export'ами;
  тесты и поведение не изменены (в `find/` свернуты два вложенных `if`, clippy
  в разнесённых файлах без замечаний).

### Fixed

- INT1 (0xF1) останавливал CPU halt-заглушкой (Б16/T0.3.5) — теперь debug trap.
- Гость больше не может «зациклиться» на нативном векторе: неперехваченное
  исключение даёт чёткий `StopReport` (Q232=B), а не тихий IRET.
- Цепочка 1Ch из 08h давала двойной тик/фар-колл вручную (Б313) — теперь
  единый путь через стаб-инструкцию.
- Убран 10ms-`thread::sleep`/`set_target_fps` как средство троттлинга — единая
  точка кадрирования (FramePacer).

### Notes

- Новый документ `docs/interrupts.md` — трамплины/gate/IRET-механика (T0.3.x).
- Тесты: **468 passed / 0 failed / 4 ignored** (было 451/0/5). Новое: `emu_host`
  5; `dos` юнит 33→**44** (system 13→24 вкл. IVT), x86 интеграционных 69→**70**
  (ignored 5→**4**: Б16-INT1 переведён в нормальный тест); `ivt.rs` 8 юнит.
- clippy по-прежнему не чист (стиль + unused deps, см. ERRORS.md #47–#50 и новые).

## [2026-12-13] — Время: PIT 8254 и PIC 8259A (полные), такты CPU, гостовые часы, единый календарь (aibranch)

> Финальный коммит периода дек. 2026 — 92f19d1 «время». Перед ним: 5b8dcdd
> «pre timer» (REP/строки, CLI-перестройка), c9f4929 «update» (схема конфига,
> `model.rs`, `fs_config_test`).

### Added

- **Счётчик тактов машины** — `Motherboard` теперь несёт `cycles: u64` и
  `cpu_hz: NonZeroU32`; `Machine` получил обязательные `cycles()`/`add_cycles()`.
  `add_cycles()` переводит такты в тики PIT (1.193182 МГц) и двигает видео-retrace
  (порт 0x3DA от тактов, а не от wall-clock — Б298). u64-путь конверсии без
  `__udivti3` (Б296), граница путей покрыта тестом.
- **Стоимость инструкции** — `crate/x86/src/timing.rs` (T0.1.1): база 4 такта +
  префиксы (66/67/seg/REP/LOCK); `RDTSC (0F 31)` теперь возвращает накопленный
  счётчик машины (Б14), а не ноль. Тесты `crate/x86/tests/cycles_test.rs` (5).
- **PIT 8254, полный** (`crate/bus/src/peripherals/pit.rs`, T0.1.3) — каналы
  0–2, режимы 0–5 (mode 6≡2, 7≡3), RW=1/2/3, reload=0 → 65536, latch-команда,
  чтение LSB→MSB, BCD-флаг (счёт двоичный), состояние ПОСЛЕ POST
  (канал 0: mode 3, период 65536), `advance(ticks)` O(1) с фронтами OUT.
  Старый wall-clock-«заглушка» и двойной `tick()` удалены (Б41).
- **PIC 8259A ×2, каскад** (`crate/bus/src/peripherals/pic.rs`, T0.2.1) — ICW1–4,
  OCW1–3 (EOI specific/nonspecific, rotate, poll, read ISR/IRR, SMM),
  приоритеты, каскадирование со слайдом (spurious IRQ7 при замаскированном
  slave), `pending_vector()` ≡ `acknowledge()`. Базы фиксированы 08h/70h (Q210=A),
  конфиг-поля `pic_master_base`/`pic_slave_base` валидируются
  (`InterruptsConfig::validate`).
- **IRQ0 через PIC** — фронт канала 0 PIT → `pic.trigger_irq(0)` → арбитраж в
  `step()` → `raise_interrupt(08h)`; прямой доставки INT 08h нет (Q194=A).
- **Бюджет кадра в тактах** (T0.1.5) — `step_frame()` исполняет `cpu_hz/fps`
  тактов вместо «50 000 инструкций»; `fps=0` вручную не делит на ноль.
- **Idle-HLT** (T0.2.4) — HLT при IF=1 не выбирает инструкции, но продвигает
  время (`IDLE_CYCLES`), иначе PIT не выстрелит; `cli;hlt` — фатальный стоп
  (`StopKind::HaltedIfClear`); ребёнок в idle ещё жив (`is_stopped()` ≠ `halted`).
- **Гостовые часы** (T0.1.4) — `DosSystem::guest_clock()`: детерминированный
  режим (`base_date`/эпоха + `cycles/hz`) или хост-время (`time.deterministic`);
  INT 21h/2Ah/2Ch переведены на них (Q198=A, Q200=A).
- **Единый календарь** — `crate/dos/src/calendar.rs` (Q200=A): Hinnant
  (пролептический григорианский), `dos_date`/`dos_time`/`dos_datetime_from_unix`
  с клампом 1980..2107, `parse_date("YYYY-MM-DD")` — один владелец формата
  (используют `App::validate` и `base_date`). Дубли расчёта дат в find.rs/misc.rs
  удалены (закрыта ERRORS.md #6).
- **INT 1Ah стал настоящим часами** — AH=00h читает BDA-тики `0x046C` + midnight
  `0x0470` (флаг сбрасывается чтением, Q197=A); AH=01h пишет в `0x046C`
  (раньше игнорировалось).
- **`[time] TimeConfig`** — `deterministic` (default true), `fps` (≥1),
  `base_date` (YYYY-MM-DD, 1980..2107); валидация в `App::validate`.
- **`[filesystem] tz_offset_minutes`** — диапазон ±1440 (guard), участвует в
  2Ah/2Ch и датах файлов.
- **`run_window()` реализован** — `Win` и запуск без подкоманды открывают окно
  и крутят `pump_events()` (закрыта ERRORS.md #5).
- **`--mount X=PATH[,ro|rw]` работает** — `App::upsert_mount()`: добавление/перезапись
  диска, `R=` трактуется как разрешение зарезервированной буквы (закрыта #20).
- **CLI-оверрайды** — `--log-format`, `--stop-format`, `--max-call-depth`.
- **REP-переработка строковых инструкций** (5b8dcdd) — `str_ops.rs` переписан
  (REP-счётчик по 0x67: CX/ECX, `restart_after_iteration()`, фазовые шаги
  индексов), `string_test.rs` +118 строк.
- **36 новых тестов в bin** — `src/app.rs`/`main.rs` теперь 35 тестов
  (авто-монтирование C:/R:, upsert_mount, CLI-оверрайды, host_exit_code…).

### Changed

- `Motherboard::new(memory_size, cpu_hz)` — хз обязателен (`NonZeroU32`).
- `DosSystem::new(machine, cpu, config, time, environment)` — появился `TimeConfig`;
  `BatConfig` тоже несёт `time`/`fs`.
- `step_frame()` переведён с «числа инструкций» на бюджет тактов; `tick_timer()`
  удалён (IRQ0 теперь от PIT через PIC).
- `InterruptsConfig` — `pic_master_base`/`pic_slave_base` валидируются на
  фиксированные 08h/70h (Q210=A).
- Явные тесты-количества: x86 212 юнит + 69 интеграционных (+5 ignored);
  dos 33 юнит + 42 интеграционных (новый `fs_config_test` — 3); emu_config 28;
  bus 27 (новые! PIC 11, PIT 9, motherboard 3); emu_diag 5; bin 35.

### Fixed

- Падающий тест `key_wait_does_not_chain_guest_1c` — цепочка INT 1Ch из нативного
  INT 08h не должна делать far call в guest-код, пока гость припаркован в
  ожидании клавиши (Б309; дежурный тик BDA/EOI продолжает работать).
- `RDTSC` возвращал ноль (Б14) — теперь счётчик машины.
- `INT 1Ah/01h` (set clock) игнорировался — теперь пишет BDA.
- Дубли расчёта даты/високосного года в find.rs/misc.rs (ERRORS.md #6).
- PIC: `get_next_interrupt()` был мёртв, таймер доставлял INT 08h напрямую
  (ERRORS.md #4) — полноценная цепочка PIT→PIC→арбитраж.
- Б309-семантика прописана для парковки: guest-обработчики не бегут в шиме,
  ненативные IRQ остаются в IRR до resume().

### Notes

- Новый документ `docs/timing.md` — модель времени/тактов; `docs/testing.md` —
  организация тестов.
- Свежие юнит-тесты bus (PIC 11, PIT 9, Motherboard 3) — первый вклад `bus`
  в покрытие (было 0).
- `clippy --workspace` по-прежнему не чист (style-warnings + unused dependency
  `bus` в 6 крейтах-заглушках) — см. ERRORS.md.

## [2026-11-30] — Конфигурация: свой загрузчик TOML/JSON вместо крейта `config`, работа с environment-ключами, `-w d:\` переключает диск (aibranch)

### Added

- **Собственный загрузчик конфигурации** — `crate/emu_config/src/load.rs` (T0.7.1):
  формат определяется содержимым, а не расширением (Б99): JSON, если текст начинается с `{`,
  иначе TOML (`detect()`). API: `parse::<T>(&str)`, `read::<T>(&Path)`, `read_if_exists::<T>`,
  тип ошибки `ConfigError::{Io, Toml, Json}` (Display/Error/source, `is_not_found()`).
  Крейт `config` (0.15.27) удалён из зависимостей.
- **Строгая семантика ошибок конфига**: явно указанный `-c FILE` при отсутствии файла — фатально
  (Q143=B, тест `explicit_missing_config_is_fatal`); битый конфиг — фатально, без молчаливых
  дефолтов (Б102, тест `broken_config_is_fatal`); JSON-конфиг принимается (тест
  `json_config_is_accepted`). Без `-c` читается `config.toml`, при его отсутствии — встроенные
  дефолты (`log::info`).
- **Детерминированная нормализация переменных окружения** (lib.rs, Ver 3): ключи
  `[environment]` приводятся к верхнему регистру, запрос по `get()` регистронезависим (Б269);
  коллизии `path`/`PATH` разрешаются детерминированно — побеждает лексикографически больший
  ИСХОДНЫЙ ключ с `log::warn` (Б271, Q144=A). Юнит-тесты
  `environment_keys_are_case_insensitive` / `environment_duplicate_keys_are_deterministic`.
- **`-w/--workdir` с явным диском переключает ТЕКУЩИЙ диск** (Б272): `apply_workdir()` после
  `set_current_directory(d, dir)` вызывает `set_current_drive(d)`; тест
  `workdir_switches_current_drive` (голое имя ищется на D:, а не в каталоге программы).
- **`main.rs`**: `--config/-c <FILE>` стал опциональным (без default), `env_logger` с фильтром
  `info` по умолчанию; ошибки загрузки конфига всплывают как код выхода 1.
- **`config.toml`**: добавлен диск `D:` → `./test2` (read_write) — рабочая площадка LFN-зондов.

### Changed

- `emu_config` теперь зависит от `log`, `serde_json`, `toml` (вместо dev-only toml).
- `App::load_from_file(config: Option<PathBuf>) -> Result<Self, emu_config::ConfigError>`
  вместо `Self` с warn-дефолтами.
- Версионирование файлов: `crate/emu_config/src/lib.rs` Ver 3, `crate/emu_config/src/load.rs` Ver 1,
  `src/app.rs` Ver 7, `src/main.rs` Ver 3.

### Fixed

- Отсутствующий/битый конфиг больше не «тихо» подменяется дефолтами (Б102, Q143=B).
- Работа с путями `-w d:\` и `-w d:\dir` на многодисковых конфигурациях.

### Notes

- Тесты зелёные: x86 — 199 юнит + 56 интеграционных (+5 ignored WRONG-BEHAVIOR),
  dos — 12 юнит + 36 интеграционных (новый `open_search_test.rs` — 8), emu_config — 11 юнит
  (новый `load.rs`), emu_diag — 5, бинарник — 6 (все тесты app.rs).
- Новый документ `docs/config.md` — загрузка конфигурации: форматы, семантика ошибок,
  environment-ключи, диски, workdir.

## [2026-11-28] — LFN-алиасы, DOS-атрибуты, единый путевой резолвер, переработка FindFirst (aibranch)

### Added

- **8.3-алиасы для длинных имён (LFN на уровне файловой системы)** — `crate/dos/src/filesystem/attr.rs`:
  детерминированные персистентные короткие имена (`LONGFI~1.TXT`) для длинных имён хоста; sidecar
  `<mount>/fs_attr.toml` (при недоступном на запись хосте — `./state/<disk>/fs_attr.toml`).
  Алиас генерируется при первом листинге (`FindFirst`), запоминается и переживает пересоздание
  `FileSystem`; открытие/поиск по алиасу разрешают реальный хост-файл (`host_name_for_alias()`).
  Аналог `LONGNAME~1.TXT` DOS поверх case-sensitive файловой системы хоста.
- **DOS-атрибуты файлов через sidecar** — `AttrStore` (`fs_attr.toml`) + `FileSystem::path_attributes()`
  / `set_path_attributes()`: INT 21h/AH=43h теперь поддерживает AL=00 (get) и AL=01 (set).
  Установленные атрибуты (hidden, readonly, …) хранятся в sidecar и фильтруют FindFirst.
- **Единый путевой резолвер** — `crate/dos/src/filesystem/path.rs`: `split()` (разбор
  `[диск:]путь`, разделители `\`/`/`, `..`), `walk()`/`walk_alias()` (case-insensitive проход
  компонент + обратный поиск по алиасам), `LastComponent::{MustExist, MayBeMissing}`.
  Используется загрузчиками, файловой системой, BAT-интерпретатором (`resolve_command`,
  `shell_exists`) и `src/app.rs` (`dos_path_to_host`). Корректно обрабатывает диск-относительные пути
  `C:FOO` (относительно CWD диска C, Б138).
- **FindFirst/FindNext переработаны** — DTA-хедер теперь пишется полностью (drive, 8.3-шаблон с
  `*`→`?`, attr, `search_id` по адресу `DTA+0x0D`); контексты поиска ключуются по `search_id`,
  а не по адресу DTA (Б262 — FindNext работает после переноса DTA); `SearchHeader`/`SearchContext`
  в `filesystem/types.rs`, `FoundFile.name_83`.
- **INT 21h/AH=29h (parse filename)** — полная FCB-реализация: пропуск разделителей (бит 0),
  разбор диска (бит 1), имени (бит 2), расширения (бит 3), `*`→`?`, коды возврата (0/1), SI — на
  первый неразобранный символ.
- **EXEC: детерминированные Entry-флаги ребёнка** — `loader::init_program_flags()`:
  EFLAGS = `IF | 0x02` (бит 1 взведён), TF/DF сброшены; юнит-тесты `program_entry_*` (Б73).
- **Версионирование файлов** — в заголовках исходников появились метки `// Ver: N File: <путь>`
  (сверка версий пути/тестов, коммит 4e48f94).
- **Тестовые DOS-программы** — `test/probe_dta.asm` (зонд DTA/FindFirst), `test/probedt2.asm`
  (сверка 8.3-алиасов с оракулом DOSBox-X `PROBE2.OUT`), `app/…/PROBE_DT.*`.

### Changed

- **Файловая система**: резолв путей целиком переведён на `split`/`walk` (вместо ручных
  case-insensitive циклов); `find_first()`/`find_next()` возвращают `FoundFile` по `search_id`;
  короткие имена в DTA — персистентные 8.3-алиасы (а не нативные длинные имена);
  sidecar-файлы (`fs_attr.toml`, `.rusn_write_probe`, `*.tmp`) невидимы гостю
  (листинг/open/create/delete запрещены, Б265).
- **DOS-дата/время**: добавлен `system_time_to_dos_datetime_tz()` (сдвиг TZ в минутах),
  `FileSystem::dos_datetime()`/`set_tz_offset_minutes()`.
- **BAT-интерпретатор**: `resolve_command()`/`shell_exists()` переведены на общий резолвер
  `split`+`walk` (case-insensitive, алиасы, `..`-кламп к корню).
- **Тесты DOS** выросли: `crate/dos/tests/` — `loader_test.rs` (6), `path_test.rs` (7),
  `find_test.rs` (5), `lfn_test.rs` (7), `int21_find_test.rs` (1), `int21_file_test.rs` (2) →
  итого **28 интеграционных**; юнит-тестов в src — **12** (attr 4, find 2, loader 2, exe_header 1,
  device 3).

### Fixed

- Открытие длинных хост-файлов по 8.3-имени, сгенерированному FindFirst (раньше — «File not found»).
- `parse_filename` (AH=29h): некорректный разбор расширения/диска при частичных флагах.
- Flags ребёнка при EXEC были «мусорными» (унаследованными) — теперь IF=1, остальные сброшены.

### Notes

- **AH=71h (LFN API)** на уровне INT 21h по-прежнему отсутствует в диспетчере — реализована
  файловая часть (персистентные 8.3-алиасы, открытие/поиск по ним). Диспетчерский слой — отдельная
  задача (см. TODO.md, docs/dos-api.md, docs/filesystem.md).
- Новые тесты-зелёные: x86 — 199 юнит + 56 интеграционных; dos — 28 интеграционных + 12 юнит;
  emu_diag — 5; падающих нет.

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

# AGENTS.md — Правила и соглашения для агентов, работающих с кодом

## Проект: rusn_dos — Мультисистемный эмулятор на Rust (beta)

### Архитектура

- `crate/` — workspace с крейтами: `x86`, `bus`, `dos`, `gui`, `emu_config`, `emu_diag`, `emu_host`, `nes`, `megadrive`, `snes`, `jvm`, `saturn`, `dreamcast`
- `crate/bus` — шина, трейты `Machine` (вкл. `cycles()`/`add_cycles()`/`exception_unhandled()`), `Cpu`, `Display`, `Peripheral`, `Memory`, примитивы; материнская плата `Motherboard` с периферией (PIC 8259A ×2 каскад, PIT 8254, клавиатура, VGA)
- `crate/x86` — эмуляция CPU 80386+: регистры, флаги, ModRM (16/32-bit + SIB), декодер (`execute`/`execute_0f`), все инструкции; `timing.rs` — стоимость инструкций в тактах; `model.rs` — модели CPU и их частоты; `fpu/` — программная эмуляция x87 (80-битный `F80`); `stop.rs` — единая точка фатальной остановки
- `crate/dos` — DOS-оболочка: загрузчики EXE/COM, BAT-интерпретатор, файловая система (многодисковая + устройства DOS + поиск по PATH), IVT (трамплины `F000:0200..05FF`), MCB, EMS, SYSVARS, EXEC (AH=4Bh/4Dh), прерывания (INT 08h–67h); `calendar.rs` — единый календарь DOS (даты/время/`parse_date`)
- `crate/emu_host` — хостовый слой: `FramePacer` (T0.1.8) — жёсткая сетка дедлайнов FPS, единственное легальное применение `Instant` (P4); используется в `src/app.rs` и `bat/runner/flow.rs`, о нём не знает ни `DosSystem`, ни модель
- `crate/gui` — графическое окно (minifb), клавиатура (scancode → DOS)
- `crate/emu_config` — типы конфигурации в `config/` (`machine` — Cpu/Machine/Providers/Interrupts/Ports, `media` — Video/Sound/Gui, `io` — Driver/Filesystem/Shell, `time`, `run` — Run/Toolchain/Log, `environment`) + загрузчик `load.rs` (формат по содержимому: JSON при первом `{`, иначе TOML; `ConfigError::{Io,Toml,Json}`, `read`/`read_if_exists`/`parse`; ошибки конфига фатальны, `deny_unknown_fields`, `validate()` секций)
- `src/` — точка входа (clap CLI, subcommands Run/Win), загрузка конфига (config.toml/JSON, дефолты при отсутствии), CLI-оверрайды (`--log-format`/`--stop-format`/`--mount`/`--max-call-depth`), монтирование дисков, stdin_bridge (crossterm raw-mode), маршрутизация .BAT/.CMD
- максимальное избегание длинных более 300-400 строк файлов исходников, длинные файлы допустимы только если разбить файл логически совсем не возможно (`./crate/bus/src/peripherals/fonts_vga8x16.rs`) или на время беты, группировка по логике в отдельные каталоги
- максимальное избегание god object где только можно
- использование макросов для избегания дублирования кода приветствуется
- переход на альфу предполагает перевод каждого процессора\сопроцессора на свой поток, то есть видео карта — поток, аудио — отдельный поток, таймер — отдельный поток, но перед этим проводится анализ, действительно ли это нужно
- в альфа режим могут переводиться как само приложение в целом, так и отдельные крейты, модули
- в альфу не может быть переведён крейт или модуль, который зависит от крейта/модуля, находящегося в бете
- из альфы можно переводить в бету не модифицируя код, а исправляя файлы ALFA.md, PREALFA.md и BETA.md
- в проекте находятся специальные файлы ALFA.md, PREALFA.md и BETA.md
- BETA.md содержит все крейты и модули, находящиеся в бета
- PREALFA.md — все крейты и модули, предложенные для перевода в альфу
- ALFA.md — все крейты и модули, находящиеся в альфе

### Стиль кода

- rustfmt с настройками по умолчанию (edition 2024)
- `clippy` — все предупреждения должны быть устранены
- Комментарии случайны в бета, в альфа режиме комментарии должны быть максимально полными и понятными они должны быть основой документации, cargo doc должен собрать документацию о каждой функции, поле и макросе проекта, так что бы после прочтения доки вопросов не было почему так, как так и как это можно поменять.
- Все ошибки обрабатывать через `Result<T, Box<dyn Error>>` и логи
- `todo!()` и `unreachable!()` допустимы только в бета версии как заглушки на время разработки
- Вектора с capacity: `Vec::with_capacity(n)` при известном размере

### Разработка инструкций x86

- Каждая группа инструкций в отдельном файле `crate/x86/src/instructions/`
- Крупные файлы инструкций разбиваются на подкаталоги: `alu/` → `core.rs`, `util.rs`, `eval.rs`, `inst/` (`binop.rs`, `imm.rs`, `mod.rs`), `bcd.rs`, `incdec.rs`, `group.rs`, `mod.rs`; `mov/` → `rm.rs`, `imm.rs`, `str_ops.rs`, `mod.rs`; `group.rs` → `group/` (`f6f7`, `ff`, `util`, `tests`).
- `crate/dos/src/interrupts/dos/` разбит на: `dispatch.rs`, `console.rs`, `file_ops.rs`, `dir.rs`, `find.rs`, `memory.rs`, `exec.rs`, `misc.rs`, `mod.rs`.
- `crate/dos/src/filesystem/` разбит на: `mod.rs`, `types.rs`, `path.rs`, `device.rs`, `find/` (`mod.rs` — FindFirst/FindNext и DTA-контексты, `wildcard.rs` — маски \*/? и атрибуты, `time.rs` — DOS-дата/время), `search.rs`, `attr.rs` (sidecar DOS-атрибутов и персистентных 8.3-алиасов LFN).
- `crate/dos/src/mcb/` разбит на: `mod.rs` (структура MCB + валидация сигнатуры), `chain.rs` (init_memory_map, dump_chain), `alloc.rs` (allocate/free/coalesce), `modify.rs` (modify), `query.rs` (max_available/max_available_at).
- `crate/emu_diag/src/` разбит на: `lib.rs` (рееа  re-exports), `kind.rs` (StopKind/EXIT_EMULATOR_STOP), `snap.rs` (снапшоты регистров/Prefix/ModRM/FPU/порт/DOS), `report.rs` (StopReport/Display), `format.rs` (TraceFormat/StopFormat).
- `crate/dos/src/loader/` разбит на: `mod.rs` (детекция COM/EXE, `load_executable`, PSP/command-tail хелперы, `init_sysvars`), `com_loader.rs`, `exe_loader.rs`, `exe_header.rs`, `psp.rs`.
- `crate/dos/src/process.rs` — `ProcessManager` (EXEC): `start_child`/`finish_child`, `ParentSnapshot`, `current_psp`, тracer ребёнка; `init_program_flags` — детерминированные Entry-флаги (IF=1, TF/DF=0).
- `crate/dos/src/bat/runner/` разбит на: `exec.rs`, `commands.rs`, `resolve.rs`, `flow.rs`, `types.rs`, `util.rs`, `mod.rs` (резолв команд — через общий `path::split`/`walk`).
- `crate/bus/src/peripherals/video/` разбит на: `core/` (`mod.rs`+`timing`+`mode`+`crtc`+`mmio`+`palette`+`tests`), `dac.rs`, `planar.rs`, `render.rs`, `peripheral.rs`, `vbe.rs`, `types.rs`, `mod.rs`.
- `crate/x86/src/fpu/` — x87: `f80.rs` (80-битный формат), `arith/` (`mod.rs`+`types`+`util`+`basic`+`cmp`+`integer`+`tests`), `convert/` (`mod.rs`+`util`+`int`+`float`+`bcd`+`tests`), `state/` (`mod.rs`+`tag`+`fpu`+`tests`), `control.rs`, `esc/` (`mod.rs`+`d8`+`d9`+`dc`+`dd`+`misc`+`tests`), `mod.rs`.
- ModRM разбирается через `ModRm::from_byte()` + `resolve_address()` / `resolve_offset()`
- Префиксы 0x66/0x67 обрабатываются через `cpu.prefixes.has_operand_size / has_address_size`
- Флаги: `compute_flags_u8/16/32()` для арифметики, `compute_logical_flags_*()` для логики
- INC/DEC не меняют CF — сохранять через `old_cf = flags & CF`
- 0x0F двухбайтовые опкоды — через `execute_0f()`
- INT n/IRQ/исключение — ОДИН путь механики кадра: `x86::instructions::system::push_frame`
  (R11). Нативный сервис НЕ «забирается» из step() через `pending_interrupt` (удалён) —
  он исполняется по gate-адресу стаба (Q231=B). Неперехваченное исключение →
  `StopKind::ExceptionUnhandled` (Q232=B/Q236=A), ответ даёт система через
  `Machine::exception_unhandled()`.
- x87 ESC (D8–DF) — через `execute_esc()`; #NM при CR0.EM/TS; необработанные кодировки → `stop::halt_modrm(StopKind::FpuEsc, ...)`
- Фатальный останов — через `crate/x86/src/stop.rs` (`stop::halt`/`stop::halt_modrm`), отчёт строится в `emu_diag::StopReport`; НЕ дублировать halt-логикой вручную
- `fetch_u8/u16/u32` автоматически инкрементируют EIP и пишут в `instruction_bytes` для трассировки

### Тестирование x86 и DOS

- Интеграционные тесты x86 — `crate/x86/tests/`, общая обвязка `common/mod.rs`: `boot(&[bytes])` (код в CODE_SEG 0x0800, стек 0x1000), `boot_at`, `emit`, `set_ivt`, `pushed_frame`, `run` (шаг до halt). Код кладётся ВНЕ IVT и стека — тесты не зависят от `RUST_MIN_STACK`, не используют полноразмерную видеопамять. Включая `cycles_test.rs` — такты/детерминизм/REP-цена/RDTSC.
- Тесты DOS — `crate/dos/tests/` (`loader_test.rs`, `int21_file_test.rs`, `path_test.rs`, `find_test.rs`, `lfn_test.rs`, `int21_find_test.rs`, `open_search_test.rs`, `fs_config_test.rs`); юнит-тесты внутри модулей (`#[cfg(test)]`).
- Тесты bus — юнит в `crate/bus/src/` (PIC 11, PIT 9, Motherboard 3); не использовать хост-таймеры — только `add_cycles()`/такты.
- Новый тест на опкод: функция в соответствующем тесте + массив байт в `boot()`; HLT (`0xF4`) в конце последовательности.

### Разработка BAT-интерпретатора

- Модуль `crate/dos/src/bat/` — `mod.rs` + `runner/` (подкаталог: `exec.rs`, `commands.rs`, `resolve.rs`, `flow.rs`, `types.rs`, `util.rs`) — BAT-интерпретатор уровня COMMAND.COM
- Каждая дочерняя программа получает свежий `DosSystem` через `loader::load_executable()`, состояние оболочки (CWD, текущий диск, окружение, errorlevel, echo) живёт в Rust (`ShellState`) и переносится в ребёнка перед стартом и читается обратно после завершения
- `BatConfig` — конфигурация запуска: `max_depth`, `no_stdin_keys`, `no_log`, `fs` (FilesystemConfig), `time` (TimeConfig); `PumpFn` — колбэк неблокирующего pump'а (передан в `run_bat`)
- `Runner::exec_line()` — построчный разбор, встроенные команды (echo, cd, cls, goto, if errorlevel, if exist, set, pause, call, exit, rem, смена диска) в `commands.rs`/`flow.rs`; внешние (через `run_batch` для .BAT с проверкой глубины и `run_external` для .COM/.EXE) в `resolve.rs`/`exec.rs`
- Поиск команд в `resolve_command()`: текущий диск + CWD → PATH → программа; расширение добавляется только после имени (COM/EXE/BAT)
- Вход в BAT: `.bat`/`.cmd` интерпретируются в `src/app.rs` в ветке `is_bat()` (как в консольном `App::run()`, так и в графическом `App::run_with_graphics()`)
- Глубина вложенности BAT контролируется параметром `--max-call-depth` (1..=255, default 20); `Flow::Goto` возможен только вперёд и назад по меткам, `if_depth > 4` запрещён
- Дисплей передаётся по значению через `Option<&mut dyn Display>` — заимствование окна живёт только на время вызова (см. комментарии в `exec.rs` про явный re-borrow в `child_loop()`)

### Разработка для других систем

- Каждая система — отдельный крейт в `crate/`
- Должна реализовать базовый трейт `Cpu` или предоставить `step()`
- `load_rom()` / `load_cd_image()` / `load_class()` — загрузка контента
- `DosSystem` — основная интеграционная шина (x86 + DOS + будущие системы)

### Сборка и тестирование

```bash
cargo build
cargo test --workspace   # все тесты (468 passed / 0 failed; +4 ignored WRONG-BEHAVIOR в x86)
cargo test -p x86     # интеграционные тесты CPU (обвязка common/mod.rs, RUST_MIN_STACK не нужен)
cargo test -p dos     # loader/path/find/lfn/int21/open_search/fs_config тесты
cargo test -p bus     # PIC/PIT/Motherboard юнит-тесты
cargo test -p emu_config  # загрузка конфига (TOML/JSON, ошибки, environment-ключи)
cargo test -p emu_diag
cargo test -p emu_host    # FramePacer юнит-тесты (5)
cargo run Run test/test1
cargo run Run test/test2 --graphics
cargo run Run test/build.bat --graphics
cargo run Run app/XCOM/GO.COM --graphics -w C:\\XCOM
RUST_LOG=debug cargo run Run test/test1
```

- Тестовые DOS-программы живут в `test/` (исходники `.asm`) и в `app/test/` (собранные `.com`/`.exe`/`.bat`, см. `test/build.bat`)
- Скрипт прогона: `test.sh` (сборка + запуск всех целевых программ)
- Новые BAT-тесты: `test/chain.bat` (params, SET, errorlevel, CALL), `test/fail.bat` (errorlevel + goto + exit code), `test/build.bat` (TASM сборка в DOS), `test/recurce.bat` — рекурсия на глубину через `--max-call-depth`
- FPU-тесты: `test/test_fpu.asm` + юнит-тесты в `crate/x86/src/fpu/` (arith 59, convert 42, f80 12, state 19, control 4, esc 34)

### Соглашения

- Тайминг-модель (тактовая система): `timing.rs` → `Machine::add_cycles` → PIT-тики →
  IRQ0 → PIC → IVT (см. `docs/timing.md`). Бюджет кадра — такты `cpu_hz/fps`.
  НОВЫЙ код, зависящий от времени, должен использовать такты/`add_cycles`, а НЕ хост-таймеры (P4).
- Хост-FPS: единственное легальное `Instant` — `emu_host::FramePacer` (T0.1.8):
  `pacer.wait()` один раз в конце итерации хост-цикла (`App::run*`, `bat/runner/flow.rs`).
  НЕ использовать `thread::sleep`/`set_target_fps` для троттлинга.
- Даты/время DOS: единый `crate/dos/src/calendar.rs` — даты файлов (filesystem/find/time.rs), INT 21h/2Ah/2Ch,
  `parse_date`; НЕ писать свои циклы/деления эпохи→дата.
- EMS 4.0 (INT 67h) — в `crate/dos/src/interrupts/ems.rs`
- Прерывания: IVT инициализируется в `crate/dos/src/ivt.rs` — 256 векторов на трамплины
  `F000:0200..05FF` (4 байта, реальные инструкции). Нативный вектор → и ветка в
  `interrupts::dispatch`, И запись в `NATIVE_VECTORS` (паритет закреплён тестом).
  Механика кадра — `x86::instructions::system::push_frame` (R11); сервис — по gate.
  См. `docs/interrupts.md`.
- EXEC (INT 21h/AH=4Bh/AL=00 + AH=4Dh): `exec_program()` в `crate/dos/src/interrupts/dos/exec.rs`, жизненный цикл ребёнка — `start_child()`/`finish_child()` в `crate/dos/src/process.rs` (снимок родителя в `ParentSnapshot`, копирование command tail и FCB в PSP ребёнка, восстановление при завершении, тracer ребёнка в `logopcode_<имя>.txt`); `finalize_child_context()` + `init_program_flags()` — Entry-флаги IF=1 (AX..BP не обнуляются — ERRORS.md #33)
- Пути DOS: единый резолвер `filesystem/path.rs` (`split`/`walk`/`walk_alias`/`LastComponent`) — case-insensitive проход компонент + обратный поиск 8.3-алиаса; НЕ писать ручные case-insensitive циклы в новых местах
- 8.3-алиасы и DOS-атрибуты: `filesystem/attr.rs` (sidecar `<mount>/fs_attr.toml`, при read-only хосте — `./state/<диск>/`); алиас генерируется при первом листинге и персистится; служебные файлы (`fs_attr.toml`, `*.tmp`, `.rusn_write_probe`) невидимы гостю
- FindFirst: `filesystem::find_first()` возвращает `(search_id, FoundFile)`; DTA-хедер заполняется целиком, контексты ключуются по `search_id` (Б262); короткое имя в DTA — персистентный алиас (`name_83`)
- VBE — VESA BIOS Extensions: режимы 101h (640x480x256), 103h (800x600x256), 105h (1024x768x256), 112h (24-bit), LFB на 0xE0000000, банковский доступ через A0000
- Железо: PIC (8259A ×2 каскад), PIT (8254 полный), клавиатура (8042), VGA (CRTC, sequencer, DAC, attribute controller, graphics controller) — в `crate/bus/src/peripherals/`; PIT/PIC тактируются из `Motherboard::add_cycles` (не через `tick()`, не host-таймерами)
- Устройства DOS: `tty_write()` — пишет и в VRAM и в stdout (используется INT 21h/AH=02h,06h,09h,0Ah, INT 10h/AH=0Eh в текстовом режиме)
- Неблокирующий ввод: `suspend_for_key(vector)` (поле `suspended: Option<u8>` в system/construct.rs);
  ожидание — реальный цикл `sti;hlt;jmp -4` в стабе INT 16h (Q234=B), завершение — через
  `ivt::IRET_EPILOGUE` (общий IRET). Rust-idle-цикла для suspend в `step_frame` нет.
- SYSVARS/List of Lists: `init_sysvars()` в `crate/dos/src/system/sysvars.rs` (сегмент `60:0026`), INT 21h/AH=52h возвращает `sysvars_segment:offset`
- Окружение DOS: `EnvironmentConfig` в `crate/emu_config` (переменные PATH/COMSPEC/PROMPT; ключи нормализуются в верхний регистр, коллизии детерминированы — Б269/Б271), строится в PSP через `build_environment_block()` в `crate/dos/src/loader/psp.rs`; поиск программ по PATH в `resolve_program_path()` (src/app.rs), `resolve_for_open()` (filesystem.rs), `parse_search_path()` (`filesystem/path.rs`, используется app.rs/BAT)
- Конфигурация: единый владелец разбора — `crate/emu_config/src/load.rs` (T0.7.1): формат по содержимому (JSON при первом `{`, иначе TOML — Б99), ошибки — `ConfigError::{Io,Toml,Json}`; явный `-c FILE` при отсутствии/битости — фатально (Q143=B/Б102), без `-c` допустимо отсутствие `config.toml` (дефолты); `-w <d>:\…` переключает текущий диск (Б272). НЕ добавлять сторонние крейты разбора конфига.
- Ошибки: `Result<T, Box<dyn Error>>` в `src/`, `Result<T, String>` в `filesystem.rs`; коды выхода программы — `u8` (`App::run()`/`run_with_graphics()` возвращают `Result<u8, Box<dyn Error>>`, `main` завершается с кодом программы или 1 при ошибке эмулятора)

### Приоритетные направления

1. x86 real mode — корректность опкодов и флагов (осталось: BSF/BSR, IMUL 0F AF, AF в shift, eflag-форс бита 1)
2. Загрузчики EXE/COM — полная поддержка MZ и COM (e_maxep, обнуление Entry-регистров — ERRORS.md #33/#35)
3. DOS API — INT 21h/AH=00h-6Ch (остатки: 39h/3Ah/59h/71h-диспетчер), INT 2Fh, INT 33h (мышь), EXEC 4B00h (AL=01/03)
4. BAT-интерпретатор — echo/cd/cls/goto/if/set/pause/call/exit/rem, CALL :label на Этапе 4 не поддерживается
5. VGA — планарные режимы (0Dh/0Eh/10h/12h), DAC 18-bit палитра, sequencer/graphics controller, INT 10h (AH=00h–0Fh, 12h), курсор
6. Звук — реализация PC Speaker, SB, SB16, SB pro, UltraSound, Pro Audio Spectrum, Pro Audio Spectrum 16
7. Поддержка NES
8. Поддержка sega megadrive
9. VBE (VESA BIOS Extensions) — режимы 101h/103h/105h/112h, LFB, банкинг
10. x87 FPU — доводка трансцендентных, точность по test_fpu/test-наборам
11. Документация
12. Стабилизация

# rusn_dos — Мультисистемный эмулятор на Rust

rusn_dos — это мультисистемный эмулятор, написанный на Rust (edition 2024). Основная цель — эмуляция IBM PC-совместимых DOS-систем с полным процессором 80386+ и окружением DOS.

## Возможности

- **CPU**: 80386+ real mode, полный набор инструкций (300+ опкодов), ModRM с SIB, префиксы 0x66/0x67/REP/seg, флаги, SGDT/SIDT/LGDT/LIDT/SMSW/LMSW (начальные GDTR/IDTR limit = 0xFFFF), 32-bit LEAVE/NULL BOUND, AAA/AAS, корректный `inhibit_interrupts` (MOV SS/POP SS/STI), RDTSC → счётчик машины, idle-HLT (время идёт), **стоимость инструкций в тактах** (`x86/src/timing.rs`). Не реализованы: BSF/BSR, двухоперандный IMUL (0F AF)
- **x87 FPU**: программная эмуляция 80-битного расширенного формата (`crate/x86/src/fpu/`): `F80`, арифметика (FADD/FSUB/FMUL/FDIV/FSQRT, сравнения), конверсия (FILD/FIST/FSTP i16/i32/i64/f32/f64/BCD), состояние CW/SW/TOP/Tag, округление (4 режима), ESC-диспетчер D8–DF, #NM при CR0.EM/TS (см. [docs/x87-fpu.md](docs/x87-fpu.md))
- **Диагностика**: крейт `emu_diag` — единый отчёт об остановке (`StopReport` текст/JSON: регистры, префиксы, ModRM, FPU, порт, DOS), `StopKind`, форматы трассы; единая точка остановки `x86::stop` (replace halt-дублей)
- **DOS**: Загрузка COM/EXE (MZ), INT 21h (AH=00h-6Ch; реализованы 00h–4Fh, 50h–52h, 57h, 62h, 43h get/set атрибутов, 29h parse filename; не реализованы 39h/3Ah/59h/5Ch/71h-диспетчер), INT 2Fh, EXEC (AH=4Bh/4Dh) с восстановлением родителя через `ParentSnapshot`, SYSVARS/List of Lists (AH=52h), файловая система с несколькими дисками, устройства DOS (CON/NUL/COM/LPT/CLOCK$/EMMXXXX0), поиск файлов и программ по PATH. INT 33h (мышь) НЕ реализован
- **Long Filenames (8.3-алиасы)**: длинные имена хоста представляются гостю как персистентные короткие имена (`LONGFI~1.TXT`), алиасы и DOS-атрибуты файлов (AH=43h) хранятся в sidecar `<mount>/fs_attr.toml`; открытие/поиск по алиасу разрешает реальный файл. Файловый слой LFN готов; INT 21h/AH=71h (диспетчер) — нет (см. [docs/filesystem.md](docs/filesystem.md))
- **BAT-интерпретатор**: `.BAT`/`.CMD` уровня COMMAND.COM — echo, cd/cls/goto (вперёд и назад), `if errorlevel N`, `if exist`, set, pause, call, exit, rem, смена диска, раскрытие `%1`–`%9` и `%VAR%`, глубина вложенности через `--max-call-depth`; разбит на модули `bat/runner/{exec,commands,resolve,flow,types,util}`
- **EXEC**: INT 21h/AH=4Bh/AL=00 (запуск дочерних процессов из DOS-программ) + AH=4Dh (код возврата); жизнь ребёнка — `ProcessManager` в `crate/dos/src/process.rs` (`start_child`/`finish_child`, `ParentSnapshot`, тracer ребёнка в `logopcode_<имя>.txt`); регистры ребёнка (AX/BX/CX/DX/SI/DI/BP) не обнуляются — см. ERRORS.md #33
- **BIOS**: INT 10h (AH=00h–0Fh, 12h: видеорежимы, курсор, скроллинг, вывод символов, альтернативные функции), INT 16h (клавиатура), INT 15h (A20, расширенная память), INT 1Ah (BDA-часы: AH=00h read / AH=01h set), INT 08h/1Ch (таймер: BDA-тики 0x046C, цепочка INT 1Ch настоящей инструкцией, EOI через PIC)
- **Прерывания** (см. [docs/interrupts.md](docs/interrupts.md)): IVT-трамплины `F000:0200..05FF` реальными инструкциями (256 стабов), INT n всегда кладёт настоящий кадр (`push_frame`), нативные сервисы исполняются по gate (CS:IP == вход стаба), статус-флаги результата пишутся в кадр (Q235=B), возврат — настоящий IRET; неперехваченное исключение → `StopReport::ExceptionUnhandled`; INT1 (0xF1) — debug trap
- **Время/таймеры** (см. [docs/timing.md](docs/timing.md)): такты CPU `cycles`/`add_cycles` (Motherboard) → **PIT 8254** (полная эмуляция: каналы, режимы 0–5, latch, фронт IRQ0) → **PIC 8259A ×2** (каскад, ICW/OCW, EOI, приоритеты, spurious IRQ7) → IVT. Гостовые часы (INT 21h/2Ah-2Ch) — детерминированный режим (`[time] deterministic/fps/base_date`) или host-время; единый календарь `dos::calendar` (1980..2107, Hinnant); хост-кадрирование — `emu_host::FramePacer` (жёсткая сетка дедлайнов FPS, единственное легальное применение `Instant`)
- **EMS 4.0**: INT 67h (выделение/освобождение/маппинг страниц)
- **VGA**: Текстовый режим 80x25, Mode 13h (320x200x8), планарные режимы 0Dh/0Eh/10h/12h (16 цветов), DAC 18-bit палитра (256 цветов), VGA sequencer + graphics controller + CRTC + attribute controller, VBE (VESA BIOS Extensions: 640x480x256 / 800x600x256 / 1024x768x256 / 24-bit), порты 0x3C0-0x3DA, Input Status 1 (retrace timing), attribute flip-flop, рендеринг через minifb
- **Клавиатура**: 8042, Set 1 scancodes, буфер BIOS, prev_keys (только новые нажатия), неблокирующий ввод через стаб INT 16h (`sti; hlt; jmp $-4` — ожидание реальным гостевым циклом)
- **Окружение DOS**: переменные PATH/COMSPEC/PROMPT из `[environment]` в config.toml (или JSON-конфиге), блок окружения строится в PSP при загрузке; ключи нормализуются (регистронезависимый `get()`, детерминизм коллизий)
- **Конфигурация**: собственный загрузчик `emu_config::load` (вместо крейта `config`) — формат определяется по содержимому (JSON/TOML, Б99), типизованные ошибки `ConfigError`, `deny_unknown_fields` и валидация значений; явный `-c FILE` (отсутствие/битость — фатально), без `-c` — `config.toml`, при его отсутствии — дефолты; `-w d:\` переключает текущий диск (Б272); секции `[time]` (deterministic/fps/base_date), `[filesystem]` (open_search, tz_offset_minutes, attr_store), `[interrupts]` (базы PIC фиксированы 08h/70h)
- **MCB**: DOS Memory Control Block — выделение/освобождение/изменение блоков памяти, коалесценция соседних свободных блоков; `init_sysvars()` инициализирует SYSVARS (List of Lists) в `60:0026`
- **Графическое окно**: minifb, 60 FPS, маппинг клавиш
- **Stdin Bridge**: crossterm raw-mode опрос клавиатуры через stdin в консольном режиме, маппинг US scancodes

## Быстрый старт

```bash
cargo build
cargo run Run test/test1
cargo run Run test/test2 --graphics
cargo run Run test/build.bat --graphics      # TASM-сборка внутри DOS
cargo run Run app/XCOM/GO.COM --graphics -w C:\\XCOM
RUST_LOG=debug cargo run Run test/test1
```

## Структура проекта

```
├── crate/
│   ├── bus/          # Трейты (Machine, Cpu, Display, Peripheral) + Motherboard + PIC/PIT/VGA/Keyboard
│   │   └── peripherals/video/  # VGA — core, dac, planar, render, peripheral, vbe, types
│   ├── x86/          # 80386+ CPU (регистры, флаги, ModRM, декодер) + x87 FPU (fpu/)
│   │   ├── instructions/  # alu/ (core, util, eval, inst, bcd, incdec, group), mov/ (rm, imm, str_ops), bit, shift, control, exchange, group, stack, system/ (control, flags, interrupt, io, misc, regs)
│   │   ├── fpu/          # x87 — f80, arith/ (types, util, basic, cmp, integer), convert/ (int, float, bcd), state/ (tag, fpu), control, esc/ (d8, d9, dc, dd, misc)
│   │   └── stop.rs       # единая точка фатальной остановки (StopReport → emu_diag)
│   ├── emu_diag/     # Лист-крейт диагностики: StopKind, StopReport (текст/JSON), TraceFormat/StopFormat
│   ├── emu_host/     # Хостовый слой: FramePacer (кадрирование хост-цикла, единственное легальное Instant)
│   ├── dos/          # DOS-слой (загрузчики, BAT-интерпретатор, INT 21h/10h/16h/67h, EMS, MCB, файловая система)
│   │   ├── bat/          # BAT-интерпретатор уровня COMMAND.COM
│   │   │   └── runner/   # exec, commands, resolve, flow, types, util
│   │   ├── interrupts/dos/  # dispatch, console, file_ops, dir, find, memory, exec, misc
│   │   ├── loader/      # com_loader, exe_loader, exe_header, psp, mod
│   │   ├── filesystem/  # mod, types, path, device, find, search, attr (8.3-алиасы + атрибуты)
│   │   └── process.rs   # ProcessManager (EXEC: start_child/finish_child, ParentSnapshot)
│   ├── emu_config/   # Типы конфигурации (включая EnvironmentConfig, CpuConfig) + загрузчик load.rs (TOML/JSON)
│   ├── gui/          # Графическое окно (minifb)
│   ├── nes/          # (заглушка)
│   ├── megadrive/    # (заглушка)
│   ├── snes/         # (заглушка)
│   ├── jvm/          # (заглушка)
│   ├── saturn/       # (заглушка)
│   └── dreamcast/    # (заглушка)
├── src/              # Точка входа (clap CLI), конфигурация, монтирование дисков, stdin_bridge, маршрутизация .BAT
├── docs/             # Документация (architecture, bus, config, dos-api, filesystem, build, porting, timing, testing, …)
├── test/             # Тестовые DOS-программы (.asm) и .BAT
├── app/              # Монтируется как диск C: (примеры: XCOM, biing, TASM, test)
├── test.sh           # Скрипт прогона целевых программ
└── config.toml       # Конфигурация эмулятора
```
## Текущее состояние (19.12.2026)

- `rusn_dos Win` и запуск без подкоманды — открывают окно (run_window реализован); `--mount X=PATH[,ro|rw]` работает через `App::upsert_mount()`
- PIT 8254 и PIC 8259A ×2 — полноценная эмуляция (такты CPU → PIT → IRQ0 → PIC → IVT); гостовые часы и календарь — единые (docs/timing.md)
- Прерывания: IVT-трамплины (стабы реальными инструкциями), INT n → настоящий кадр, нативные сервисы по gate, флаги результата в кадре (Q235=B), неперехваченные исключения → отчёт; INT1 — debug trap (docs/interrupts.md)
- Хост-цикл кадрируется `emu_host::FramePacer` (T0.1.8) — жёсткая сетка дедлайнов FPS
- BSF/BSR, IMUL 0F AF — не реализованы (см. docs/x86.md и ERRORS.md); INT1, AAA/AAS, SHLD/SHRD UB, inhibit_interrupts, RDTSC, INT 1Ah/01h — исправлены
- x87 FPU: базовая арифметика/конверсия; трансцендентные не реализованы (docs/x87-fpu.md)
- LFN: файловый слой готов (персистентные 8.3-алиасы, AH=43h get/set), INT 21h/AH=71h — не подключён (docs/filesystem.md)
- INT 33h (мышь) не реализован
- Конфиг: TOML/JSON по содержимому, ошибки фатальны, `deny_unknown_fields`, `[time]`, TZ, базы PIC; `-w d:\` переключает диск — docs/config.md
- Сводка ошибок по состоянию кода — в `ERRORS.md`, сводный статус — в `STATUS.md`

## Конфигурация

Эмулятор настраивается через `config.toml` (по умолчанию) или любой файл, переданный в `-c <FILE>`.
Формат определяется по содержимому: файл, начинающийся с `{`, — JSON (пример `config.json`),
иначе — TOML. Полное описание — в [`docs/config.md`](docs/config.md).

```toml
title = "Biing!"

[resolution]
width = 1024
height = 768

[machine]
a20_enable = false
ems = false
dpmi = false

[video]
type = "vga"
available_types = ["vga", "svga"]

[environment]
PATH = "C:\\;C:\\TASM\\BIN"
COMSPEC = "C:\\COMMAND.COM"
PROMPT = "$P$G"

[sound]
type = "pc_speaker"
available_types = ["pc_speaker", "sb16"]

[[drivers]]
letter = "C"
path = "./app"
read_only = false

[[drivers]]
letter = "Z"
path = "/tmp/mgk/"
read_only = true

[[drivers]]
letter = "D"
path = "./test2"
read_only = false
```

## CLI

```bash
rusn_dos [OPTIONS] <SUBCOMMAND>

SUBCOMMANDS:
  Run <PROGRAM> [--startdir <DIR>] [--workdir <DIR>] [--] [<args>...]
  Win [--workdir <DIR>]

OPTIONS:
  -c, --config <FILE>        Путь к конфигу (TOML или JSON; формат по содержимому).
                             Если не задан — читается config.toml; при его отсутствии — дефолты.
      --no-log               Отключить трассировку опкодов
      --graphics             Включить графическое окно
      --no-stdin-keys        Не читать stdin как клавиши (headless)
      --mount <X=PATH[,ro|rw]>  Монтирование диска (добавить/перезаписать; R= — разрешение резервной буквы)
      --max-call-depth <N>   Лимит глубины CALL в BAT-файлах (1..=255) [default: 20]
      --log-format <FMT>     Формат трассы (default|fixed|dosbox|json)
      --stop-format <FMT>    Формат отчёта об остановке (text|json)
```

Примечания:
- `-s/--startdir` и `-w/--workdir` — параметры подкоманды `Run` (не глобальные).
- `-c` опционален: без него читается `config.toml` (а при отсутствии файла — встроенные дефолты).
  Явно указанный отсутствующий/битый конфиг — фатальная ошибка (exit code 1).
- Формат конфига определяется содержимым: файл, начинающийся с `{`, разбирается как JSON, иначе
  как TOML (см. `docs/config.md`).
- `-w d:\` / `-w d:\dir` делает диск `D:` текущим (не просто задаёт его CWD).
- `--mount` применяется до валидации через `App::upsert_mount()`, формат `X=PATH` или `X=PATH,ro|rw`.
- `rusn_dos Win` и запуск без подкоманды открывают окно лаунчера (пустой цикл событий).

Коды выхода:
- `0` — успешное завершение программы (код выхода DOS-программы)
- `1` — ошибка эмулятора (CLI, конфиг, путей, валидации `--max-call-depth`)
- `70` — фатальная остановка эмулятора (`emu_diag::EXIT_EMULATOR_STOP`; пробел реализации)
- `код программы` — код выхода DOS-программы (процесс завершается через `process::exit`)
- `101` — паника Rust

## Документация

- [Архитектура](docs/architecture.md)
- [Список инструкций x86](docs/x86.md)
- [x87 FPU](docs/x87-fpu.md)
- [Время и такты: CPU timing → PIT → PIC → гостовые часы](docs/timing.md)
- [Прерывания: IVT-трамплины, gate, IRET-механика](docs/interrupts.md)
- [Диагностика](docs/diagnostics.md) (emu_diag: StopReport/трассировка)
- [Трейты и шина](docs/bus.md)
- [DOS API reference](docs/dos-api.md)
- [Файловая система: диски, пути, FindFirst, 8.3-алиасы (LFN), атрибуты](docs/filesystem.md)
- [Сборка и настройка](docs/build.md)
- [Конфигурация](docs/config.md)
- [Тестирование](docs/testing.md)
- [Портирование](docs/porting.md)
- [Статус зрелости крейтов](ALFA.md)
- [Цели и приоритеты](GOALS.md)
- [Статус проекта](STATUS.md)
- [План развития](TODO.md)
- [Известные ошибки](ERRORS.md)
- [Дизайн](DESIGN.md)
- [Проектная память](MEMORIES.md)
- [Памятка для агентов](AGENTS.md)

## Тестирование

```bash
cargo test --workspace           # все тесты (468 passed / 0 failed; +4 ignored WRONG-BEHAVIOR в x86)
cargo test -p x86                # Тесты CPU (RUST_MIN_STACK НЕ нужен; обвязка crate/x86/tests/common/mod.rs)
cargo test -p dos                # loader/path/find/lfn/int21/open_search/fs_config тесты
cargo test -p bus                # PIC/PIT/Motherboard юнит-тесты
cargo test -p emu_config         # загрузка конфига (TOML/JSON, ошибки, environment-ключи)
cargo test -p emu_host           # FramePacer юнит-тесты
cargo run Run test/chain.bat --graphics hello
cargo run Run test/fail.bat --graphics
cargo run Run test/recurce.bat --graphics --max-call-depth 3   # проверка лимита глубины
./test.sh                        # Прогон целевых программ (build + run, диски C: и Z:)
```

## Лицензия

MIT

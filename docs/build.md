# Build — Сборка, настройка и запуск

## Системные требования

- Rust toolchain (edition 2024): `rustup show` — используйте nightly или stable с поддержкой edition 2024.
- Cargo (поставляется с Rust).

### Зависимости

- **minifb** — для графического окна (зависимость `crate/gui`). На Linux требует `libxkbcommon-dev`, `libwayland-dev` или `libxcb`; на macOS — AppKit (встроен); на Windows — GDI (встроен).
- Остальные зависимости управляются через Cargo.

## Сборка

```bash
# Стандартная сборка
cargo build

# Оптимизированная сборка
cargo build --release

# Только конкретный крейт
cargo build -p x86
cargo build -p dos
cargo build -p bus
```

## Тестирование

```bash
# Все тесты (451 passed / 0 failed; +5 ignored WRONG-BEHAVIOR в x86).
# ВАЖНО: cargo test в корне запускает только бинарник rusn_dos;
# для полного прогона workspace используйте --workspace.
cargo test --workspace

# Только x86 CPU (RUST_MIN_STACK не нужен — обвязка tests/common/mod.rs)
cargo test -p x86

# Только DOS (loader/path/find/lfn/int21/open_search)
cargo test -p dos

# Конфигурация (TOML/JSON, ошибки, environment-ключи)
cargo test -p emu_config

# Диагностика
cargo test -p emu_diag

# С логами
RUST_LOG=debug cargo test --workspace

# Линтер
cargo clippy --workspace

# Форматирование
cargo fmt
```

## Запуск DOS-программ

```bash
# Без графики (только stdout)
cargo run Run test/simple.com

# С графическим окном
cargo run Run test/simple.exe --graphics

# С отладчиком — трассировка опкодов
RUST_LOG=debug cargo run Run test/simple.com

# С указанием рабочей директории (DOS-вид, например для -w c:\\xcom)
cargo run Run test/prog.exe -w c:\\xcom

# С альтернативным конфигом (TOML или JSON — формат по содержимому)
cargo run Run test/prog.exe -c myconfig.toml
cargo run Run test/prog.exe -c myconfig.json

# Без опроса stdin как клавиатуры
cargo run Run test/simple.com --no-stdin-keys

# С аргументами для DOS-программы
cargo run Run test/prog.exe -- arg1 arg2

# Лимит глубины вложенных CALL в .BAT
cargo run Run test/recurce.bat --graphics --max-call-depth 3
```

## CLI

```
Usage: rusn_dos [OPTIONS] <COMMAND>

Commands:
  Run   Запуск DOS-программы
  Win   Запуск в оконном режиме (пустой цикл событий; реализован)

Options:
  -c, --config <FILE>        Путь к конфигу (TOML или JSON, формат по содержимому).
                             Опционален: без него читается config.toml, при отсутствии — дефолты
      --no-log               Отключить трассировку опкодов
      --graphics             Включить графическое окно
      --no-stdin-keys        Не читать stdin как клавиши (headless)
      --mount <X=PATH[,ro|rw]>  Монтирование диска: добавить/перезаписать диск из CLI
      --max-call-depth <N>   Лимит глубины CALL в батчах [default: 20]
      --log-format <FMT>     Формат трассы (default|fixed|dosbox|json)
      --stop-format <FMT>    Формат отчёта об остановке (text|json)

Run usage: rusn_dos Run <PROGRAM> [-s <DIR>] [-w <DIR>] [OPTIONS] [-- <args>...]
  -s, --startdir <DIR>   Поиск программы [default: ./]
  -w, --workdir <DIR>    DOS-рабочая директория [default: ./]
                         (явный диск: d:\ или d:\dir — переключает ТЕКУЩИЙ диск, Б272)

Win usage: rusn_dos Win [-w <DIR>] [OPTIONS]
```

Примечания:
- `run_window()` (`Commands::Win` и запуск без подкоманды) — реализован (окно + pump_events).
- `--mount X=PATH[,ro|rw]` обрабатывается через `App::upsert_mount()`; `R=` трактуется
  как явное разрешение зарезервированной буквы R: (`mount_system`).
- Конфиг: формат определяется содержимым — файл, начинающийся с `{`, разбирается как JSON,
  иначе как TOML (Б99). Явно указанный отсутствующий/битый `-c FILE` — фатальная ошибка (exit code 1,
  Q143=B, Б102). Подробности — `docs/config.md`.

Коды выхода (src/main.rs):
- `0` — успешное завершение программы
- `1` — ошибка эмулятора (CLI, конфиг, путей, валидации `--max-call-depth`)
- `70` — фатальная остановка эмулятора (`emu_diag::EXIT_EMULATOR_STOP`)
- `<код программы>` — код выхода DOS-программы (после `run_main()` вызывается `process::exit`)
- `101` — паника Rust

## Конфигурация (config.toml / config.json)

Конфиг может быть в TOML или JSON — формат определяется содержимым (файл, начинающийся с `{`, —
JSON), см. `docs/config.md`. Ошибки разбора/отсутствия явно заданного файла — фатальны.

```toml
config_version = 2
title = "Biing!"          # Заголовок окна

[cpu]
model = "i486dx2"         # частота модели задаёт бюджет кадра (cpu_hz/fps)
fpu = true

[machine]
memory_kb = 15360
a20_enable = false        # A20 gate (false = wrapping on)
ems = false               # EMS 4.0 enable
dpmi = false              # DPMI host enable
#disable_change_flags = ["a20_enable", "ems"]  # Блокировка изменения флагов из программ

[video]
type = "vga"
available_types = ["vga", "svga"]
width = 1024              # Размер ИГРОВОГО окна (Q162=A)
height = 768
scale = 3

[filesystem]
open_search = "none"      # none|append — искать «голые» имена по PATH
tz_offset_minutes = 0     # сдвиг TZ для DOS-дат/времени (±1440)
attr_store = "auto"       # auto|off — sidecar fs_attr.toml

[time]
deterministic = true      # время = эпоха + такты/hz (иначе host-время)
fps = 60                  # бюджет кадра
#base_date = "1994-01-01" # стартовая эпоха (YYYY-MM-DD, 1980..2107)

[interrupts]
pic_master_base = 8       # фиксировано (08h); иное значение — ошибка валидации
pic_slave_base = 112      # фиксировано (70h)

[environment]
PATH = "C:\\;C:\\TASM\\BIN"
COMSPEC = "C:\\COMMAND.COM"
PROMPT = "$P$G"

[sound]
type = "pc_speaker"
available_types = ["pc_speaker", "sb16", "sb", "ultrasound", "pas", "pas16"]

[[drivers]]
letter = "C"              # Буква диска
path = "./app"            # Путь к каталогу на хосте
read_only = false         # Только чтение

[[drivers]]
letter = "Z"
path = "/tmp/mgk/"
read_only = true

[[drivers]]
letter = "D"
path = "./test2"
read_only = false
```

### Секция `[environment]`

Переменные окружения DOS (`EnvironmentConfig` из `crate/emu_config`). **PATH** — список каталогов (через `;`) для поиска .COM/.EXE/.BAT при запуске и для открытия «голых» имён (INT 21h/AH=3Dh). **COMSPEC** / **PROMPT** — стандартные переменные MS-DOS. Блок окружения строится в PSP при загрузке через `build_environment_block()`.

### Драйверы дисков

Каждый `[[drivers]]` маппит букву DOS-диска на каталог на хосте:

- `letter` — буква диска (A-Z, регистронезависимая).
- `path` — путь к каталогу (относительный или абсолютный).
- `read_only` — если `true`, файлы не создаются и не изменяются.

Диск C: по умолчанию должен быть определён (многие программы ожидают его наличие).

## Структура проекта

```
├── crate/
│   ├── bus/          # Трейты + Motherboard + PIC/PIT/VGA/Keyboard
│   ├── x86/          # 80386+ CPU (регистры, флаги, все инструкции) + x87 FPU (fpu/)
│   ├── emu_diag/     # Диагностика: StopReport/TraceFormat/StopFormat (лист-крейт)
│   ├── dos/          # DOS-оболочка (INT 21h, BIOS, EMS, MCB, FS, BAT, EXEC)
│   ├── gui/          # Графическое окно (minifb)
│   ├── emu_config/   # Типы конфигурации (Resolution, MachineConfig и др.)
│   ├── nes/          # NES (заглушка)
│   ├── megadrive/    # Sega Mega Drive (заглушка)
│   ├── snes/         # SNES (заглушка)
│   ├── jvm/          # Java VM (заглушка)
│   ├── saturn/       # Sega Saturn (заглушка)
│   └── dreamcast/    # Sega Dreamcast (заглушка)
├── src/              # Точка входа (clap CLI)
├── docs/             # Документация
├── test/             # Тестовые DOS-программы (+ test_fpu.asm)
├── app/              # Монтируется как диск C:
└── config.toml       # Пример конфигурации
```

## Документация (docs/)

- [Архитектура](docs/architecture.md)
- [x86 Instructions](docs/x86.md) · [x87 FPU](docs/x87-fpu.md) · [Время и такты](docs/timing.md)
- [Диагностика](docs/diagnostics.md)
- [Трейты и шина](docs/bus.md)
- [DOS API](docs/dos-api.md)
- [Файловая система: пути, FindFirst, 8.3-алиасы, атрибуты](docs/filesystem.md)
- [Конфигурация: форматы, ошибки, environment, диски, workdir](docs/config.md)
- [Тестирование](docs/testing.md)
- [Портирование](docs/porting.md)
- Корневые: `AGENTS.md`, `CHANGELOG.md`, `DESIGN.md`, `ERRORS.md`, `GOALS.md`, `MEMORIES.md`, `README.md`, `SKILL.md`, `STATUS.md`, `TODO.md`, `ALFA/BETA/PREALFA.md`

## Профили сборки

```toml
# .cargo/config.toml (рекомендуемые настройки для разработки)
[profile.dev]
opt-level = 1          # Ускоряет тесты, не замедляя компиляцию
debug = true

[profile.release]
opt-level = 3
lto = true
codegen-units = 1
```

## Переменные окружения

- `RUST_LOG=info|debug|trace` — уровень логирования.
- `RUST_BACKTRACE=1` — печать стека при панике.

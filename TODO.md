# TODO.md — План развития эмулятора rusn_dos

## Легенда

- `[ ]` — не начато
- `[~]` — в процессе
- `[x]` — готово
- `[!]` — требует исправления/переписывания

## 1. Ядро x86 — Исправление ошибок

- `[x]` IP — сделать 32-битным (`eip`), убрать ограничение `u16`
- `[x]` Регистры — enable `eip` getter/setter, закомментированные в `registers.rs`
- `[x]` `mov_ax_address` (0xA1) / `mov_address_ax` (0xA3) — НЕ dead code, реализованы в `mov/imm.rs`, вызываются из executor. Устаревший пункт — проверено 03.11.2026.
- `[x]` SGDT/SIDT — реализованы (пишут limit+base в память) в `system/control.rs`; начальные GDTR/IDTR лимиты = 0xFFFF (исправлено 11.2026)
- `[x]` RCL/RCR/SHLD/SHRD UB — исправлено: `shift.rs` на u128, `double_shift()` c no-op при count=0/>width (bit.rs)
- `[x]` AAA (0x37) и AAS (0x3F) — РЕАЛИЗОВАНЫ в `alu/bcd.rs`
- `[x]` `inhibit_interrupts` — shadow-механизм работает корректно (MOV SS/POP SS/STI подавляют прерывания ровно на следующую инструкцию)
- `[ ]` BSF (0F BC) / BSR (0F BD) — НЕ реализованы (halt через StopKind::Opcode0F)
- `[ ]` IMUL двухоперандный (0F AF) — НЕ реализован (только 3-операндные 69/6B)
- `[!]` INT 08h — PIT не эмулирует реальный счётчик, таймер на wall-clock
- `[!]` INT1 (0xF1) — заглушка (`halted = true`)
- `[!]` WAIT (0x9B) — заглушка (no-op), не эмулирует FSTSW/FNSTSW

## 2. Флаги — Проверка и доработка

- `[x]` DAA/DAS — OF undefined на реальном x86, сохранение старого OF корректно
- `[x]` INC/DEC — AF проверен для всех ширин (u8/u16/u32 через inc_width/dec_width/group_fe)
- `[x]` NEG — AF устанавливается корректно (value & 0x0F != 0) для всех ширин
- `[x]` AAM/AAD — реализованы, SF/ZF/PF по результату, CF/OF/AF сохраняются
- `[x]` AAA/AAS — реализованы в `alu/bcd.rs` (без тестов — добавить)

## 2.5. x87 FPU

- `[x]` Модуль `crate/x86/src/fpu/` — F80 (80 бит), arith, convert, state, control, esc
- `[x]` Базовые арифметические операции: FADD/FSUB/FMUL/FDIV/FSQRT/FNEG/FABS, сравнения (FCOM/FTST/FUCOM)
- `[x]` Конверсия: FILD/FIST/FSTP i16/i32/i64/f32/f64, BCD
- `[x]` Состояние: CW/SW/TW/TOP, #NM при CR0.EM/TS, маскируемые флаги; необработанные ESC → `StopKind::FpuEsc`
- `[ ]]` Контрольные инструкции FSTCW/FSTSW/FNSTSW, FINIT — точная проверка по тестовым наборам
- `[ ]` Трансцендентные (FSIN/FCOS/FPTAN/FPATAN/F2XM1/FYL2X) — при необходимости для DOS-приложений

## 3. DOS — Доработка API

- `[x]` INT 21h / AH=01h — использует буфер клавиатуры с suspend/resume
- `[x]` INT 21h / AH=06h — DL=0xFF проверяет буфер клавиатуры
- `[x]` INT 10h / AH=0Eh — пишет в видеопамять через write_tty() (текстовый режим)
- `[x]` INT 10h / AH=00h — был сломан копипастой (читал клавиатуру вместо установки режима), исправлено
- `[x]` INT 10h / AH=02h — установка позиции курсора
- `[x]` INT 10h / AH=01h — установка формы курсора
- `[x]` INT 16h / AH=00h — использует suspend_for_key (ожидание клавиши)
- `[x]` FindFirst/FindNext — DTA настраивается через AH=1Ah
- `[x]` INT 21h / AH=1Ah — Set DTA реализован
- `[x]` INT 21h / AH=44h — IOCTL (AL=00h: Get Device Information)
- `[x]` INT 21h / AH=19h — возвращает C: (OK, hardcoded для однодисковой системы)
- `[x]` INT 21h / AH=47h — get current directory — реализован
- `[x]` 8.3 имена в DTA — правильный space-padding через format_83()
- `[x]` stdin/stdout/stderr хендлы 0-4 как device-файлы (CON, AUX, PRN)
- `[x]` INT 21h / AH=0Ah — buffered input (с suspend/resume)
- `[x]` INT 21h / AH=02h, AH=06h, AH=09h, AH=0Ah — вывод через tty_write() в VRAM + stdout
- `[x]` INT 21h / AH=3Fh — чтение из CON (handle=0) через клавиатурный буфер
- `[x]` INT 21h / AH=07h — direct char input, no echo (blocking, no Ctrl+C)
- `[x]` INT 21h / AH=08h — char input, no echo (blocking, with Ctrl+C → INT 23h)
- `[x]` INT 21h / AH=2Ah — get system date
- `[x]` INT 21h / AH=2Ch — get system time
- `[x]` INT 21h / AH=38h — get country info (GET/SET, текущий code = 1/USA)
- `[x]` INT 21h / AH=33h — break check (get/set/swap), boot drive, версия DOS 6.22
- `[x]` INT 21h / AH=57h — get/set file date-time (включая AL=02/04 access/create и AL=03/05 set no-op)
- `[x]` INT 21h / AH=4B00h — EXEC (загрузка дочерних процессов через `ProcessManager::start_child()`/`finish_child()`)
- `[x]` INT 21h / AH=4Dh — получить код возврата ребёнка
- `[x]` INT 21h / AH=50h/51h/62h — Set/Get PSP (два геттера — 51h и 62h)
- `[x]` INT 21h / AH=52h — Get List of Lists (SYSVARS, инициализируется `sys.init_sysvars()` в loader/mod.rs)
- `[x]` INT 21h / AH=29h — parse filename (FCB): полный разбор диска/имени/расширения, флаги AL, `*`→`?` (28.11.2026)
- `[x]` INT 21h / AH=43h — get/set file attributes: AL=00 (get), AL=01 (set через sidecar `fs_attr.toml`) (28.11.2026)
- `[~]` INT 21h / AH=71h — long filename (LFN) API: **файловый слой готов** (персистентные 8.3-алиасы, открытие/поиск по ним), диспетчер не подключён
- `[ ]` INT 21h / AH=39h — MKDIR
- `[ ]` INT 21h / AH=3Ah — RMDIR
- `[ ]` INT 21h / AH=59h — get extended error
- `[ ]` INT 21h / AH=4B01h — EXEC load-only (возвращает CF=1/AX=1)
- `[ ]` INT 21h / AH=4B03h — EXEC overlay (возвращает CF=1/AX=1)
- `[ ]` INT 21h / AH=5Ch — file locking
- `[ ]` INT 33h — мышь (не реализован; в README это было ошибочно отмечено как break-check)

## 3.5. Файловая система: 8.3-алиасы, атрибуты, поиск

- `[x]` Персистентные 8.3-алиасы длинных имён (`LONGFI~1.TXT`) — `filesystem/attr.rs` (28.11.2026)
- `[x]` Sidecar `<mount>/fs_attr.toml` (атрибуты + алиасы), атомарная запись, merge при внешнем изменении
- `[x]` Открытие/поиск по алиасу: `host_name_for_alias()`, `walk_alias()` (case-insensitive + обратный поиск)
- `[x]` INT 21h/AH=43h: get/set атрибутов (set — в sidecar), hidden-фильтр FindFirst
- `[x]` DTA-хедер FindFirst полностью (drive/шаблон/attr/search_id), контексты по `search_id` (Б262)
- `[ ]` INT 21h/AH=71h — подключить LFN-функции диспетчера к готовому файловому слою
- `[ ]` MKDIR/RMDIR (39h/3Ah) — требуются для установщиков
- `[ ]` ATTRIB-совместимость с реальным DOS (сверка битов на DOSBox)

## 4. Периферия — Рефакторинг в плагинную систему

### 4.1. Звук (Plugin: Audio)

- `[ ]` PC Speaker — генерация прямоугольных импульсов, порт 0x61
- `[ ]` Sound Blaster 16 (DSP) — порты 0x220-0x22F, DMA
- `[ ]` OPL2/3 (AdLib/FM синтез) — порты 0x388-0x389
- `[ ]` Микширование и вывод через CPAL/CPAL

### 4.2. Видео (Plugin: Video)

- `[x]` Текстовый режим 80×25 — OK
- `[x]` Mode 13h (320×200×8) — OK
- `[x]` VGA Input Status 1 (порт 0x3DA) — эмуляция retrace тайминга
- `[x]` Attribute Controller flip-flop — сброс при чтении 0x3DA
- `[x]` VGA CRTC — полная эмуляция портов 0x3D4/0x3D5
- `[x]` VGA Attribute Controller — порт 0x3C0/0x3C1, flip-flop, palette mapping
- `[x]` VGA DAC — полная 18-bit палитра (256 цветов)
- `[x]` VGA sequencer — порты 0x3C4/0x3C5
- `[x]` VGA graphics controller — порты 0x3CE/0x3CF
- `[x]` Режимы 12h (640×480×16), 10h (640×350×16)
- `[x]` SVGA (VBE) — VESA BIOS Extensions: режимы 101h, 103h, 105h, 112h; LFB, bank switching
- `[ ]` CGA/EGA backwards compatibility
- `[ ]` Оконный GUI-масштабатор с фильтрами (CRT-шаблоны, xBRZ, scale2x)

### 4.3. Ввод (Plugin: Input)

- `[x]` Клавиатура (8042, Set 1 scancodes) — базовая
- `[ ]` Мышь (INT 33h, PS/2)
- `[ ]` Джойстик (Gameport 0x201)
- `[ ]` Поддержка геймпадов через gilrs

### 4.4. Дисковая подсистема (Plugin: Storage)

- `[ ]` INT 13h — BIOS disk services (CHS/LBA)
- `[ ]` Образы дискет (IMG/IMA) — 360KB, 720KB, 1.2MB, 1.44MB
- `[ ]` Образы HDD — VHD, raw images
- `[ ]` CD-ROM — ISO-образы, MSCDEX (INT 2Fh / 15h)
- `[ ]` IDE Controller — порты 0x1F0-0x1F7, PIO/DMA

### 4.5. Сеть (Plugin: Network)

- `[ ]` NE2000 / RTL8029 — эмуляция через TAP/TUN
- `[ ]` Packet Driver API (INT 61h / 66h)
- `[ ]` Winsock / TCP/IP стек (для Win95)
- `[ ]` HTTP-прокси для ретро-браузеров

### 4.6. Таймеры (Plugin: Timers)

- `[!]` PIT (8253) — текущая заглушка на wall-clock при port_read, нужна полноценная счётная эмуляция
- `[ ]` RTC (MC146818) — CMOS RAM, порты 0x70/0x71
- `[ ]` HPET / ACPI — для Windows-гостевых ОС

## 4.7. Диспетчер остановок (emu_diag)

- `[x]` Крейт `emu_diag`: `StopKind`, `StopReport` (текст/JSON, снапшоты regs/prefixes/modrm/fpu/port/dos), `TraceFormat` (default/dosbox/json/fixed), `StopFormat`
- `[x]` `x86::stop` — единая точка остановки (`build`/`finish`/`halt`/`halt_modrm`)
- `[ ]` Форматы трассы DosBox/JSON — заглушки (`is_stub() == true`), полная реализация T2.4
- `[ ]` Управление форматом/стоп-отчётом через CLI/конфиг (`TraceFormat`/`StopFormat` пока не проброшены в clap)

## 5. Плагинная архитектура

- `[ ]` Создать трейт `Plugin` в `bus` с методами `init()`, `tick()`, `port_read/write()`, `mem_read/write()`
- `[ ]` Registry плагинов — загрузка из конфига, инициализация, вызов tick()
- `[ ]` Опциональная компиляция — feature flags: `audio`, `video`, `storage`, `network`
- `[ ]` Отключаемые модули — минимальная сборка без GUI, звука, сети
- `[ ]` Hot-reload плагинов (через dlopen) — возможно, но не приоритет

## 6. BAT-интерпретатор (COMMAND.COM уровень)

- `[x]` Модуль `crate/dos/src/bat/runner/` — подкаталог с модулями `exec.rs`, `commands.rs`, `resolve.rs`, `flow.rs`, `types.rs`, `util.rs` (вариант B: каждый ребёнок в свежем `DosSystem`)
- `[x]` `ShellState` — CWD по дискам, текущий диск, env, echo, errorlevel
- `[x]` Встроенные: echo, cd/chdir, cls, goto, if errorlevel N, if exist, set, pause, call, exit, rem, смена диска
- `[x]` Раскрытие `%0`–`%9`, `%VAR%`, `%%`→`%`, `@`-подавление эха
- `[x]` `--max-call-depth` (1..=255, default 20), глубина `if` ≤ 4
- `[x]` `resolve_command()` — поиск COM/EXE/BAT: cwd → PATH → программа
- `[x]` `pause` в консоли (pump) и в графике (poll_keys окна); `PumpFn` для неблокирующего pump'а из BAT
- `[ ]` CALL :label (подпрограммы) — на Этапе 4 не поддерживается (печатает сообщение)
- `[ ]` FOR, SHIFT, ERRORLEVEL как переменная, `if defined VAR`
- `[ ]` `set /a`, `set /p` (арифметика/ввод)
- `[ ]` `choice`, `fsubst`, `path`, `prompt` встроенные

## 7. Другие системы — Заглушки и начало реализации

### 7.1. NES
- `[~]` Заглушка
- `[ ]` Процессор 6502
- `[ ]` PPU (2C02)
- `[ ]` APU (5 каналов)
- `[ ]` Мапперы (MMC1, MMC3, NROM, UNROM)

### 7.2. Sega Mega Drive
- `[~]` Заглушка
- `[ ]` Процессор Motorola 68000
- `[ ]` CPU Z80 (сопроцессор)
- `[ ]` VDP (видео)
- `[ ]` YM2612 (FM + PSG)

### 7.3. SNES
- `[~]` Заглушка
- `[ ]` CPU 65816
- `[ ]` PPU1/PPU2
- `[ ]` SPC700 + DSP

### 7.4. Java Virtual Machine
- `[~]` Заглушка (запуск .class/.jar)
- `[ ]` Интерпретатор байткода (256 опкодов)
- `[ ]` Класс-лоадер из class/jar файлов
- `[ ]` GC (Mark&Sweep или generational)
- `[ ]` Native-интерфейс для вызова API эмулятора

### 7.5. Sega Saturn
- `[~]` Заглушка
- `[ ]` Dual SH-2 SMP
- `[ ]` VDP1 + VDP2
- `[ ]` SCU + DSP

### 7.6. Sega Dreamcast
- `[~]` Заглушка
- `[ ]` SH-4 CPU
- `[ ]` PowerVR2 (CLX2)
- `[ ]` GD-ROM
- `[ ]` AICA звук

## 8. Консольный ввод (Stdin Bridge)

- `[x]` `src/stdin_bridge.rs` — crossterm raw-mode опрос stdin
- `[x]` US scancode маппинг (буквы, цифры, F1-F10, стрелки, home/end/pgup/pgdn, ins/del)
- `[x]` `RawTerminal` RAII-гард — try_enable() для tty, None для пайпов
- `[x]` `poll_keys()` — неблокирующий опрос всех накопленных событий
- `[x]` `--no-stdin-keys` отключает stdin bridge
- `[x]` При `suspended` + `--no-stdin-keys` → ошибка
- `[x]` `NO_STDIN_KEYS_ERR` — единая константа сообщения

## 9. Окружение и поиск программ

- `[x]` `EnvironmentConfig` в `emu_config` (переменные, `get()` case-insensitive, ключи нормализуются в верхний регистр — Б269; детерминизм коллизий — Б271/Q144=A)
- `[x]` Секция `[environment]` в config.toml (PATH/COMSPEC/PROMPT)
- `[x]` `build_environment_block()` строит блок из переменных + динамический сегмент
- `[x]` `App::resolve_program_path()` — поиск программы по PATH (COM/EXE/BAT)
- `[x]` `FileSystem::resolve_for_open()` — открытие "голых" имён по search-каталогам
- `[x]` `find_first()` — перебор каталогов поиска (cwd → каталог программы → PATH)
- `[x]` Наследование окружения при EXEC: `resolve_child_env_seg()` читает PSP+0x2C родителя при env=0 (loader/mod.rs); поиск окружения у родителя при env=0
- `[ ]` `--mount` — флаг объявлен в CLI, но не обрабатывается (ERRORS.md #20)

## 9.5. Конфигурация (загрузка и нормализация)

- `[x]` Собственный загрузчик `emu_config/src/load.rs` (T0.7.1, 30.11.2026): формат по содержимому
  (JSON при первом `{`, иначе TOML — Б99), `Format`, `ConfigError::{Io,Toml,Json}`,
  `parse`/`read`/`read_if_exists`; крейт `config` удалён
- `[x]` Ошибки конфига фатальны: явный `-c FILE` при отсутствии файла — ошибка (Q143=B); битый
  конфиг — ошибка без дефолтов (Б102); без `-c` отсутствие `config.toml` → дефолты
- `[x]` JSON-конфиг принимается (`config.json`); `-c/--config` опционален
- `[x]` `-w d:\` / `-w d:\dir` переключает ТЕКУЩИЙ диск (Б272, `apply_workdir`)
- `[x]` Юнит-тесты: `load.rs` (8), `lib.rs` environment (3), `app.rs` (4 новых)
- `[ ]` Валидация схемы (неизвестные ключи/типы) — отдельный модуль по желанию
- Документация: `docs/config.md` (новый, 30.11.2026)

## 10. Рефакторинг — Разбивка файлов на модули

- `[x]` `alu.rs` → `alu/` с модулями `core`, `util`, `eval`, `inst`, `bcd`, `incdec`, `group`
- `[x]` `mov.rs` → `mov/` с модулями `rm`, `imm`, `str_ops`
- `[x]` `dos.rs` → `dos/` с модулями `dispatch`, `console`, `file_ops`, `dir`, `find`, `memory`, `exec`, `misc`
- `[x]` `video.rs` → `video/` с модулями `core`, `dac`, `planar`, `render`, `peripheral`, `vbe`, `types`
- `[x]` `dos.rs` → `dos/` + `filesystem/` разбит на `mod`, `types`, `path`, `device`, `find`, `search`; `loader/` на `com_loader`, `exe_loader`, `exe_header`, `psp`
- `[x]` `filesystem/attr.rs` — sidecar DOS-атрибутов и персистентных 8.3-алиасов (LFN); `path.rs` — единый резолвер `split`/`walk`/`walk_alias`/`LastComponent` (28.11.2026)
- `[x]` `system.rs` → выделен `crate/dos/src/process.rs` (`ProcessManager`, `ParentSnapshot` — EXEC-жизненный цикл)
- `[x]` `bat/runner.rs` → подкаталог `bat/runner/` (`exec`, `commands`, `resolve`, `flow`, `types`, `util`)
- `[x]` `system.rs` (x86) → `system/` (`control`, `flags`, `interrupt`, `io`, `misc`, `regs`)
- `[x]` `stop.rs` (x86) — единая точка остановки (вместо дублей halt-логики)
- `[x]` `fpu/` (x86) — новый модуль x87 (f80, arith, convert, state, control, esc)
- `[ ]` `shift.rs` — разбить на подкаталог
- `[ ]` `bit.rs` — уже рефакторизован (SHLD/SHRD + BT-группа в одном файле); при разрастании — подкаталог
- `[ ]` `control.rs` (x86) — разбить на подкаталог
- `[ ]` `system.rs` (dos) — избавиться от god object (EXEC/снимки уже в process.rs; остальное — на усмотрение)

## 11. Сборка и CI

- `[ ]` Feature flags: `full`, `minimal`, `x86-only`, `with-audio`, `with-gui`
- `[ ]` Бенчмарки для ключественных инструкций x86
- `[ ]` GitHub Actions — build + test + lint (rustfmt + clippy)
- `[ ]` Fuzz-тестирование декодера ModRM и опкодов
- `[ ]` Интеграционные тесты: запуск реальных DOS .COM/.EXE через test.sh в CI
- `[x]` Тесты DOS-крейта — добавлены `crate/dos/tests/`: loader_test (6), path_test (7), find_test (5), lfn_test (7), int21_find_test (1), int21_file_test (2), open_search_test (8) = 36 интеграционных + 12 юнит
- `[x]` `RUST_MIN_STACK` больше НЕ нужен для x86-тестов (обвязка `common/mod.rs`, 1MB Motherboard)
- `[x]` Тесты конфигурации: `emu_config` — 11 юнит (load.rs 8 + lib.rs environment 3); бинарник — 6 (app.rs: workdir/конфиг)
- `[ ]` Чистый clippy (см. ERRORS.md — осталось ~десятки предупреждений)

## 12. Документация

- `[x]` AGENTS.md — правила для агентов
- `[x]` GOALS.md — цели, приоритеты и этапы развития
- `[x]` TODO.md — дорожная карта
- `[x]` docs/architecture.md — описание архитектуры
- `[x]` docs/x86.md — список реализованных инструкций
- `[x]` docs/x87-fpu.md — эмуляция x87 FPU (новый)
- `[x]` docs/diagnostics.md — emu_diag: StopReport/TraceFormat (новый)
- `[x]` docs/porting.md — как добавить поддержку новой периферии
- `[x]` docs/bus.md — описание трейтов Machine, Cpu, Peripheral, Display
- `[x]` docs/dos-api.md — полный список поддерживаемых INT 21h функций
- `[x]` docs/build.md — сборка, зависимости, конфигурация
- `[x]` docs/filesystem.md — файловая система: диски, устройства, путь-резолвер, FindFirst, 8.3-алиасы (LFN), атрибуты (новый, 28.11.2026)
- `[x]` docs/config.md — загрузка конфигурации: форматы TOML/JSON, семантика ошибок, environment-ключи, диски, workdir (новый, 30.11.2026)
- `[x]` README.md — главный README
- `[x]` DESIGN.md — дизайн-документ (включая BAT, EXEC, FPU, stop-report, FS-резолвер)
- `[x]` SKILL.md — описание навыков
- `[x]` ERRORS.md — известные ошибки
- `[x]` MEMORIES.md — проектная память (решения, хронология)
- `[x]` STATUS.md — статус проекта: готовность, баги открыто/закрыто (новый, 28.11.2026)
- `[x]` docs/* синхронизация с последними изменениями (BAT, EXEC, env, PATH, CLI, LFN/атрибуты, FindFirst)

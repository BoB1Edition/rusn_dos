# TODO.md — План развития эмулятора rusn_dos

## Легенда

- `[ ]` — не начато
- `[~]` — в процессе
- `[x]` — готово
- `[!]` — требует исправления/переписывания

## 0.5. Время и таймеры (T0.1.x) — статус на 19.12.2026

- `[x]` Стоимость инструкции — `crate/x86/src/timing.rs` (T0.1.1): база 4 такта +
  префиксы (66/67/seg/REP/LOCK); детерминированная, без host-времени (P4)
- `[x]` Модель CPU и частоты — `model.rs` (`cpu_hz_nz`, NonZeroU32, Q188=B; T0.1.2)
- `[x]` Машина и такты — `Motherboard::{cycles, cpu_hz, add_cycles}` (T0.1.3):
  такты → PIT-тики (1.193182 МГц, u64-путь Б296) → video-retrace (Б298)
- `[x]` PIT 8254 — полный (T0.1.3): режимы 0–5 (6≡2, 7≡3), RW=1/2/3, latch,
  reload=0→65536, фронт OUT канала 0 → IRQ0 через PIC (Q193=B, Q194=A)
- `[x]` PIC 8259A ×2 каскад (T0.2.1): ICW/OCW, EOI, rotate, poll, spurious IRQ7,
  базы фиксированы 08h/70h (Q209=A, Q210=A), конфиг-валидация
- `[x]` Бюджет кадра в тактах (T0.1.5): `frame_cycles = cpu_hz/fps`; fps≥1 guard
- `[x]` Idle-HLT (T0.2.4): время идёт, guest-код нет; `cli;hlt` → `HaltedIfClear`
- `[x]` Гостовые часы (T0.1.4): детерминированный режим (`base_date`) или
  host-время (`time.deterministic`); INT 21h/2Ah/2Ch на общем тракте (Q198/Q200)
- `[x]` Единый календарь `crate/dos/src/calendar.rs` (Q200=A; Hinnant,
  кламп 1980..2107, `parse_date`, TZ-сдвиг)
- `[x]` Хост-кадрирование — `emu_host::FramePacer` (T0.1.8, 17.12): жёсткая сетка
  дедлайнов из `[time] fps`, догон `MAX_LAG_FRAMES=4`, сброс сетки; применяется в
  `App::run*` и BAT-`child_loop`; единственное легальное `Instant` (P4)
- `[x]` BDA-часы: INT 08h (BDA 0x046C + midnight + 1Ch-цепочка + EOI),
  INT 1Ah/00h и /01h (read/set BDA), RDTSC = счётчик машины (Б14)
- `[ ]` Точные таблицы тактов по моделям (T0.1.7, после T2.0) — сейчас грубые
- `[ ]` RTC (MC146818) — CMOS RAM, порты 0x70/0x71
- `[ ]` Бенчмарки горячих путей (add_cycles/timing/pacer) — пока только юнит-тесты

## 0.55. Прерывания: трамплины IVT, gate, IRET-механика (T0.3.x) — статус на 19.12.2026

- `[x]` IVT-трамплины (T0.3.1): стабы `F000:0200..05FF` (4 байта × 256) реальными
  инструкциями (`90 90 90 CF`; 08h = `CD 1C 90 CF` — цепочка 1Ch, Б313;
  16h = `FB F4 EB FC` — цикл ожидания клавиши, Q234=B); IRET-эпилог `F000:00FE`
- `[x]` `NATIVE_VECTORS`/`EXCEPTION_VECTORS` (T0.3.2, Q230=A/Q236=A):
  таблицы-единственный владелец «нативно/исключение»; паритет с `dispatch`
  закреплён тестом
- `[x]` INT n → настоящий кадр (T0.3.3, Q231=B, R11 `push_frame`); нативные
  сервисы по gate (CS:IP == вход стаба); патч статус-флагов в кадре (Q235=B);
  возврат — настоящий IRET
- `[x]` Неперехваченное исключение → `StopKind::ExceptionUnhandled` (Q232=B);
  `Machine::exception_unhandled()` вместо `handle_software_interrupt`;
  `X86Cpu.pending_interrupt` удалён
- `[x]` INT1 (0xF1) — debug trap через IVT[1] (закрыт Б16/T0.3.5)
- `[ ]` INT 13h — BIOS disk services (CHS/LBA) — кандидат на следующий вектор
- `[ ]` Полноценные таблицы фаз IRQ-последовательности (задел на защищённый режим)

## 1. Ядро x86 — Исправление ошибок

- `[x]` IP — `eip` 32-бит
- `[x]` `mov_ax_address` (0xA1) / `mov_address_ax` (0xA3) — реализованы (03.11.2026 проверено)
- `[x]` SGDT/SIDT/LGDT/LIDT/SMSW/LMSW — реализованы; начальные GDTR/IDTR лимиты = 0xFFFF
- `[x]` RCL/RCR/SHLD/SHRD UB — исправлено (u128, no-op при count=0/>width)
- `[x]` AAA (0x37) / AAS (0x3F) — реализованы в `alu/bcd.rs`
- `[x]` `inhibit_interrupts` — shadow-механизм (MOV SS/POP SS/STI)
- `[x]` REP-строки — переработка (`str_ops.rs`, `restart_after_iteration`, REP-счётчик CX/ECX)
- `[x]` RDTSC (0F 31) — возвращает счётчик машины (Б14)
- `[x]` HLT — idle-HLT (время идёт) vs фатальный стоп при IF=0 (T0.2.4)
- `[x]` INT1 (0xF1) — debug trap: настоящий кадр + переход по IVT[1] (19.12.2026,
  закрыт Б16/T0.3.5; тест `int1_delivers_debug_trap`)
- `[ ]` BSF (0F BC) / BSR (0F BD) — НЕ реализованы (halt `StopKind::Opcode0F`)
- `[ ]` IMUL двухоперандный (0F AF) — НЕ реализован (есть 3-операндные 69/6B)
- `[!]` WAIT (0x9B) — no-op, не эмулирует FSTSW/#MF (ERRORS.md #31)
- `[!]` ARPL в real mode — должен #UD (ignored Б13/T2.1.3)
- `[!]` Невалидные кодировки групп (8F /1, FE /2, FF /7) — должны #UD через
  `fault()` (ignored T0.3.7, ERRORS.md #46)

## 2. Флаги — Проверка и доработка

- `[x]` DAA/DAS, INC/DEC (AF по всем ширинам), NEG (AF), AAM/AAD, AAA/AAS
- `[x]` Замечание «AF в shift» — проверено (сохраняется); eflag-форс бита 1 — см. ERRORS/ignored
- `[ ]` BCD-тесты DAS при AL=9A/AF=0 → AL=34/CF=1 (ignored Б203/T2.2.2)

## 2.5. x87 FPU

- `[x]` Модуль `crate/x86/src/fpu/`: f80, arith/ (types, util, basic, cmp, integer), convert/ (util, int, float, bcd), state/ (tag, fpu), control, esc/ (d8, d9, dc, dd, misc)
- `[x]` Арифметика: FADD/FSUB/FMUL/FDIV/FSQRT/FNEG/FABS, сравнения (FCOM/FTST/FUCOM)
- `[x]` Конверсия: FILD/FIST/FSTP i16/i32/i64/f32/f64, BCD
- `[x]` Состояние: CW/SW/TW/TOP, #NM при CR0.EM/TS, маскируемые флаги
- `[x]` Контроль: FSTCW/FSTSW/FNSTSW, FINIT, FLDCW, FCLEX, FFREE
- `[ ]` Трансцендентные (FSIN/FCOS/FPTAN/FPATAN/F2XM1/FYL2X) — ERRORS.md #42
- `[ ]` #NM/unmasked-исключения через IRQ вместо halt — ERRORS.md #41

## 3. DOS — Доработка API

- `[x]` INT 21h: 01h/02h/06h/07h/08h/09h/0Ah/0Dh(parsed)/19h/1Ah/25h/29h/2Ah/2Ch/
  30h/33h/35h/38h/3Bh/3Ch/3Dh/3Eh/3Fh/40h/41h/42h/43h/44h(AL=00)/47h/48h-4Ah(MCB)/
  4B00h/4Ch/4Dh/4Eh/4Fh/50h/51h/52h/57h/62h
- `[x]` INT 10h: AH=00h/01h/02h/03h/05h(стр.0)/06h/07h/08h/09h/0Ah/0Eh/0Fh/12h
- `[x]` INT 16h: 00h/10h (ожидание — реальный цикл в стабе 16h, Q234=B),
  01h/11h (проверка), 02h/12h (shift flags)
- `[x]` INT 1Ah — настоящие часы: 00h (read BDA), 01h (set BDA) (13.12.2026)
- `[~]` INT 21h / AH=71h — LFN: файловый слой готов, диспетчер не подключён
- `[ ]` INT 21h / AH=39h — MKDIR
- `[ ]` INT 21h / AH=3Ah — RMDIR
- `[ ]` INT 21h / AH=59h — extended error
- `[ ]` INT 21h / AH=4B01h / 4B03h — EXEC load-only/overlay (CF=1/AX=1)
- `[ ]` INT 21h / AH=5Ch — file locking
- `[ ]` INT 33h — мышь (не реализован; INT 21h/AH=33h — break check, реализован)
- `[~]` INT 44h — IOCTL: только AL=00h

## 3.5. Файловая система: 8.3-алиасы, атрибуты, поиск

- `[x]` Персистентные 8.3-алиасы (`attr.rs`), sidecar `fs_attr.toml`, атомарная запись, merge
- `[x]` Открытие/поиск по алиасу (`walk_alias`, `host_name_for_alias`)
- `[x]` INT 21h/AH=43h get/set атрибутов; hidden-фильтр FindFirst
- `[x]` DTA-хедер + контексты по `search_id` (Б262)
- `[x]` `FileSystem::apply_config` (open_search, append_path, tz_offset_minutes, attr_store)
- `[ ]` INT 21h/AH=71h — подключить LFN-функции диспетчера
- `[ ]` MKDIR/RMDIR (39h/3Ah) — нужны установщикам
- `[ ]` ATTRIB-совместимость с DOS (сверка битов на DOSBox)

## 4. Периферия — Рефакторинг в плагинную систему

### 4.1. Звук (Plugin: Audio)

- `[ ]` PC Speaker (порт 0x61; `Pit::out()` уже отдаёт уровень) — T4.3
- `[ ]` Sound Blaster 16 (DSP) — порты 0x220-0x22F, DMA
- `[ ]` OPL2/3 (AdLib/FM) — порты 0x388-0x389
- `[ ]` Микширование и вывод через CPAL

### 4.2. Видео (Plugin: Video)

- `[x]` Текст 80×25, 13h, планарные 0Dh/0Eh/10h/12h, DAC, CRTC/AC/sequencer/grc
- `[x]` VGA Input Status 1 (0x3DA) — retrace от ТАКТОВ машины (Б298), flip-flop
- `[x]` VBE 101h/103h/105h/112h, LFB, банкинг
- `[ ]` CGA/EGA backwards compatibility
- `[ ]` GUI-масштабатор с фильтрами (CRT, xBRZ, scale2x)
- `[ ]` INT 10h/AH=0Eh в Mode 13h — писать в видеопамять (сейчас debug log)

### 4.3. Ввод (Plugin: Input)

- `[x]` Клавиатура (8042, Set 1 scancodes) — базовая
- `[ ]` Мышь (INT 33h, PS/2)
- `[ ]` Джойстик (Gameport 0x201)
- `[ ]` Геймпады через gilrs

### 4.4. Дисковая подсистема (Plugin: Storage)

- `[ ]` INT 13h — BIOS disk services (CHS/LBA)
- `[ ]` Образы дискет (IMG/IMA), HDD (VHD/raw), CD-ROM (ISO + MSCDEX)
- `[ ]` IDE Controller — порты 0x1F0-0x1F7, PIO/DMA

### 4.5. Сеть (Plugin: Network)

- `[ ]` NE2000/RTL8029 (TAP/TUN), Packet Driver API, HTTP-прокси

### 4.6. Таймеры (Plugin: Timers)

- `[x]` PIT 8254 — полная счётная эмуляция (T0.1.3, 13.12.2026) — в `pit.rs`,
  тактируется из `add_cycles` (не wall-clock)
- `[ ]` Гостовый RTC (MC146818) — CMOS RAM, порты 0x70/0x71
- `[ ]` HPET/ACPI — для Windows-гостей (далёкая перспектива)

### 4.7. Диспетчер остановок (emu_diag)

- `[x]` `emu_diag` крейт: StopKind/StopReport (текст/JSON), TraceFormat/StopFormat; `EXIT_EMULATOR_STOP`
- `[x]` `x86::stop` — единая точка остановки (build/finish/halt/halt_modrm)
- `[x]` Проброс в CLI: `--log-format`, `--stop-format` (13.12.2026)
- `[ ]` Форматы трассы DosBox/JSON — заглушки (`is_stub()`), полная реализация T2.4

### 4.8. Плагинная архитектура (раздел 5)

- `[ ]` Трейт `Plugin` (init/tick/port_read-write/mem_read-write), registry, feature flags

## 6. BAT-интерпретатор (COMMAND.COM уровень)

- `[x]` Модуль `bat/runner/` (exec/commands/resolve/flow/types/util) — свежий `DosSystem` на ребёнка
- `[x]` ShellState, встроенные (echo/cd/cls/goto/if errorlevel|exist/set/pause/call/exit/rem/смена диска)
- `[x]` `%0`–`%9`, `%VAR%`, `%%`→`%`, `@`-подавление; `--max-call-depth` (1..=255), if_depth ≤ 4
- `[x]` `resolve_command()` — cwd → PATH → программа (через общий `path::split`/`walk`)
- `[x]` `BatConfig` — теперь несёт `fs`/`time` (конфиг файловой системы и время для ребёнка)
- `[ ]` CALL :label (подпрограммы), FOR, SHIFT, ERRORLEVEL-переменная, `if defined`
- `[ ]` `set /a`, `set /p`, `choice`, `path`, `prompt` встроенные

## 7. Другие системы — Заглушки и начало реализации

- NES `[~]`, Mega Drive `[~]`, SNES `[~]`, JVM `[~]`, Saturn `[~]`, Dreamcast `[~]` —
  заглушки; см. разделы в старом TODO (6502/PPU/APU/мапперы, 68000/Z80/VDP/YM2612,
  65816/PPU1-2/SPC700, байткод JVM, SH-2, SH-4).
- Замечание: 6 крейтов-заглушек тянут неиспользуемую зависимость `bus`
  (clippy-unused, ERRORS.md #47).

## 8. Консольный ввод (Stdin Bridge)

- `[x]` crossterm raw-mode, US-сканкоды, `--no-stdin-keys`, `NO_STDIN_KEYS_ERR`
- `[ ]` Унификация `NO_STDIN_KEYS_ERR`/`NO_STDIN_MSG` (BAT-ветка) — дублирование

## 9. Окружение и поиск программ

- `[x]` `EnvironmentConfig` (нормализация Б269, детерминизм коллизий Б271/Q144=A)
- `[x]` Блок окружения в PSP, наследование при EXEC (PSP+0x2C)
- `[x]` `resolve_program_path()`, `resolve_for_open()`, `find_first()` по каталогам поиска
- `[x]` `--mount X=PATH[,ro|rw]` — работает (`App::upsert_mount`, 13.12.2026)

## 9.5. Конфигурация (загрузка и нормализация)

- `[x]` Свой загрузчик `emu_config/src/load.rs` (T0.7.1): формат по содержимому
  (JSON при первом `{`, иначе TOML — Б99), `ConfigError`, `parse`/`read`/`read_if_exists`
- `[x]` Ошибки конфига фатальны (Q143=B/Б102); без `-c` отсутствие config.toml → дефолты
- `[x]` `-w d:\` / `-w d:\dir` переключает текущий диск (Б272)
- `[x]` `[time] TimeConfig` — deterministic/fps/base_date + валидация (13.12.2026)
- `[x]` `[filesystem] tz_offset_minutes` ±1440 guard (13.12.2026)
- `[x]` `[interrupts] pic_master_base/pic_slave_base` — фиксированы 08h/70h (Q210=A)
- `[x]` `deny_unknown_fields` на всех секциях (Q164: опечатки фатальны)
- `[~]` Валидация схемы: покрыты filesystem/shell/video/time/interrupts/log/run,
  `base_date`, cpu-model, форматы трассы; НЕ покрыты machine/sound/providers/ports/gui — TODO
- `[x]` CLI-оверрайды конфига: `--log-format`, `--stop-format`, `--max-call-depth`, `--mount`

## 10. Рефакторинг — Разбивка файлов на модули

- `[x]` alu/, mov/, system/ (x86); dos/ (interrupts); filesystem/, loader/, bat/runner/;
  process.rs; stop.rs; video/; fpu/; calendar.rs (13.12); ivt.rs (трамплины, 19.12);
  fpu/`esc`+`convert`+`state`, instructions/`group`, dos/`system`, emu_config/`config`,
  video/`core` (19.12, R9b)
- `[x]` fpu/`esc/tests`+`arith/tests`, bus/`pic`, dos/`bios`, dos/`mcb`,
  filesystem/`find`, emu_diag (lib → kind/snap/report/format), x86/`executor`,
  alu/`inst` (19.12, R9c)
- `[ ]` `shift.rs` — подкаталог при разрастании
- `[ ]` `control.rs` (x86) — подкаталог
- `[x]` `system.rs` (dos, ~867 стр.) — god object, разбит на `system/` (19.12):
  ems, types, machine, mem, construct, clock, render, step, sysvars, tests
- `[x]` group.rs — убраны дубли read16/write16 через общий `group/util.rs` (19.12)

## 11. Сборка и CI

- `[ ]` Feature flags: `full`, `minimal`, `x86-only`, `with-audio`, `with-gui`
- `[ ]` GitHub Actions — build + test + lint (rustfmt + clippy)
- `[ ]` Fuzz-тестирование декодера ModRM и опкодов
- `[ ]` Интеграционные тесты через test.sh в CI
- `[x]` Тесты DOS-крейта: 42 интеграционных + 44 юнит (вкл. system 24, ivt 8, calendar 7)
- `[x]` Тесты x86: 70 интеграционных + 212 юнит (вкл. cycles_test 5) (+4 ignored)
- `[x]` Тесты bus: 27 юнит (PIC 11, PIT 9, Motherboard 3, остальное) — был 0
- `[x]` Тесты emu_config: 28 юнит; bin rusn_dos: 35; emu_host: 5 (FramePacer)
- `[ ]` Чистый clippy (ERRORS.md #23–#27, #47–#50 и классы 19.12)

## 12. Документация

- `[x]` AGENTS.md, GOALS.md, TODO.md, README.md, DESIGN.md, SKILL.md, ERRORS.md,
  MEMORIES.md, STATUS.md, ALFA/BETA/PREALFA.md, CHANGELOG.md
- `[x]` docs/: architecture, x86, x87-fpu, diagnostics, bus, dos-api, filesystem,
  build, config, porting
- `[x]` docs/timing.md — модель времени/тактов (13.12.2026)
- `[x]` docs/testing.md — организация тестов (13.12.2026)
- `[x]` docs/interrupts.md — IVT-трамплины/gate/IRET (новый, 19.12.2026)
- `[ ]` docs/roadmap.md — если GOALS/TODO станут слишком объёмными (задел)
- `[ ]` Сверка: grep-скрипт на синхронность docs/* с кодом (метрика GOALS)

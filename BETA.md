# BETA — Крейты и модули в стадии бета

## Крейты в бета-стадии

### `x86` — Эмуляция CPU 80386+
- Регистры, флаги, ModRM (16/32-bit + SIB)
- Декодер (`execute`/`execute_0f`)
- Все инструкции: ALU, MOV, shift, bit, stack, control, exchange, group, system
- Спецгруппы: `system/` (`control`, `flags`, `interrupt`, `io`, `misc`, `regs`) — SGDT/SIDT/LGDT/LIDT/SMSW/LMSW, MOV CR, SETcc, INT/INTO/IRET (`push_frame` — единый владелец кадра), INT1 (debug trap), IN/OUT, AAM/AAD/CPUID/RDTSC (=такты)/WAIT/ARPL
- `timing.rs` — стоимость инструкции в тактах (база + префиксы), `IDLE_CYCLES`
- `model.rs` — модели CPU и частоты (`cpu_hz_nz`, NonZeroU32)
- x87 FPU: `fpu/` (`f80`, `arith/` types+util+basic+cmp+integer, `convert/` int+float+bcd, `state/` tag+fpu, `control`, `esc/` d8+d9+dc+dd+misc) — программная эмуляция 80-битного расширенного формата
- Трассировка, единая точка остановки `stop.rs` (+ `emu_diag::StopReport`)

### `emu_host` — Хостовый слой (кадрирование хост-цикла)
- `FramePacer` (T0.1.8) — жёсткая сетка дедлайнов из `[time] fps`, догон
  отставания до `MAX_LAG_FRAMES=4`, сброс сетки при паузе хоста
- Единственное легальное применение `Instant` (P4): троттлинг хост-цикла;
  `DosSystem` о крейте не знает
- Юнит-тесты: 5

### `emu_diag` — Диагностика (лист-крейт)
- `StopKind` — тип фатальной остановки (opcode, 0f, fpu_esc, interrupt, port, mmio, ...)
- `StopReport` — отчёт: текст/JSON, снапшоты регистров/префиксов/ModRM/FPU/порта/DOS
- `TraceFormat` (default/fixed; dosbox/json — заглушки), `StopFormat` (text/json)
- Не зависит от CPU/шины/DOS

### `bus` — Шина и железо
- Трейты: `Machine` (вкл. `cycles()`/`add_cycles()`), `Cpu`, `Display`, `Peripheral`, `Memory`
- `Motherboard` с периферией: счётчик тактов `cycles`, `cpu_hz`, конверсия такты→тики PIT
- PIC (8259A ×2, каскад: ICW/OCW1-3, EOI, rotate, poll, spurious IRQ7) — `pic.rs`
- PIT (8254 полный: каналы 0–2, режимы 0–5, latch, reload) — `pit.rs`
- Клавиатура (8042), VGA: CRTC, sequencer, DAC, attribute controller, graphics controller, VBE
- Юнит-тесты: PIC 11, PIT 9, Motherboard 3

### `dos` — DOS-оболочка
- Загрузчики EXE/COM, PSP, EXE-хедер (`loader/`: com_loader, exe_loader, exe_header, psp)
- Файловая система (многодисковая + устройства DOS, `filesystem/` разбит на модули: mod, types, path, device, find, search, attr — 8.3-алиасы LFN и DOS-атрибуты в sidecar `fs_attr.toml`; единый резолвер `path::split/walk`; `apply_config`)
- `calendar.rs` — единый календарь DOS (Hinnant, кламп 1980..2107, `parse_date`)
- IVT-трамплины (`ivt.rs`): стабы `F000:0200..05FF` реальными инструкциями,
  `NATIVE_VECTORS`/`EXCEPTION_VECTORS`, gate-исполнение сервисов по адресу стаба,
  патч статус-флагов в кадре (Q230–Q236, см. `docs/interrupts.md`); MCB, EMS (INT 67h),
  SYSVARS/List of Lists (INT 21h/AH=52h, `60:0026`)
- EXEC: `ProcessManager` в `process.rs`, INT 21h AH=4Bh/4Dh
- BAT-интерпретатор: `bat/runner/` (exec, commands, resolve, flow, types, util) — `BatConfig` несёт `fs`/`time`; `child_loop` кадрируется через `emu_host::FramePacer`
- Прерывания: INT 08h–67h, INT 10h, INT 21h (AH=00h–6Ch, в т.ч. 29h/43h), INT 2Fh
- Гостовые часы: `guest_clock()` (детерминированный/host), бюджет кадра в тактах, idle-HLT (T0.2.4)
- Тесты: `crate/dos/tests/` (42: loader, path, find, lfn, int21_find, int21_file, open_search, fs_config) + 44 юнит (вкл. system 24, ivt 8, calendar 7)

### `gui` — Графическое окно
- Окно через minifb
- Клавиатура (scancode → DOS)

### `emu_config` — Конфигурация
- Типы: `MachineConfig`, `VideoConfig`, `SoundConfig`, `CpuConfig`, `DriverConfig`,
  `EnvironmentConfig`, `FilesystemConfig`, `ShellConfig`, `TimeConfig`, `InterruptsConfig`,
  `RunConfig`, `LogConfig`, `GuiConfig`, `PortsConfig`, `ProvidersConfig`, `ToolchainConfig`
- Загрузчик `load.rs`: TOML/JSON по содержимому (Б99), `ConfigError`, `deny_unknown_fields`,
  `validate()` секций (в т.ч. базы PIC — фиксированы); 28 юнит-тестов

## Примечания
- Бета-код может содержать `todo!()` и `unreachable!()` как заглушки
- Комментарии случайны, не являются документацией
- `#![allow(dead_code)]` допускается

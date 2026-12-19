# SKILL.md — Описание навыков для эмулятора rusn_dos

## Навыки разработчика

### 1. Разработка инструкций x86

Понимание архитектуры x86 (real mode, partial protected mode):
- ModRM (16/32-bit, SIB, segment defaults)
- Префиксы (0x66 operand size, 0x67 address size, 0xF2/F3 REP, 0xF0 LOCK, segment overrides)
- Вычисление флагов (CF, PF, AF, ZF, SF, OF) для арифметических, логических и сдвиговых операций
- Двухбайтовые опкоды 0x0F
- Планарные видео-режимы VGA (sequencer, graphics controller, CRTC, attribute controller, DAC палитра)
- Разбивка крупных файлов инструкций на подкаталоги с модулями (`alu/`, `mov/`, `system/`)
- Единая точка остановки: `x86::stop::{halt,halt_modrm}` + отчёт `emu_diag::StopReport` (не дублировать halt-логикой)
- Прерывания/исключения: INT n ВСЕГДА кладёт настоящий кадр через
  `instructions/system/interrupt.rs::push_frame` (R11, Q231=B); trap — `software_interrupt`,
  fault — `fault()` (адрес возврата — начало инструкции); неперехваченное исключение даёт
  `StopKind::ExceptionUnhandled` (Q232=B/Q236=A, `Machine::exception_unhandled`);
  INT1 (0xF1) — debug trap в IVT[1]
- Механика кадра: `[SP]=IP, [SP+2]=CS, [SP+4]=FLAGS`; IRET снимает FLAGS из кадра;
  нативные сервисы патчат статус-флаги в кадре (`run_native_service`, Q235=B)
- x87 FPU: `fpu/` (f80, arith/ types+util+basic+cmp+integer, convert/ int+float+bcd, state/ tag+fpu, control, esc/ d8+d9+dc+dd+misc) — программная эмуляция 80-битного расширенного формата

### 2. Разработка DOS API

- INT 21h функции (AH=00h-6Ch): файловые операции, управление памятью (MCB), DTA, ввод/вывод, EXEC (AH=4Bh/4Dh), PSP (50h/51h/62h), SYSVARS/List of Lists (52h), дата/время (2Ah/2Ch), country (38h), file date-time (57h, включая AL=02/04/05), атрибуты (43h: get/set через sidecar), parse filename (29h: полный FCB-разбор)
- Файловый слой LFN: персистентные 8.3-алиасы (`LONGFI~1.TXT`) и атрибуты в `filesystem/attr.rs` (sidecar `fs_attr.toml`); единый резолвер `filesystem/path.rs` (`split`/`walk`/`walk_alias`); FindFirst/FindNext по `search_id` (DTA+0x0D)
- INT 2Fh мультиплексные прерывания (DPMI, Windows)
- INT 21h/AH=33h — break check (получить/установить/swap), boot drive, версия DOS (внимание: это НЕ INT 33h — мышь не реализована)
- Неблокирующий ввод с клавиатуры: `suspend_for_key(vector)` (поле `suspended: Option<u8>`),
  ожидание — реальный цикл `sti; hlt; jmp $-4` в стабе INT 16h (Q234=B); при клавише сервис
  завершается и IP переходит на общий IRET-эпилог (`ivt::IRET_EPILOGUE`); IRET снимает кадр
- Нативные векторы: таблица `ivt::NATIVE_VECTORS` — единственный владелец «что обслуживаем
  сами» (Q230=A); паритет с `interrupts::dispatch` закреплён тестом `native_table_matches_dispatch`;
  добавление нативного вектора — ветка в `dispatch` + запись в таблицу (и особый стаб — в `stub_bytes`)
- INT 10h функции (AH=00h-0Fh, 12h): видеорежимы, курсор, скроллинг, вывод символов

### 3. Разработка BAT-интерпретатора

- BAT-файлы уровня COMMAND.COM: `crate/dos/src/bat/runner/` (модули `exec.rs`, `commands.rs`, `resolve.rs`, `flow.rs`, `types.rs`, `util.rs`)
- Каждая дочерняя программа — свежий `DosSystem` через `loader::load_executable()`, состояние оболочки (`ShellState`: CWD, диск, окружение, errorlevel, echo) живёт в Rust
- Встроенные команды: echo, cd, cls, goto, if errorlevel/exist, set, pause, call, exit, rem, смена диска
- Раскрытие `%0`–`%9`, `%VAR%`, `%%`→`%`; кавычки в токенах сохраняются
- `--max-call-depth` (1..=255) ограничивает вложенность BAT; `if_depth > 4` запрещён; CALL :label не поддержан (Этап 4)
- Дисплей передаётся по значению `Option<&mut dyn Display>` из `src/app.rs`, чтобы заимствование окна не переживало один вызов (`child_loop()`)

### 4. Разработка периферии

- Трейт Peripheral: port_read/write, mem_read/write, tick
- Трейт Display: update, poll_keys, pump_events (поддержание окна при suspend)
- Интеграция с Motherboard: регистрация портов, MMIO
- **Время-ориентированные устройства (PIT/PIC/видео)** — НЕ тактируются через
  `tick()`, а получают время из `Machine::add_cycles(n)`: Motherboard конвертирует
  такты CPU в тики (1.193182 МГц) и зовёт `pit.advance(ticks)`, фронт IRQ0 →
  `pic.trigger_irq(0)`; video-retrace двигается через `video.advance_cycles(n, hz)`.
  Новый периферийный модуль, зависящий от времени, должен тактироваться так же
  (P4: без host-времени внутри модели).
- **Хост-цикл** — единственное легальное `Instant`: `emu_host::FramePacer` (T0.1.8):
  жёсткая сетка дедлайнов из `[time] fps`, догон до `MAX_LAG_FRAMES`, сброс сетки.
  Вызывай `pacer.wait()` ровно один раз в конце итерации хост-цикла (`App::run*`,
  `child_loop`). НЕ использовать `thread::sleep`/`set_target_fps` для троттлинга.
- Примеры тестов моделей: `crate/bus/src/peripherals/pit.rs` (9), `pic.rs` (11),
  `motherboard.rs` (3) — чистая логика без хост-таймеров.

### 5. Добавление новой эмулируемой системы

- Новый крейт в `crate/`, зависимость от `bus` + `log`
- Реализация `Cpu` trait или предоставление `step()`
- Загрузка ROM/образов через `load_rom()` / `load_cd_image()`
- Интеграция с `DosSystem` или как standalone

### 6. Отладка

- `RUST_LOG=debug/trace` для логирования
- `X86Cpu::new_with_tracer("logopcode.txt")` для трассировки опкодов
- `--no-log` для отключения трассировки
- `-w C:\\<dir>` для установки DOS-рабочей директории (в test.sh используется для biing/XCOM/TASM); явный диск (`-w d:\`) переключает ТЕКУЩИЙ диск (Б272)
- `-c <FILE>` для конфига (TOML/JSON по содержимому; явный отсутствующий/битый конфиг — фатальная ошибка, см. ERRORS.md Б102/Q143=B и docs/config.md)
- `--mount X=PATH[,ro|rw]` — добавить/перезаписать диск из CLI (`R=` = разрешение резервной буквы)
- `--max-call-depth N` для проверки рекурсивных .BAT (короткого флага нет)
- `--log-format <default|fixed|dosbox|json>` / `--stop-format <text|json>` — оверрайд
  форматов трассы и отчёта об остановке
- Фатальная остановка — единый `StopReport` (текст/JSON) из `emu_diag`; снапшот регистров/префиксов/ModRM/FPU/порта/DOS
- Трассировка форматов: `TraceFormat::{Default,Fixed,DosBox(стub),Json(стub)}` — DosBox/Json пока fallback на Default (`is_stub()`)
- Время: бюджет кадра в тактах (`cpu_hz/fps`); детерминированный режим `[time]
  deterministic/base_date` — для воспроизводимых сессий; `RDTSC` = счётчик машины;
  хост-FPS — `emu_host::FramePacer` (см. раздел 4)
- Прерывания: IVT-трамплины `F000:0200..05FF` (стабы — реальные инструкции;
  см. `docs/interrupts.md`); неперехваченное исключение — `StopReport::ExceptionUnhandled`
- `/review` в коде: x87-останов (`StopKind::FpuEsc`) и `log::error` unmasked FPU-исключения — не «молчаливые» заглушки, а точки диагностики

### 7. Документирование/Документация
- Основной язык русский
- Основные документы пишутся на русском языке
- Документация должна быть полной, включая указания почему именно так реализовано, как можно переделать при необходимости, примеры использования, какие тесты проводятся.
- При обновлении функционала: синхронно обновлять `AGENTS.md`, `CHANGELOG.md`, `DESIGN.md`, `ERRORS.md`, `GOALS.md`, `README.md`, `SKILL.md`, `TODO.md`, `MEMORIES.md`, `ALFA.md`/`BETA.md`/`PREALFA.md`, `docs/*`
- Проектная память: `MEMORIES.md` — ключевые решения, договорённости и хронология для быстрого воссоздания контекста агентами
- При изменении механики прерываний/IVT — обновлять `docs/interrupts.md`; времени — `docs/timing.md`

### 8. Конфигурация (`emu_config::load`)

- Формат конфига определяется по содержимому, а не расширению (Б99): `load::detect()` — JSON,
  если текст начинается с `{`, иначе TOML. Отдельные модули/функции разбора у дублировать нельзя.
- API: `parse::<T>(&str)`, `read::<T>(&Path)`, `read_if_exists::<T>(&Path)`; ошибки — типизованный
  `ConfigError::{Io, Toml, Json}` с `Display`/`source`/`is_not_found()`. Крейт `config` в проект
  возвращать нельзя.
- Семантика: явно переданный `-c FILE` при отсутствии файла — фатально (Q143=B); битый конфиг —
  фатально, без дефолтов (Б102); без `-c` — `config.toml`, при отсутствии — встроенные дефолты.
- Ключи `[environment]` нормализуются к верхнему регистру при разборе (Б269); коллизии
  (`path`/`PATH`) разрешаются детерминированно с `log::warn` (Б271, Q144=A).
- `-w/--workdir` вида `d:\` или `d:\dir` должен переключать ТЕКУЩИЙ диск (Б272): после
  `set_current_directory` обязательно `set_current_drive`.
- Все секции — `deny_unknown_fields` (Q164: опечатки фатальны) + `validate()` на значениях;
  новые секции добавлять с валидацией и юнит-тестом (`empty_section_equals_default`).
- `[time]` — `deterministic` (default true), `fps` (≥1), `base_date` "YYYY-MM-DD" (1980..2107).
- `[interrupts]` — `pic_master_base`/`pic_slave_base` фиксированы (08h/70h, Q210=A),
  не «настраиваются», а проверяются `InterruptsConfig::validate()`.
- `[filesystem]` — `tz_offset_minutes` в ±1440; используется датами файлов и 2Ah/2Ch.
- CLI-оверрайды конфига: `--log-format`, `--stop-format`, `--max-call-depth`, `--mount`
  (через `apply_cli_overrides` в `src/main.rs`).
- Тесты: `cargo test -p emu_config` (28 юнит); регрессии конфига — в `src/app.rs` (35 тестов bin).

## Типичные задачи

### Добавление нового опкода x86
1. Создать функцию в соответствующем файле `crate/x86/src/instructions/` (при большом размере — разбить на подкаталог: `alu/`, `mov/`)
2. Добавить вызов в `executor/mod.rs` (execute или execute_0f)
3. Написать тест в `crate/x86/tests/`
4. Обновить `docs/x86.md`

### Добавление новой функции DOS API
1. Добавить обработку в `crate/dos/src/interrupts/dos/` (в соответствующий модуль `console.rs`, `file_ops.rs`, `dir.rs`, `find.rs`, `memory.rs`, `exec.rs`, `misc.rs`) или `bios.rs`/`ems.rs`
2. Добавить в dispatch `interrupts/dos/dispatch.rs`, вектор в `interrupts/mod.rs` если новый вектор
3. Если нужна работа с путями/именами — использовать `filesystem/path.rs` (`split`/`walk`) и `attr.rs` (алиасы/атрибуты), а не ручные case-insensitive циклы
4. Обновить `docs/dos-api.md` и `README.md`

### Добавление x87-инструкции
1. Найти ESC-группу в `crate/x86/src/fpu/esc.rs` (dispatch_d8..dispatch_df)
2. Арифметика/конверсия принадлежит операнду: добавить функцию в `arith/basic.rs` (add/sub/mul/div/sqrt), `arith/cmp.rs` (cmp/ftst), `arith/integer.rs` (round_to_integer), `convert.rs`/`state.rs` (работает с `F80`), или обработать кодировку прямо в `esc.rs`
3. Необработанную кодировку НЕ оставлять «молчаливым» ходом — использовать `stop::halt_modrm(StopKind::FpuEsc, ...)`
4. Написать юнит-тест в соответствующем модуле `fpu/`
5. Обновить `docs/x87-fpu.md`
6. Учесть #NM: CR0.EM/TS проверяется в `execute_esc` (ESC в эмуляторе при EM/TS → `halted = true` + лог, см. ERRORS.md #41)

### Добавление периферии
1. Создать файл в `crate/bus/src/peripherals/` (или подкаталог для сложных устройств, например `video/`)
2. Реализовать `Peripheral` trait
3. Добавить в Motherboard: поле, инициализацию, проброс портов
4. Для время-зависимой периферии — шаг в `Motherboard::add_cycles()` (такты → тики,
   НЕ `tick()`); опрос дисплея/клавиатуры — в `DosSystem::step_frame()`; хост-FPS — FramePacer

### Добавление новой BAT-команды
1. Добавить ветку в `Runner::exec_line()` в `crate/dos/src/bat/runner/exec.rs` (встроенные) или `Runner::run_command()` (внешние)
2. Внешнюю команду не забыть в `resolve_command()` (поиск COM/EXE/BAT)
3. Обновить TODO.md и CHANGELOG.md

### Добавление EXEC-поддержки (дочерние процессы внутри DOS)
1. Функция в `crate/dos/src/interrupts/dos/exec.rs` парсит параметрический блок ES:BX → `ExecRequest`
2. `step_frame()` ловит `exec_request` → `ProcessManager::start_child()` (crate/dos/src/process.rs): снимок `ParentSnapshot`, загрузка ребёнка in-place через `loader::load_executable_in_place`
3. По завершении ребёнка — `finish_child()` (восстановление родителя, AX/CF, `child_exit_code`, освобождение MCB ребёнка)
4. Код возврата — INT 21h/AH=4Dh (`get_return_code`)
5. Не забыть: регистры входа ребёнка (AX/BX/CX/DX/SI/DI/BP) по спецификации должны быть нулями — см. ERRORS.md #33

### Разбивка крупного файла на модули (рефакторинг)
1. Создать подкаталог с `mod.rs`, который реэкспортирует публичные функции
2. Разнести логику по файлам: группировать по функциональности
3. Все публичные функции оставить доступными через `pub use` в `mod.rs`
4. Импорты в `executor/mod.rs`/других файлах обновить на новый путь
5. Обновить `docs/architecture.md`, если меняется структура крейта

### Добавление документации
1. Создать файл в `docs`
2. Описать документируемый функционал

### Подготовить крейт/модуль к альфе
1. Просмотреть весь крейт/модуль
2. Проверить нужно ли его переводить на асинхронный/мультипоточный режим
   a. Если необходимо: создать план по переводу, задать необходимые вопросы в случае спорных моментов или не понимания вектора развития приложения, согласовать план, реализовать план, убедиться в отсутствии ошибок.
   б. Если нет необходимости: Сообщить об этом.
   в. Если есть сомнения задать вопрос, описав положительные и отрицательные моменты реализации. При выборе о том что необходимо смотреть пункт а.
3. Создать под него документацию
4. Создать все необходимые комментарии в коде
5. Провести все необходимые тесты
6. Проверить код
7. Создать план перехода: для модулей mod_{имя_модуля}.alfa.md, для крейта crate_{имя_модуля}.alfa.md
8. Согласно плану перевести крейт
9. Изменить файлы ALFA.md, PREALFA.md и BETA.md

### Предложить крейт/модуль к альфе
1. Изучить код крейтов и модулей
2. Выбрать те которые достойны перевода (полностью дописаны по функционалу, скорее всего не будут больше меняться и нет останавливающих факторов)
3. Проверить нужно ли его переводить на асинхронный/мультипоточный режим
   a. Если необходимо: создать план по переводу, задать необходимые вопросы в случае спорных моментов или не понимания вектора развития приложения, согласовать план, реализовать план, убедиться в отсутствии ошибок.
   б. Если нет необходимости: Сообщить об этом.
   в. Если есть сомнения задать вопрос, описав положительные и отрицательные моменты реализации. При выборе о том что необходимо смотреть пункт а.
4. Подготовиться к созданию документации под модуль/крейт
5. Подготовить все необходимые тесты
6. Проверить код
7. Создать файлы с описанием почему уже можно и желательно перевести его в alfa: для модулей mod_{имя_модуля}.prealfa.md, для крейта crate_{имя_модуля}.prealfa.md, в них описать плюсы и минусы перевода.
8. Изменить PREALFA.md

### Найти ошибки
1. Проанализировать кодовую базу
2. Найти дублирующий код
3. Найти мертвый код
4. Найти непоследовательный код
5. Найти синтаксические ошибки кода
6. Найти ошибки реализации функций
7. Найти логические ошибки
8. Найти слишком "открытый" код (код в котором pub можно заменить на pub(crate) или вообще убрать pub)
9. Найти частично реализованные методы (методы в коде которых явно указано, что работаем только с памятью, а регистры оставляем на потом и подобное)
10. Найти небезопасный код
11. Проверить все тесты, выявить ошибки в них и на них
12. Внести всё в файл ERRORS.md

## Сборка и тестирование

```bash
cargo build                               # Сборка
cargo clippy                              # Линтер (есть warnings — ERRORS.md #23-#27, #47-#50)
cargo test --workspace                    # Все тесты (468 passed / 0 failed; +4 ignored в x86)
cargo test -p x86                         # Тесты CPU (обвязка tests/common/mod.rs, RUST_MIN_STACK не нужен)
cargo test -p dos                         # Тесты DOS (loader/path/find/lfn/int21/open_search/fs_config)
cargo test -p bus                         # PIC/PIT/Motherboard юнит-тесты
cargo test -p emu_config                  # Тесты загрузки конфига (TOML/JSON, environment)
cargo test -p emu_host                    # Тесты FramePacer (5)
cargo run Run test/test2 --graphics       # Запуск DOS-программы
cargo run Run test/build.bat --graphics   # Запуск BAT-файла
cargo run Run app/XCOM/GO.COM --graphics -w C:\\XCOM
./test.sh                                 # Полный прогон целевых программ
```

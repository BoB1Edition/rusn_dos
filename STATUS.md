# STATUS.md — Статус проекта rusn_dos

> Сводный статус по состоянию на **19.12.2026** (ветка `aibranch`, коммит e200e15 «фикс»).
> В периоде 13–19.12 выходили: 9452c41 «w6 close» (17.12, FramePacer/emu_host),
> e200e15 «фикс» (19.12, IVT-трамплины/gate/IRET) — см. CHANGELOG.
> Детализация багов — `ERRORS.md`, плана — `TODO.md`, целей — `GOALS.md`,
> времени — `docs/timing.md`, прерываний — `docs/interrupts.md`.

## Краткая сводка

**Проект:** rusn_dos — мультисистемный эмулятор на Rust (edition 2024), основная цель — IBM PC/DOS.

| Показатель | Значение |
|-----------|----------|
| Крейтов в workspace | 13 (+ бинарник `rusn_dos`; новый `emu_host`) |
| Активных систем | 1 (x86/DOS) + 6 заглушек (NES, Mega Drive, SNES, JVM, Saturn, Dreamcast) |
| Общая готовность (оценка) | **~67%** |
| Готовность ядра x86 (real mode) | ~93% |
| Готовность x87 FPU | ~75% |
| Готовность DOS API (INT 21h) | ~72% |
| Готовность VGA/SVGA | ~85% |
| Готовность BAT-интерпретатора | ~70% |
| Готовность тайминг-модели (такты→PIT 8254→PIC 8259A) | ~90% (грубые таблицы тактов; RTC/точность — TODO) |
| Готовность прерываний (IVT-трамплины/gate/IRET, T0.3.x) | ~92% (без RTC/INT 13h-мыши-звука) |
| Готовность конфигурации (`emu_config::load` + валидация) | ~95% (валидация части секций — расширяется) |
| Звук | ~2% (только конфигурация; `Pit::out()` готов к спикеру) |
| Падающих тестов | 0 (468 passed / 0 failed; +4 ignored WRONG-BEHAVIOR в x86) |

## Баги

Отслеживаются в `ERRORS.md` (реестр сквозной нумерации; `#N` — старые, `Б…/Q…` — конфиг/хроника).

| Категория | Открыто | Закрыто (последний период) |
|-----------|---------|---------------------------|
| CRITICAL | 0 | 2 (RCL/RCR, SHLD/SHRD UB) |
| HIGH | 2 (#3 bounds text_buffer, #7 Peripheral-диспетчеризация) | **#4 PIC, #6 дата** (13.12); **Б16 INT1 → debug trap** (19.12) |
| MEDIUM | 7 (#10, #11, #12, #13, #15, #41, #43) | **#5 run_window, #9 unwrap, #20 --mount, #37 бюджет** (+ #12/#14 ранее) |
| LOW | #17, #18, #22, #30, #36, #42, #44, #45, #46 + lint #23–27, #47–50 | RDTSC/INT 1Ah/calendar, INT1 — вне реестра |
| Актуальные из старого | #28 (заглушки), #31 (BSF/BSR/IMUL/WAIT), #33, #34, #35 | — |

**Закрыто 13–19.12.2026:** #4 (PIC-цепочка), #6 (дубли даты), #5 (`run_window()`),
#20 (`--mount`), #9 (unwrap suspend), #37 (бюджет тактов), Б16 (INT1 — debug trap,
прежний halt-stub), плюс вне реестра: RDTSC=счётчик (Б14), INT 1Ah/01h, idle-HLT,
часы/календарь, IVT-трамплины/gate/IRET (Q230–Q236), FramePacer (emu_host).

**Падающих тестов: 0.** 468 passed (+4 ignored WRONG-BEHAVIOR в x86):

| Крейт | Юнит | Интеграционные |
|-------|------|----------------|
| `bus` | 27 (PIC 11, PIT 9, Motherboard 3, …) | — |
| `x86` | 212 | 70 (вкл. `cycles_test` 5; +4 ignored) |
| `dos` | 44 (вкл. calendar 7, system 24, ivt 8) | 42 (путь/финды/LFN/loader/fs_config/open_search) |
| `emu_config` | 28 | — |
| `emu_diag` | 5 | — |
| `emu_host` | 5 (FramePacer: сетка, догон, сброс, fps 0) | — |
| `rusn_dos` (bin) | 35 (app.rs/main.rs) | — |

## Что работает

- **Прерывания (новое, 19.12)**: IVT-трамплины `F000:0200..05FF` (реальные
  инструкции), INT n → настоящий кадр (`push_frame`), нативные сервисы по gate
  (CS:IP == вход стаба), флаги результата — в кадр (Q235=B), неперехваченное
  исключение → `StopKind::ExceptionUnhandled` (Q232=B). INT1 — debug trap.
  Подробно — `docs/interrupts.md`.
- **Хост-цикл (новое, 17.12)**: `emu_host::FramePacer` — жёсткая сетка
  дедлайнов FPS (единственное легальное `Instant`, P4), применяется в
  `App::run*` и BAT-`child_loop`.
- **Время/тайминг (13.12)**: такты CPU (`x86/src/timing.rs`), частоты моделей
  (`model.rs`), `Machine::cycles/add_cycles` → **PIT 8254** (полный: режимы 0–5,
  latch, фронт IRQ0) → **PIC 8259A ×2** (каскад, ICW/OCW, EOI, rotate, spurious
  IRQ7) → IVT. Бюджет кадра в тактах, гостовые часы (`[time]
  deterministic/base_date`), единый календарь `dos::calendar`, INT 08h/1Ah
  (BDA-часы), RDTSC = счётчик. Подробно — `docs/timing.md`.
- **x86 80386+**: все однобайтовые опкоды + основное 0F, BCD (DAA/DAS/AAA/AAS),
  флаги, ModRM 16/32 + SIB, префиксы 66/67/REP/seg, `inhibit_interrupts`,
  REP-строки (переработка). Отсутствуют: BSF/BSR, IMUL 0F AF.
- **x87 FPU**: F80, арифметика, конверсия (BCD), состояние, ESC-диспетчер; нет трансцендентных.
- **DOS API**: консоль, файлы, атрибуты (43h), FindFirst/FindNext (DTA + 8.3-алиасы),
  дата/время (2Ah/2Ch через calendar), MCB (48h/49h/4Ah), EXEC (4B00h/4Dh), PSP (50h/51h/62h),
  SYSVARS (52h), country (38h), break (33h), parse filename (29h).
- **LFN на уровне ФС**: персистентные 8.3-алиасы, sidecar-атрибуты, открытие по алиасу,
  `FileSystem::apply_config`.
- **Конфигурация**: собственный загрузчик TOML/JSON по содержимому (Б99), типизованные ошибки,
  `deny_unknown_fields` (Q164), валидация секций (`[time]`, базы PIC, TZ, словари), CLI-оверрайды
  (`--log-format`/`--stop-format`/`--max-call-depth`/`--mount`), `-w d:\` переключает диск (Б272).
- **BAT**: echo/cd/cls/goto/if/set/pause/call/exit/rem, `%VAR%`, `--max-call-depth`,
  кадрирование через FramePacer.
- **VGA/SVGA**: текстовый 80×25, 13h, планарные 0Dh/0Eh/10h/12h, DAC, VBE 101h/103h/105h/112h,
  LFB, retrace от тактов (0x3DA).
- **BIOS/Железо**: INT 10h/12h/15h/16h/1Ah/08h/1Ch, INT 67h EMS 4.0, PIC/PIT/клавиатура 8042.
- **CLI**: `Run`/`Win` (Win реализован — окно + pump_events), диски/авто-монтирование, `--graphics`.

## Что не работает / ограничения

- BSF/BSR, IMUL 0F AF, WAIT (#MF) — ERRORS.md #31 (INT1 закрыт — debug trap).
- INT 21h: 39h/3Ah (MKDIR/RMDIR), 59h (extended error), 5Ch (locking), AH=71h-диспетчер
  (файловый слой готов), EXEC AL=01h/03h. INT 33h (мышь) — нет.
- EXEC: Entry-регистры ребёнка не обнуляются (#33), e_maxep не учитывается (#35).
- x87: трансцендентные (#42), #NM как halt (#41).
- BAT: CALL :label, FOR, SHIFT, set /a, set /p.
- Звука нет (только типы конфигурации + `Pit::out()`); RTC; точные таблицы тактов (T0.1.7).
- DPMI/защищённый режим — частично.
- `Peripheral::tick/mem_read/mem_write` — трейт-диспетчеризация мёртва (#7).
- Конфиг: валидация части секций (machine/sound/providers/ports/gui) — TODO.

## Сборка/тесты/CI

```bash
cargo build && cargo test --workspace   # OK: 468 passed / 0 failed / 4 ignored
cargo test -p bus                       # PIC/PIT/Motherboard (27)
cargo test -p emu_config                # конфиг (28)
cargo test -p emu_host                  # FramePacer (5)
cargo test -p dos -p x86                # DOS/x86 (интеграционные + юнит)
cargo clippy --workspace                # есть предупреждения (стиль + unused deps, ERRORS #47-#50)
./test.sh                               # целевые DOS-программы (tasm/build/биинг/XCOM-пробы)
```

CI (GitHub Actions) — **не настроен** (задача TODO, раздел 11). Тесты DOS повторяемы через
temp-каталоги; x86 — через обвязку `tests/common/mod.rs` (RUST_MIN_STACK не нужен).

## Риски / фокус следующего шага

1. **X-COM / Biing!** — целевые игры: пофайловый разбор полёта (INT 10h 13h-вывод отсутствует).
2. **Точность времени** — перевести грубую модель тактов на таблицы SDM (T0.1.7) и увязать
   с реальными frame-бюджетами игр; RTC.
3. **Звук** — главный «воспринимаемый» дефицит (спикер через `Pit::out()` — первый шаг, T4.3).
4. **Чистый clippy** и dead code — предпосылка перехода «бета → альфа».

## Источники

- `ERRORS.md` — реестр багов (открыто/закрыто, severity).
- `TODO.md` — план/дорожная карта с чекбоксами.
- `GOALS.md` — цели, приоритеты, этапы.
- `CHANGELOG.md` / `MEMORIES.md` — «что и когда менялось».
- `ALFA.md` / `BETA.md` / `PREALFA.md` — стадии зрелости крейтов.
- `docs/timing.md` — модель времени/тактов; `docs/interrupts.md` — IVT-трамплины/gate/IRET;
  `docs/testing.md` — организация тестов.
- `docs/config.md` — загрузка конфигурации (форматы, ошибки, environment, диски, workdir, [time]).

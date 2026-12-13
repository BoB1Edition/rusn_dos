# Время и такты: CPU timing → PIT → PIC → гостевые часы (T0.1.x)

Описывает, как эмулятор отсчитывает время (такты CPU, PIT 8254, PIC 8259A,
бюджет кадра, гостевые часы `INT 21h/2Ah-2Ch`, `INT 1Ah`). Реализация —
`crate/x86/src/timing.rs`, `crate/x86/src/model.rs`, `crate/bus/src/motherboard.rs`,
`crate/bus/src/peripherals/pit.rs`, `crate/bus/src/peripherals/pic.rs`,
`crate/dos/src/system.rs`, `crate/dos/src/calendar.rs`.

Ключевое свойство (P4): **эмулятор не использует хост-время внутри модели**.
Хост-часы участвуют только в точке входа — стартовой эпохе гостевых часов
(`base_date`), если она не задана в конфиге. Всё остальное время —
производная от счётчика тактов CPU.

```
cpu.step() → timing::instruction_cycles() → machine.add_cycles(n)
                                                  │
                                                  ├──> PIT: advance(ticks) (T0.1.3)
                                                  │       └──> IRQ0 фронт → PIC.trigger_irq(0)
                                                  ├──> Video: advance_cycles (retrace/0x3DA)
                                                  └──> cycles += n (счётчик машины)
```

## 1. Стоимость инструкции (`x86/src/timing.rs`, T0.1.1)

Грубая, но детерминированная модель: база 4 такта + накладные на префиксы.

- База — `BASE = 4` (простая регистровая инструкция).
- `0x66` — `PREFIX + WIDE` (+3): декод + дополнительная выборка/запись 32-битного
  операнда на 16-битной шине.
- `0x67`, `seg:` — `PREFIX` (+1).
- REP — `PREFIX + REP_ITERATION` (+3) на **одну итерацию**: одна строка за `step()`,
  поэтому накладные учитываются пофазно (Б206).
- LOCK — `PREFIX + LOCK` (+9).
- Холостой HLT (`idle`) — фиксированный квант `IDLE_CYCLES = 4` за `step()`.

Это НЕ точные таблицы SDM: цель — пропорциональность и детерминизм, а не
абсолютная точность. Точные таблицы по моделям — позже (T0.1.7, после T2.0).
Модель CPU в цене пока не участвует (цена model-agnostic).

`instruction_cycles(&cpu)` вызывается в `step()` **до** `prefixes.clear()` —
префиксы ещё живы. Чистая функция без состояния (тест
`cost_is_pure_and_deterministic`).

## 2. Модель CPU и частоты (`x86/src/model.rs`, T0.1.2/T0.1.3)

| Модель | Частота |
|--------|---------|
| i8086 | 4.77 МГц |
| i80186 | 8 МГц |
| i80286 | 12 МГц |
| i80386 | 33 МГц |
| **i486dx2 (default)** | 66 МГц |
| Pentium | 100 МГц |

Частоты — `NonZeroU32` (Q188=B: ноль — ошибка КОМПИЛЯЦИИ, не рантайма,
`const fn hz()`). Из конфига: `[cpu] model = "i486dx2"` (вводится через
`CpuModel::parse`).

## 3. Motherboard: счётчик тактов и транспорт к PIT/видео (T0.1.3)

`Motherboard` хранит `cycles: u64` и `cpu_hz: NonZeroU32`; `Machine::cycles()/
add_cycles()` — обязательные методы трейта.

`add_cycles(n)`:

1. Инкрементирует `cycles`.
2. Переводит такты CPU в тики PIT: `ticks = n * PIT_HZ / cpu_hz` (накопление остатка
   в `pit_acc`). Для реальных шагов — u64-путь, без `__udivti3` (Б296);
   u128-ветка только для гигантских шагов `n > u32::MAX`.
3. `pit.advance(ticks)` — каждый **фронт IRQ0 канала 0** → `pic.trigger_irq(0)`.
4. `video.advance_cycles(n, hz)` — retrace-тайминг порта 0x3DA (vblank прогрессирует
   от тактов, а не от wall-clock; тест `cycles_drive_video_retrace`).

Проверка границы двух путей конверсии — тест `pit_conversion_paths_agree_at_boundary`.

## 4. PIT 8254 (`bus/src/peripherals/pit.rs`, T0.1.3)

Каналы 0x40–0x42, управление 0x43. Три канала, режимы 0–5:

- **Mode 0** — one-shot: OUT низкий до терминального счёта, затем высокий.
- **Mode 2** — rate generator: низкий импульс в последнем тике периода.
- **Mode 3** — square wave: высокий `(N+1)/2` тиков, низкий остаток
  (Q193=B: фаза моделируется для всех каналов; нечётный reload — высокий на 3 из 5).
- Mode 1/5 — отложенный one-shot (упрощение Б291: работают как 0);
  mode 4/5 — one-shot уровень (Б292).
- Datasheet-алиасы: mode 6 ≡ 2, mode 7 ≡ 3.

Программирование: RW=1 (LSB), RW=2 (MSB), RW=3 (оба байта), `reload == 0` → 65536
(modes 2/3). Latch-команда (RW=00) замораживает значение для чтения; чтение отдаёт
LSB затем MSB. BCD-флаг хранится, счёт всегда двоичный (Б291).

Состояние ПОСЛЕ POST: канал 0 = mode 3, reload 0 (65536), запущен (`Pit::new`).

`advance(ticks)` — O(1): деление на период, возвращает число фронтов OUT (0→1)
канала 0 (Q194=A: канал 0 поднимает IRQ0 через PIC, прямой доставки INT 08h нет).

Порт 0x61 (speaker) — отдельная задача (T4.3); `Pit::out(channel)` уже отдаёт
уровень OUT для будущего спикера.

> Старый wall-clock «заглушка» и `tick()` удалены (Б41).

## 5. PIC 8259A ×2 (`bus/src/peripherals/pic.rs`, T0.2.1)

Два каскадированных чипа: master на 0x20/0x21 (база 08h), slave на 0xA0/0xA1
(база 70h), slave на `IRQ2` мастера. Состояние ПОСЛЕ POST (Q209=A): маски
master `F8h`, slave `FFh`, edge-triggered, 8086-режим.

Поддерживается:

- ICW1–ICW4 последовательность (перепрограммирование базы), OCW1 (маска),
  OCW2 (EOI specific/nonspecific, rotate, set priority, EOI on rotate),
  OCW3 (RR/RIS — чтение ISR/IRR, SMM special mask, poll).
- Каскадирование: вектор от slave, ISR у обоих чипов, EOI обоим;
  замаскированный запрос slave → истинный spurious IRQ7 (вектор master+7),
  запрос не теряется (остаётся в IRR).
- Приоритетная ротация, блокировка младших и равного приоритета до EOI.
- Poll (OCW3), `read_cmd()` по OCW3.
- Упрощения (Б305): level-triggered хранится, но линии не отслеживаются;
  SFNM хранится, вложенность slave не моделируется.

API:

- `trigger_irq(irq 0..15)` — защёлкнуть линию (8–15 через IRQ2 мастера).
- `has_pending()` — дешёвый арбитраж.
- `pending_vector()` — предсказание (тест: совпадает с `acknowledge()`).
- `acknowledge()` — признать линию, вернуть вектор, выставить ISR, сбросить cascade.
- Проекции состояния для тестов: `master_irr/isr/mask`, `slave_irr/isr/mask`.

Базы фиксированы (Q210=A): `[interrupts] pic_master_base/pic_slave_base` в конфиге
проверяются на 08h/70h и иначе — ошибка валидации (`InterruptsConfig::validate`).
Константы `bus::peripherals::pic::{MASTER_BASE, SLAVE_BASE}` = тем же значениям
(тест `pic_bases_match_config_schema`).

## 6. Бюджет кадра и цикл (T0.1.5)

`DosSystem::step_frame(display)` исполняет не «число инструкций», а **бюджет в
тактах**: `frame_cycles = cpu_hz / fps` (fps из `TimeConfig`, минимум 1;
`fps=0` вручную трактуется как 1 — страховка от деления на ноль).

```
while !cpu.is_stopped() && cycles - start < frame_cycles:
    if suspended:             # ожидание клавиши
        step()                # idle-квант: время идёт, guest-код не исполняется
        every 256 idle: pump_events + poll_keys + render dirty
        if key: resume + re-dispatch(original INT)
    step()                    # одна инструкция: такты от timing::instruction_cycles
    if exec_request: start_child()
    if child finished: finish_child()
    every 256 steps: poll keys
render dirty (если есть)
```

Idle-HLT (T0.2.4): HLT при IF=1 не выбирает инструкции, но продвигает время
`IDLE_CYCLES` за `step()` — иначе PIT не выстрелит и проснуться некому (Q184=A).
Ребёнок в idle ещё жив (`is_stopped()`, не `halted`): кадр не завершается на
idle-HLT.

## 7. Гостевые часы (T0.1.4)

`DosSystem::guest_clock() -> (secs, hundredths)`:

- **`time.deterministic = true`** (default) — время = `base_secs + cycles / cpu_hz`
  (+ процент тактов в сотых долях секунды). Детерминированно: одинаковый код и
  конфиг → одинаковое время.
- **`time.deterministic = false`** — `SystemTime::now()`, секунды +
  `subsec_millis / 10` сотых.

Стартовая эпоха `clock_base_secs`:

- `[time] base_date = "YYYY-MM-DD"` — голый UNIX-момент 00:00 UTC этого дня
  (парсер `calendar::parse_date`, диапазон 1980..2107; невалидная дата — ошибка
  валидации конфига, в коде — `log::warn` + эпоха хоста);
- иначе — текущее время хоста.

`guest_local_secs()` добавляет `tz_offset_minutes` из `[filesystem]` (±1440,
проверяется `FilesystemConfig::validate`). INT 21h/2Ah/2Ch клампается через
`calendar::clamp_to_dos_range` (1980-01-01 .. 2107-12-31 23:59:58), поэтому
отрицательный TZ на границе эпохи не даёт год 1979 (тест
`negative_tz_at_dos_epoch_clamps_year`).

## 8. Календарь (`crate/dos/src/calendar.rs`, Q200=A)

Единый модуль дат: пролептический григорианский (алгоритм Hinnant).

- `days_from_civil` / `civil_from_days` — день ⇄ (год, месяц, день).
- `weekday_from_days` — 0=Sun..6=Sat (1970-01-01 — четверг).
- `dos_date` / `dos_time` — упаковка в битовые поля DOS.
- `dos_datetime_from_unix(secs)` — с клампом 1980..2107.
- `parse_date("YYYY-MM-DD")` — строгий, один владелец формата (используется и
  `App::validate`, и кодом `base_date`).

Потребители: `filesystem/find.rs` (даты файлов), `interrupts/dos/misc.rs`
(2Ah/2Ch). Дубль старого алгоритма из обоих мест удалён (починена ERRORS.md #6).

## 9. BDA-часы: INT 08h / 1Ah

- **INT 08h (IRQ0)** — `bios::handle_int08`: инкремент `BDA 0x046C` (с wrapped
  midnight 0x001800B0 и флагом 0x0470), цепочка на пользовательский INT 1Ch,
  EOI мастера (`out 0x20, 0x20`).
  - Цепочка 1Ch — **только когда гость не припаркован в шиме INT 16h** (Б309):
    во время `suspended` дежурные нативные обработчики крутятся, но far call в
    guest-код запрещён — ему некуда вернуться. Пользовательский 1Ch откладывается
    на следующий тик.
- **INT 1Ah/00h** — читает BDA-тики как есть (Q197=A): CX:DX = `0x046C`,
  AL = midnight-флаг `0x0470`, флаг сбрасывается чтением. **INT 1Ah/01h** —
  записывает установленное значение в `0x046C` (раньше игнорировалось).
- RDTSC (`0F 31`) — теперь возвращает накопленный счётчик машины (Б14), а не 0.

## 10. Единицы и детерминизм (сводка правил)

- Все расчёты времени — целочисленные (u64 такты, u64 тики), без `Instant` в модели.
- Хост-время допустимо только в `DosSystem::new` (эпоха) и при
  `deterministic = false`.
- Одинаковый конфиг + одинаковый код ⇒ одинаковые такты и одинаковая
  гостовая дата/время (тесты `frame_budget_is_deterministic`,
  `cycles_are_deterministic`).
- При добавлении «живого» времени в модель — сначала согласовывать шаг с этим
  документом (правило P4 из MEMORIES.md).

## Ключевые тесты

- `crate/x86/tests/cycles_test.rs` (5): старт/рост счётчика, детерминизм,
  REP-цена пропорциональна итерациям, RDTSC = счётчик, префикс удорожает.
- `crate/bus/src/peripherals/pit.rs` (9 юнит): IRQ0 раз за период, square wave с
  нечётным reload, LSB+MSB, latch, mode 6≡2, состояние после POST.
- `crate/bus/src/peripherals/pic.rs` (11 юнит): POST-маски, cascade с
  re-assert, приоритеты, EOI, ICW-последовательность, OCW3, rotate,
  spurious IRQ7, `pending_vector` ≡ `acknowledge`.
- `crate/bus/src/motherboard.rs` (3 юнит): retrace от тактов, IRQ0 через PIT→PIC,
  согласованность путей конверсии.
- `crate/dos/src/system.rs` (13 юнит): IRQ0→BDA через PIC, бюджет кадра,
  детерминизм, idle-HLT, wake по IRQ0, `cli;hlt` — фатальный стоп
  (`StopKind::HaltedIfClear`), Б309-отложенные guest-IRQ при парковке.
- `crate/dos/src/calendar.rs` (7 юнит): roundtrip дат, weekday, parse_date,
  клампы.

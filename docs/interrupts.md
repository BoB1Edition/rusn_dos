# Прерывания: IVT-трамплины, gate-исполнение нативных сервисов, IRET-механика (T0.3.1…T0.3.3)

Описывает, как эмулятор обрабатывает программные (INT n) и аппаратные (IRQ)
прерывания и исключения в real mode. Реализация — `crate/dos/src/ivt.rs`,
`crate/x86/src/instructions/system/interrupt.rs`, `crate/dos/src/system.rs`
(step/gate/run_native_service), `crate/bus/src/machine.rs`
(`Machine::exception_unhandled`).

Ключевые решения периода 17–19.12.2026 (Q230–Q236, Б312/Б313):

- **Трамплин — НЕ выдуманный опкод, а реальные инструкции в памяти BIOS** (P7).
  Все 256 векторов IVT указывают на свой 4-байтовый стаб в `F000:0200..F000:05FF`.
  Гость может перехватить любой вектор — тогда IVT указывает на его код.
- **INT n ВСЕГДА кладёт настоящий кадр** FLAGS/CS/IP (Q231=B, R11 `push_frame`).
  Нативного «короткого пути» без кадра нет. Возврат из сервиса — настоящий IRET.
- **Нативный сервис запускается по адресу трамплина** (gate): когда CS:IP == входу
  стаба нативного вектора, `DosSystem::step()` исполняет сервис ДО выборки
  инструкции; затем CPU сам прогоняет стаб и IRET.
- **Флаги результата пишутся в кадр** (Q235=B): IRET снимает флаги ИЗ кадра,
  поэтому сервис патчит образ FLAGS в кадре — ровно как настоящий DOS.
- **Неперехваченное исключение → отчёт** `StopKind::ExceptionUnhandled` (Q232=B,
  Q236=A), а не тихий IRET/цикл. Раскладку IVT x86 не знает — отвечает система
  (`Machine::exception_unhandled`).

## 1. Трамплины (стабы) в BIOS-области

`crate/dos/src/ivt.rs`:

| Константа | Значение | Смысл |
|-----------|----------|-------|
| `BIOS_SEG` | `0xF000` | сегмент BIOS-обработчиков |
| `STUB_BASE` | `0x0200` | начало таблицы трамплинов (НЕ 0100 — старая точка INT 67h растворилась, Б312) |
| `STUB_STRIDE` | 4 | 4 байта на вектор |
| `STUB_END` | `0x0600` | конец таблицы (`STUB_BASE + 256*4`) |
| `IRET_EPILOGUE` | `0x00FE` | общий IRET-эпилог: «сервис завершён» (в слот INT 16h CF не влезает) |

`stub_ip(vector) = STUB_BASE + vector * 4` — вход стаба вектора.

`write_stubs()` пишет в физическую память `F000:0200..` реальные байты
(unit-тесты проверяют, что это инструкции, а не нули — P7):

- **Индивидуальные стабы** (по умолчанию): `nop; nop; nop; iret` (`90 90 90 CF`).
- **Вектор 08h** (IRQ0): `int 1Ch; nop; iret` (`CD 1C 90 CF`) — **цепочка 1Ch
  настоящей инструкцией** (Б313). Адрес возврата кладёт CPU, а не нативный
  `raise_interrupt` — тик ровно один, двойного тика BDA нет.
- **Вектор 16h** (клавиатура): `sti; hlt; jmp $-4` (`FB F4 EB FC`) — **цикл
  ожидания клавиши реальным гостевым кодом** (Q234=B). `jmp -4` возвращается на
  ВХОД стаба, где gate снова запускает нативную проверку буфера; HLT позволяет
  IRQ0 (или клавиатурному IRQ) разбудить гостя.

`init_ivt()`: пишет стабы и ставит **все 256 векторов** на свои трамплины.
«Дефолт» больше не «CS=0xF000 и произвольный IP», а точный адрес
`F000:stub_ip(v)` — перехват распознаётся сравнением адресов (Q236=A,
`is_default()`).

## 2. Таблицы векторов: NATIVE_VECTORS и EXCEPTION_VECTORS

```rust
pub const NATIVE_VECTORS: &[u8] = &[0x08, 0x09, 0x10, 0x12, 0x15, 0x16, 0x1A, 0x1C, 0x20, 0x21, 0x2F, 0x67];
pub const EXCEPTION_VECTORS: &[u8] = &[0x00, 0x01, 0x03, 0x04, 0x05, 0x06, 0x07];
```

- `is_native(v)` — вектор имеет нативную реализацию. Таблица **единственный
  владелец ответа «что обслуживаем сами»** (Q230=A). Паритет с ветками
  `interrupts::dispatch` закреплён юнит-тестом `native_table_matches_dispatch`
  (P2): диспетчер и таблица разойтись не могут.
- `EXCEPTION_VECTORS` — исключения real mode. **0x08 здесь НЕТ**: в real mode это
  IRQ0, а не #DF; 0x02 (NMI) тоже нет — аппаратное, не fault.
- `native_vector_at(cs, ip)` — какой нативный вектор начинается по этому CS:IP.
  **Ровно вход стаба, не середина**: попадание на NOP/IRET сервис не запускает.

## 3. Инициализация IVT

Все векторы → `F000:stub_ip(v)`. Гость перехватывает вектор через
INT 21h/AH=25h обычной записью в IVT; система распознаёт перехват по
`is_default() == false`.

| Диапазон физической памяти | Что лежит |
|---------------------------|-----------|
| `0x00000–0x003FF` | IVT (256 × 4 = segment:offset) |
| `0xF0200–0xF05FF` | трамплины (4 байта × 256) |
| `0xF00FE` | IRET-эпилог |

## 4. Механика кадра (x86): push_frame, fault, IRET

`crate/x86/src/instructions/system/interrupt.rs`:

- `push_frame(cpu, machine, vector)` — **единственный владелец механики кадра**
  (R11): push16 FLAGS → push16 CS → push16 IP, сброс IF/TF в живых флагах
  (в кадре сохраняется ИСХОДНЫЙ образ — см. патч в §5), переход по `IVT[vector]`.
- `software_interrupt(cpu, machine, vector)` — trap: адрес возврата уже за
  инструкцией (IP продвинут выборкой) → `push_frame`.
- `fault(cpu, machine, vector)` — адрес возврата — начало инструкции
  (`instruction_start_*`); затем, если `machine.exception_unhandled(vector)` —
  фатальный отчёт `StopKind::ExceptionUnhandled` (Q232=B/Q236=A), иначе
  `push_frame` (гость перехватил вектор — настоящий переход к гостю).
- `int3`/`into` — по флагам (INTO) идут в `push_frame`/`fault`.
- `int1` (0xF1) — **debug trap**: `software_interrupt(cpu, machine, 1)` (закрыт
  прежний halt-stub, Б16/T0.3.5; тест `int1_delivers_debug_trap`).

IRET (в `interrupt.rs`) — снимает FLAGS/CS/IP с вершины стека. Никаких
«тихих» веток: необработанное поведение — отчёт, цикла нет.

## 5. Gate и патч флагов в кадре (DosSystem)

`DosSystem::step()` (gate, Q231=B):

```
1. Если CS:IP == входу стаба нативного вектора → run_native_service(v)
   (сервис исполняется ДО выборки инструкции стаба)
2. cpu.step() — CPU выбирает инструкцию стаба (90/CF или CD 1C/FB F4 EB FC)
   и исполняет её с НАСТОЯЩИМ кадром
3. После step(): арбитраж INTR (тень STI/MOV SS уже перенесена)
```

`run_native_service(vector)`:

- Кадр после INT/pushf+call far: `[SP]=IP, [SP+2]=CS, [SP+4]=FLAGS`.
- `dispatch(vector)` исполняет сервис.
- Результат-флаги пишутся в кадр: `[SP+4] = (сохранённые & !STATUS) | (живые & STATUS)`,
  где `STATUS = CF|PF|AF|ZF|SF|OF`. **IF/TF/DF/IOPL — из исходного кадра**:
  прерывания после IRET возвращаются в состояние вызывающего.
- `raise_interrupt(vector)` (IRQ) — просто `push_frame` (R11): один владелец
  механики кадра с INT n.

Это значит: сервис (например INT 21h/AH=3Dh при ошибке) выставляет CF в живых
флагах, gate кладёт их в кадр, IRET применяет кадр — гость видит CF из кадра.

## 6. INT 16h: ожидание клавиши реальным циклом (Q234=B)

Стаб 16h = `sti; hlt; jmp -4`:

- Гость делает `int 16h` → `push_frame` → переход на `F000:0258`.
- gate видит вход стаба → `run_native_service(0x16)`.
- `handle_int16` AH=00h/10h при пустом буфере НЕ завершается: IP остаётся на
  входе стаба, `suspend_for_key(0x16)` (помечает `suspended`), CPU исполняет
  стаб: `sti` (разрешает IRQ) → `hlt` (idle-HLT: время идёт тактами) → `jmp -4`
  снова на вход → gate снова проверяет буфер.
- Клавиша есть: сервис завершается (`complete=true`), `suspended=None`, IP →
  `IRET_EPILOGUE` (общий `iret`), CPU снимает кадр — гость получает AX=ключ.
- AH=01h (проверка) — неблокирующая: выставляет ZF, IRET всегда.
- AH=02h/12h объединены: `AL = shift_flags`.

`batch/child_loop` и `App::run*` при `suspended` НЕ крутят свои idle-циклы:
машина сама в стабе. `pump`/опрос клавиатуры идут в `step_frame()`
(каждые 256 шагов), рендер — по dirty после кадра. При
`no_stdin_keys`/`--no-stdin-keys` без дисплея `suspended` — фатальная ошибка
(`NO_STDIN_MSG`/`NO_STDIN_KEYS_ERR`).

## 7. IRQ0 и цепочка 1Ch

- Фронт PIT канала 0 → `pic.trigger_irq(0)` → арбитраж в `DosSystem::step()`
  (`can_accept_intr` + `pic.has_pending`) → `acknowledge()` → `resume()` →
  `raise_interrupt(08h)` = `push_frame` (см. docs/timing.md).
- Стаб 08h = `int 1Ch; nop; iret`: нативный `handle_int08` тикает BDA и шлёт EOI
  (в кадре), затем CPU исполняет `int 1Ch` — идёт **гате-проверка вектора 1Ch**:
  если перехвачен гостем — `push_frame` на гостя (BF313, тик ровно один),
  если нативный/дефолт — `dispatch(0x1C)` (лог).
- Прежний «запрет цепочки 1Ch при парковке» (Б309) снят как отдельный механизм:
  во время ожидания в стабе 16h гость в HLT (`is_halted`), CPU не исполняет
  инструкции, поэтому guest-обработчик 1Ch не может стартовать сам по себе.

## 8. Добавление нового нативного вектора

1. Обработчик: ветка в `crate/dos/src/interrupts/mod.rs` (`dispatch`).
2. В таблицу `ivt::NATIVE_VECTORS` — число и порядок таблицы закреплены тестами
   (`native_table_matches_dispatch`, `native_table_is_sorted_and_unique`).
3. Если вектору нужен особый стаб (как 08h/16h) — ветка в `stub_bytes()`
   (`⚙ 90 90 90 CF` по умолчанию).
4. Тесты: юнит в `ivt.rs` (раскладка, реальные инструкции, перехват),
   интеграционные в `system.rs` (кадр/IRET, CF-патч, chain 1Ch, ожидание 16h).

Вектор с нативной реализацией НЕ должен оставаться в `dispatch` без записи в
`NATIVE_VECTORS` — паритет проверяется в тесте.

## Ключевые тесты

- `crate/dos/src/ivt.rs` (8 юнит): раскладка стабов, реальные инструкции
  (NOP/IRET, CD-1C-цепочка, FB-F4-EB-FC), `native_vector_at` (только входы),
  все векторы по умолчанию и распознавание перехвата, таблица исключений,
  паритет dispatch/`NATIVE_VECTORS`, сортировка/уникальность.
- `crate/dos/src/system.rs` (44 юнит total; из них новые): INT 21h кладёт кадр и
  IRET возвращает (`int21_pushes_real_frame_and_iret_returns`), CF доживает до
  кадра (`service_carry_survives_iret_and_if_restored`), путь
  `pushf + call far [old_vector]` работает, цепочка 1Ch ровно один тик
  (`int08_chains_guest_1c_via_real_instruction`, Б313), ожидание 16h в стабе и
  завершение по клавише (`int16_waits_in_stub_and_completes_on_key`), неперехваченное
  исключение → отчёт (`unhandled_exception_reports_not_silent_iret`, Q232=B),
  перехваченное исключение → переход к гостю (`hooked_exception_jumps_to_guest_handler`).
- `crate/x86/tests/system_test.rs`: `int1_delivers_debug_trap`.

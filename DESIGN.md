# DESIGN.md — Дизайн эмулятора rusn_dos

## Философия

rusn_dos спроектирован как **модульный мультисистемный эмулятор** с приоритетом IBM PC/DOS. Ключевые принципы:

1. **Разделение ответственности**: CPU (x86 crate) не знает о DOS или периферии — он работает через трейт `Machine`
2. **Модульность через трейты**: `Cpu`, `Machine`, `Peripheral`, `Display` — абстракции для замены компонентов
3. **Zero-cost абстракции**: `NullTracer` оптимизируется компилятором, `#[inline(always)]` на критических путях
4. **DOS как слой, а не ядро**: DOS обёртка (DosSystem) связывает CPU + шину + файловую систему, но не встроена в CPU
5. **Нативный сервис — только через настоящий кадр**: INT n ВСЕГДА кладёт кадр
   (`push_frame`, R11); нативный сервис запускается по адресу трамплина (gate,
   Q231=B), статус-флаги результата пишутся в образ кадра (Q235=B), возврат —
   настоящий IRET. Неперехваченное исключение → отчёт `StopKind::ExceptionUnhandled`
   (Q232=B/Q236=A). См. `docs/interrupts.md`
6. **Окружение DOS как конфигурация**: `EnvironmentConfig` (PATH/COMSPEC/PROMPT) живёт в `emu_config` и строится в PSP, а не хардкодится в загрузчике. Ключи нормализуются к верхнему регистру, `get()` регистронезависим, коллизии разрешаются детерминированно (Б269/Б271, Q144=A)
7. **Единый отчёт об остановке**: фатальная остановка — `x86::stop::{build,finish,halt,halt_modrm}`, данные — `emu_diag::StopReport` (regs/prefixes/modrm/fpu/port/dos), формат — текст или JSON. Никакой ручной halt-логики на местах. Слои дополняют отчёт своими полями (x86 — регистры/FPU, dos — PSP/AH, bus — порт)
8. **Лист-крейт диагностики**: `emu_diag` не знает про CPU/шину/DOS — только сериализуемые структуры и форматы; используется и x86, и dos, и будущими системами
9. **Время — производная от тактов CPU (P4)**: эмулятор не использует host-время внутри модели. `timing::instruction_cycles()` → `Machine::add_cycles(n)` → PIT-тики (1.193182 МГц) → IRQ0 → PIC → IVT; гостевые часы = эпоха + `cycles/hz` (детерминированный режим) или host-время (`[time] deterministic=false`). Единый календарь `dos::calendar` (Hinnant, кламп 1980..2107). См. `docs/timing.md`. Host-`Instant` допускается ТОЛЬКО в `emu_host::FramePacer` (кадрирование хост-цикла, T0.1.8) — `DosSystem` о нём не знает.

## Ключевые архитектурные решения

### 1. `Machine` trait как системная шина

CPU обращается к памяти, портам и прерываниям только через `&mut dyn Machine`. Это позволяет:
- Подменять реализацию шины (Motherboard для реального железа, CpuBus для тестов)
- Добавлять MMIO, перехватывать доступ к памяти для видео/ROM
- Легко тестировать CPU изолированно

Время в трейте: `cycles()`/`add_cycles()` — счётчик тактов машины и «прокрутка» времени.
CPU добавляет такты за инструкцию (`timing::instruction_cycles()`), Motherboard переводит
их в тики PIT и видео-retrace.

### 2. `CpuBus` — мост между CPU и DOS

```
X86Cpu::step(&mut self, machine: &mut dyn Machine)
               │
               ▼
         CpuBus { mem: &mut Motherboard }
         (реализует Machine через Motherboard)
               │
               ▼
         DosSystem::step() — GATE (до выборки инструкции):
         CS:IP == вход стаба нативного вектора (F000:stub_ip(v))
         → run_native_service(v) = dispatch + патч статус-флагов в кадре
               │
               ▼
         cpu.step() — CPU исполняет стаб (90/CF, CD 1C, FB F4 EB FC)
         и снимает кадр настоящим IRET
```

CPU не знает раскладку IVT: «нативно или нет» отвечает сам стаб (адрес входа),
а «исключение не перехвачено» — `Machine::exception_unhandled()` (Q236=A).

### 3. Неблокирующий ввод (INT 16h)

Проблема: INT 21h/AH=01h (и INT 16h/AH=00h) должен ждать нажатия клавиши, но эмулятор не может блокироваться (в графическом режиме нужно обновлять экран и опрашивать окно).

Решение (19.12.2026, Q234=B): ожидание — **реальный гостевой цикл в стабе INT 16h**
(`F000:0258`: `sti; hlt; jmp $-4`). `handle_int16` при пустом буфере НЕ завершает
сервис: `suspend_for_key(0x16)` помечает `suspended: Option<u8>`, IP остаётся на
входе стаба; CPU исполняет `hlt` (время идёт тактами, IRQ0 будит), затем `jmp -4`
снова на вход — gate снова вызывает нативную проверку буфера. Клавиша появилась →
сервис завершается (`suspended=None`), IP → `ivt::IRET_EPILOGUE` (`F000:00FE`,
общий `iret`), кадр снят — гость получил AX. В `step_frame()` нет отдельной ветки
suspend: окно/клавиатура опрашиваются каждые 256 шагов, рендер — по dirty.
Host-цикл кадрируется `emu_host::FramePacer` (T0.1.8).

### 4. Нативные vs внешние прерывания, трамплины

Все 256 векторов IVT по умолчанию указывают на свои 4-байтовые стабы в
`F000:0200..F000:05FF` — **реальные инструкции** (`90 90 90 CF`; у 08h —
`CD 1C 90 CF` — цепочка 1Ch; у 16h — `FB F4 EB FC` — цикл ожидания). INT n всегда
кладёт кадр (`push_frame`). Нативный вектор распознаётся по адресу (CS,IP) == входу
стаба (`ivt::native_vector_at`), а не по «CS=0xF000». Гость, перехвативший вектор
через INT 21h/AH=25h, получает настоящий переход на свой код. Паритет таблицы
`NATIVE_VECTORS` с ветками `interrupts::dispatch` закреплён тестом (Q230=A).

### 5. BAT-интерпретатор как оболочка (вариант B)

.BAT/.CMD файлы интерпретируются в Rust на уровне COMMAND.COM (`crate/dos/src/bat/runner/` — подкаталог с модулями `exec`, `commands`, `resolve`, `flow`, `types`, `util`). Каждая дочерняя программа (COM/EXE) загружается в **свежий** `DosSystem` через `loader::load_executable()`. Состояние оболочки (CWD по дискам, текущий диск, переменные окружения, errorlevel, echo) живёт в `ShellState` (Rust) и переносится в ребёнка перед стартом (`run_external()`), а после завершения читается обратно. Преимущества перед повторным использованием одного `DosSystem`: нет утечек снимков регистров/PSP/памяти между программами, изоляция ошибок ребёнка.

### 6. EXEC (INT 21h/AH=4Bh) — вложенные процессы

DOS-программа может запускать ребёнка через `exec_program()` (регистрирует `ExecRequest`) и `AH=4Dh` (`get_return_code()`). Цикл `step_frame()` обнаруживает `exec_request` и вызывает `ProcessManager::start_child()` (crate/dos/src/process.rs): снимок родителя (память, CPU, DTA, break_check, tracer) сохраняется в `parent_stack` (тип `ParentSnapshot`), ребёнок загружается in-place по пути из параметрического блока ES:BX, command tail и FCB копируются в PSP ребёнка. По `halt`/`program_terminated` вызывается `finish_child()` — восстанавливается снимок родителя, освобождается MCB ребёнка, возвращается AX=exit code/CF=0, код ребёнка доступен через `child_exit_code`/`child_exit_type`. Для трассировки ребёнку назначается отдельный tracer (`logopcode_<имя>.txt`).

### 7. `instruction_bytes` для трассировки

Каждый `fetch_u8()` не только инкрементирует EIP, но и сохраняет байт в `instruction_bytes`. Это позволяет tracer'у логировать полную последовательность байт инструкции без повторного чтения из памяти.

### 8. Единая точка фатальной остановки (`x86::stop`)

Вместо четырёх дублей halt-логики (`log + halted = true + сброс трассы`) все фатальные остановки проходят через `crate/x86/src/stop.rs`:

```
stop::build(cpu, kind, detail)  → StopReport (regs/prefixes/modrm/fpu, bytes, cs:ip начала инструкции)
stop::finish(cpu, report)       → log::error(text) + cpu.stop = Some(report) + halted = true + tracer.flush()
stop::halt / stop::halt_modrm   → build + finish
```

- Слои дополняют отчёт: dos (`interrupts/mod.rs`) добавляет `DosSnap {ah, al, psp, exit_code}` для векторов без обработчика; инструкции x87 — `FpuSnap` через `halt_modrm`.
- Отчёт доступен в текстовом (`StopReport::to_text`) и JSON (`to_json`) виде; `TraceFormat` управляет форматом трассы (Default/Fixed; DosBox/Json — заглушки).

### 9. x87 FPU — программная эмуляция

`crate/x86/src/fpu/` — программная эмуляция сопроцессора x87 (387):

- **`F80`** — 80-битный расширенный формат IEEE-754: знак, 15-битная экспонента, 64-битная мантисса. Хранит класс (`F80Class`) для special values (NaN/Inf/Denormal/Zero).
- **`arith`** — каталог распакованной (unpacked) арифметики: `basic.rs` (`add/sub/mul/div/sqrt`), `cmp.rs` (`cmp/ftst`), `integer.rs` (`round_to_integer`), `util.rs` (Unpacked, GRS-сдвиги, `round_pack`), `types.rs` (4 режима округления `RoundingMode`, флаги исключений `ExceptionFlags`: invalid/denormal/zero-div/overflow/underflow/precision).
- **`convert`** — конверсия F80 ↔ i16/i32/i64/f32/f64/BCD (80-битные BCD 18 цифр).
- **`state`** — `FpuState` (CW/SW/TOP/Tag/стек 8 регистров), `Stats` биты исключений.
- **`esc`** — диспетчер ESC-опкодов D8–DF (`execute_esc`): проверка CR0.EM/TS → #NM (в нашем случае halt+лог), декод ModRM, вызов операций, unmasked-исключение → halt+лог. Необработанные кодировки → `stop::halt_modrm(StopKind::FpuEsc, ...)`.
- Каждое ESC-прерывание выполняет одну инструкцию x87; точность — отдельные юнит-тесты (arith 59, convert 42, f80 12, state 19, control 4, esc 34).
- Разбивка fpu по каталогам (19.12): `arith/` (basic/cmp/integer/util/types),
  `convert/` (int/float/bcd/util), `state/` (tag/fpu), `esc/` (d8/d9/dc/dd/misc);
  крупные файлы dos/`system.rs` и x86/`group.rs` тоже разбиты на подкаталоги.

### 10. Файловая система: единый резолвер пути, 8.3-алиасы, sidecar-атрибуты

DOS-программы ждут 8.3-имена и DOS-атрибуты, а хост — case-sensitive ФС с длинными именами.
Решение (28.11.2026):

- **Единый резолвер** `path.rs`: `split`/`walk`/`walk_alias` — и файловая система, и BAT-интерпретатор,
  и `src/app.rs` идут одним путём: разбор → проход компонент (case-insensitive) → обратный поиск
  алиаса. Избавились от трёх ручных вариаций case-insensitive-циклов.
- **Персистентные 8.3-алиасы**: при первом листинге длинное имя получает детерминированный короткий
  алиас (`LONGFI~1.TXT`), который сохраняется в sidecar `<mount>/fs_attr.toml` и переживает
  перезапуск. Открытие по алиасу (`host_name_for_alias`) находит реальный файл хоста.
- **Атрибуты**: явный атрибут (AH=43h/AL=01) кладётся в sidecar; без явной записи атрибут выводится
  из host-metadata (`host_attr_pub`) + признак директории (`0x10`). Служебные файлы sidecar невидимы гостю.
- Итог: гость видит «нормальный DOS-каталог», хост остаётся нетронутым (sidecar-файлы
  `.rusn_write_probe`/`fs_attr.toml`/`*.tmp` прячутся из листинга/open/create/delete).

### 11. Конфигурация: собственный загрузчик, формат по содержимому (T0.7.1)

Вместо стороннего крейта `config` (0.15.27) разбор конфига полностью переехал в `emu_config`
(`crate/emu_config/src/load.rs`, 30.11.2026):

- **Формат определяется содержимым** (`detect()`): текст, начинающийся с `{` (после BOM/пробелов),
  — JSON, всё остальное — TOML. Однозначность: TOML на верхнем уровне не может начинаться с `{`.
- **Типизованные ошибки** — `ConfigError::{Io, Toml, Json}` (реализует `Error`, `source()`,
  `is_not_found()`); `parse(&str)` подставляет имя файла в ошибку через `with_path`.
- **Семантика ошибок** (Q143=B, Б102):
  - явный `-c FILE` → `read()`: отсутствие/битость — фатально (без дефолтов);
  - без `-c` → `read_if_exists(config.toml)`: отсутствие файла — `None` → `App::default()`.
- Так формат и источник ошибок едины для CLI и GUI (не дублируется детект формата).
- См. `docs/config.md`, а также `-w d:\` может переключать текущий диск (Б272, `apply_workdir`).

### 12. Прерывания/исключения: трамплины, gate, кадр (T0.3.x, 19.12.2026)

Полная схема — `docs/interrupts.md`. Ключевое:

- IVT: 256 векторов → 4-байтовые стабы `F000:0200..05FF` (реальные инструкции);
  INT n всегда кладёт кадр (`push_frame`); IRET возвращает из сервиса.
- Gate: `DosSystem::step()` исполняет нативный сервис, когда CS:IP == входу стаба
  (`ivt::native_vector_at`), ДО выборки инструкции; флаги результата — в кадр (Q235=B).
- Таблицы `NATIVE_VECTORS` (12) / `EXCEPTION_VECTORS` (7) — единственные владельцы
  «нативно/исключение» (Q230=A/Q236=A); паритет с dispatch закреплён тестом.
- Неперехваченное исключение → `StopKind::ExceptionUnhandled`; `Machine::
  exception_unhandled()` (заменил `handle_software_interrupt`).
- Хост-цикл: `emu_host::FramePacer` (T0.1.8) — единственное легальное `Instant` (P4).

## Поток выполнения

```
main()
  ├── Cli::parse()                      (--max-call-depth 1..=255, --no-stdin-keys, --graphics,
  │                                      --mount X=PATH[,ro|rw], --log-format, --stop-format)
  ├── App::load_from_file(config?: Option<PathBuf>) → Result<Self, ConfigError>
  │     -c задан → load::read (отсутствие/битость — фатально; Q143=B, Б102)
  │     иначе    → read_if_exists("config.toml") → None → дефолты
  │     формат: JSON (первый `{`) или TOML (Б99); [environment] ключи нормализуются (Б269/Б271)
  │     deny_unknown_fields (Q164), validate() секций (в т.ч. [time], базы PIC)
  │     apply_cli_overrides (--log-format/--stop-format/--max-call-depth/--mount)
  ├── resolve_program_path()            → поиск по PATH (COM/EXE/BAT), если без расширения
  │
  ├── ВЕТВЬ BAT (.BAT/.CMD):
  │     initial_dos_dir(program, workdir) → (диск, каталог) оболочки
  │     RawTerminal::try_enable()          — crossterm raw-mode (если не --no-stdin-keys)
  │     dos::bat::run_bat(...)             — интерпретатор (см. раздел BAT выше)
  │     └── Runner::run_batch(lines, labels, depth)
  │           ├── Встроенные: echo/cd/cls/goto/if/set/pause/call/exit/rem/смена диска
  │           └── Внешние: resolve_command() → run_batch (глубина+1) | run_external()
  │                 run_external():
  │                   loader::load_executable() → свежий DosSystem (с TimeConfig через BatConfig)
  │                   перенос CWD/env/дров → child_loop(&mut ds, display, pump)
  │                   чтение CWD/env обратно в ShellState
  │
  ├── ВЕТВЬ EXE/COM:
  │     loader::load_executable(program, cpu, machine_cfg, time, environment, args)
  │     монтирование дисков, set_search_path_from_env(PATH), setup_program_directory()
  │     init_stdin_bridge() — RawTerminal (crossterm raw-mode, если не --no-stdin-keys)
  │     FramePacer::new(fps)                       (emu_host, T0.1.8)
  │     Цикл: step_frame(display)
  │           ├── пока cycles-старт < frame_cycles (cpu_hz/fps)
  │           ├── step() → gate (CS:IP == вход стаба?) → run_native_service
  │           │           → cpu.step() (опкод + такты timing)
  │           │           → PIC-арбитраж INTR → acknowledge → raise_interrupt=push_frame
  │           ├── exec_request? → process_manager.start_child() (EXEC внутри DOS-программы)
  │           ├── is_stopped()/program_terminated + parent_stack → finish_child()
  │           ├── Опрос клавиатуры каждые 256 шагов
  │           └── Рендер при VRAM dirty (после цикла, не посередине)
  │     pacer.wait()                               (один раз за итерацию хост-цикла)
  └── process::exit(код программы) — после выхода из run_main() (RAII-гарды отработали)
```

## Структуры данных

### X86Cpu
```
Registers         — EAX..EDI, EIP, CS/DS/ES/SS/FS/GS, EFLAGS
PrefixState       — has_address_size, has_operand_size, has_rep, segment_override...
gdtr/idtr         — limit + base (для LGDT/LIDT/SGDT/SIDT); начальные лимиты = 0xFFFF
cr0               — для MOV CR0/CR3, #NM FPU (EM/TS/MP)
fpu               — FpuState (CW/SW/TOP/Tag, стек F80)
inhibit_interrupts / intr_shadow_arm — подавление прерываний на следующую инструкцию (STI/MOV SS/POP SS)
idle_hlt          — HLT при IF=1: время идёт (IDLE_CYCLES/шаг), инструкции не выбираются (T0.2.4)
rep_restart       — перезапуск REP-итерации (EIP в начало строки, одна итерация за step)
tracer            — Box<dyn Tracer>
instruction_bytes — сбор байтов для трассировки
instruction_start_cs/ip — начало инструкции (для StopReport)
stop              — Option<StopReport> (последняя фатальная остановка)
```

> `pending_interrupt` удалён (19.12.2026): нативный сервис никак не «забирается»
> из step() — он исполняется по gate-адресу стаба с настоящим кадром (R11,
> см. docs/interrupts.md).

### StopReport (emu_diag)
```
kind        — StopKind (Opcode, Opcode0F, FpuEsc, Interrupt, Port, Mmio, ModelGate, ...)
detail      — текст причины
cs:ip       — адрес НАЧАЛА инструкции (с префиксами)
bytes       — байты инструкции
prefixes    — PrefixSnap (66/67/lock/rep/seg)
modrm       — Option<ModRmSnap> (byte/mod/reg/rm)
regs        — RegsSnap (EAX..EFlags)
fpu         — Option<FpuSnap> (CW/SW/TW/TOP/ST(0..2))
port        — Option<PortSnap> (для Port/Mmio)
dos         — Option<DosSnap> (AH/AL/PSP/exit_code)
model       — Option<String>
```

### Motherboard
```
Memory            — RAM (boxed-slice)
Keyboard          — 8042 + BIOS buffer (VecDeque<u16>)
VideoMemory       — Text80x25 / Mode13h / Mode0Dh-12h (planar), cursor (row/col), dirty flag,
                    retrace (двигается тактами из add_cycles), attr_flip_flop, dac[256][3],
                    seq_regs[5], grc_regs[9], crtc_regs[0x19], ac_regs[0x15], latches[4]
Pic               — 8259A ×2 каскад: ICW/OCW, IRR/ISR, маски, rotate, poll (T0.2.1)
Pit               — 8254: три канала, режимы 0–5, latch, reload (T0.1.3); тактируется из add_cycles
cycles: u64       — счётчик тактов машины
cpu_hz: NonZeroU32 — частота выбранной модели CPU
pit_acc: u64      — остаток конверсии такты→тики PIT
a20_gate          — enabled/disabled + command pending
```

### DosSystem
```
machine: Motherboard
cpu: X86Cpu
filesystem: FileSystem          — многодисковая FS + поиск по PATH (program_drive/program_dir/search_path)
ems: EmsState                   — EMS 4.0 состояние
first_mcb_segment               — начало цепочки MCB
frame_cycles: u64               — бюджет кадра в тактах (cpu_hz / fps)
clock_base_secs: i64            — эпоха гостевых часов (base_date или время хоста)
machine_config / time_config    — MachineConfig + TimeConfig (deterministic/fps/base_date)
dta_segment/offset              — Disk Transfer Area
suspended: Option<u8>           — ожидание клавиши (вектор; реальный цикл в стабе 16h, Q234=B)
console_input: ConsoleInputState — AH=0Ah буферизованный ввод
exit_code: u8                   — код выхода программы
program_terminated: bool        — флаг завершения (INT 20h/AH=4Ch)
environment: EnvironmentConfig   — переменные окружения (PATH/COMSPEC/PROMPT)
break_check: bool               — INT 21h/AH=33h break check flag
exec_request: Option<ExecRequest> — запрос EXEC (путь + параметрический блок ES:BX)
process_manager: ProcessManager  — EXEC: parent_stack (Vec<ParentSnapshot>), current_psp, tracer'ы
sysvars_segment/offset          — SYSVARS (List of Lists) для INT 21h/AH=52h
child_exit_code: u8 / child_exit_type: u8 — INT 21h/AH=4Dh
```

### FileSystem
```
drivers: HashMap<char, DiskDriver>       — буква → диск (+ AttrStore на диск)
current_directories: HashMap<char, String>
current_drive: char
open_files: HashMap<u16, FileHandle>     — хендл → Disk/Device
next_handle: u16
search_contexts: HashMap<u16, SearchContext>  — поиск по search_id (НЕ по адресу DTA, Б262)
next_search_id: u16
handle_paths: HashMap<u16, PathBuf>      — хендл → host-путь (для AH=57h/даты)
program_drive / program_dir              — каталог запущенной программы
search_path: Vec<(char, String)>         — каталоги PATH (поиск при открытии "голых" имён)
tz_offset_minutes: i32                   — сдвиг TZ для DOS-даты/времени
attr: HashMap<char, AttrStore>           — sidecar fs_attr.toml: атрибуты + 8.3-алиасы
attr_enabled: bool                       — запись sidecar (для read-only/тестов)
```

#### Пути, алиасы и атрибуты (filesystem/path.rs, attr.rs)

- `split()` разбирает DOS-путь (диск, компоненты без пустых и `.`, `absolute`), разделители `\`/`/` равноправны.
- `walk()`/`walk_alias()` идут по компонентам от корня тома, каждый компонент резолвится
  case-insensitive + через обратный поиск 8.3-алиаса; `..` клампается к корню.
  `LastComponent::MayBeMissing` — для create (последний компонент может отсутствовать).
- Персистентные 8.3-алиасы (`LONGFI~1.TXT`) и DOS-атрибуты хранятся в `<mount>/fs_attr.toml`
  (atomic write через `.tmp`+rename); при недоступном на запись хосте — `./state/<диск>/fs_attr.toml`.
  Алиас детерминирован (`PREFIX~N.EXT`, суммарно ≤8) и персистится при первом листинге.

### ShellState (BAT-интерпретатор)
```
cwd: HashMap<char, String>  — CWD по дискам
current_drive: char
env: HashMap<String, String> — переменные окружения (рабочая копия, на наследниках через EnvironmentConfig)
echo_on: bool
errorlevel: u8
```

(`types.rs` в `bat/runner/`; вместе с `BatConfig` и `PumpFn`)

## Планируемые улучшения

1. **Плагинная периферия**: трейт Plugin с init/tick/port_read-write/mem_read-write, registry в конфиге
2. **Feature flags**: аудио, сеть, диски как опциональные модули
3. **Защищённый режим**: полноценная эмуляция сегментации, paging, DPMI
4. **EXEC AL=01h/AL=03h** (load-only/overlay) — пока возвращают CF=1/AX=1
5. **CALL :label** в BAT-интерпретаторе (подпрограммы) — на Этапе 4 не поддерживается
6. **VGA SVGA**: VESA BIOS Extensions 2.0+
7. **Точные таблицы тактов** (T0.1.7): сейчас — грубая модель `timing.rs` (пропорциональность, детерминизм)
8. **Отладчик**: встроенный отладчик с брейкпоинтами
9. **Трансцендентные x87** (FSIN/FCOS/FPTAN/FPATAN/F2XM1/FYL2X) и unmasked-исключения через IRQ (#NM)
10. **Полные форматы трассы** DosBox/JSON (`TraceFormat::is_stub`); `--log-format`/`--stop-format` уже проброшены в CLI (13.12.2026), но DosBox/JSON — fallback на Default
11. **INT 21h/AH=71h (LFN API)**: подключить диспетчер к готовому файловому слою (персистентные 8.3-алиасы, длинные имена); MKDIR/RMDIR (39h/3Ah) на базе `walk`/резолвера
12. **Конфигурация**: расширить валидацию схемы (machine/sound/providers/ports/gui)
13. **RTC (MC146818)** — CMOS RAM, порты 0x70/0x71; speaker через `Pit::out()` (T4.3)

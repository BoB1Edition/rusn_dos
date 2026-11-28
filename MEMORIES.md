# MEMORIES.md — Проектная память rusn_dos

Хранилище ключевых решений, договорённостей и хронологии проекта для быстрого восстановления контекста агентами и разработчиками. Актуализируется вместе с остальной документацией.

## Как устроен этот файл

- **Решения и договорённости** — принципы, которым следуем независимо от реализации.
- **Хронология** — что когда менялось относительно дорожной карты.
- **Ловушки** — известные подводные камни и почему код именно такой.

## Ключевые решения

### R1. Деления на альфа/бета через файлы ALFA.md / BETA.md / PREALFA.md
Весь код в бете. Перевод в альфу — только по плану через файлы `*.prealfa.md` / `*.alfa.md` (модуль или крейт) + обновление трёх статусных файлов. Из альфы в бету можно без изменения кода. Крейт в альфе не может зависеть от крейта в бете.

### R2. Отсутствие god object и длинных файлов
Файлы >300-400 строк делим на подкаталоги по логике (`x86/instructions/alu/`, `dos/interrupts/dos/`, `bus/peripherals/video/`). Дублирование убираем макросами. Сделано (03.11.2026, 043e81c): `bat/runner/` разбит на подкаталог (`exec.rs`, `commands.rs`, `resolve.rs`, `flow.rs`, `types.rs`, `util.rs`), из `dos/system.rs` вынесен `process.rs` (`ProcessManager`, `ParentSnapshot`), `loader/` разбит на `com_loader`/`exe_loader`/`exe_header`/`psp`, `filesystem/` на `types`/`path`/`device`/`find`/`search`.

### R3. Ошибки — через `Result<T, Box<dyn Error>>` + логи
В `src/` и загрузчиках. Исключение: `filesystem.rs` и BAT-интерпретатор по историческим причинам используют `Result<T, String>` (см. ERRORS.md #11 про унификацию).

### R4. Неблокирующий ввод — re-dispatch вместо stack-unwind
`SuspendedCall` хранит только вектор. При клавише прерывание вызывается заново `dispatch(vector)`. Это упрощение, принципиально отличное от сохранения CS:IP:SP:SS.

### R5. BAT-интерпретатор — вариант B: свежий `DosSystem` на каждую дочернюю программу
В отличие от черновика плана (один `DosSystem` + перезагрузка программы), реализация пошла по варианту B: каждая COM/EXE получает новый `DosSystem` через `loader::load_executable()`, а состояние оболочки живёт в Rust `ShellState`. Итог: изоляция, отсутствие утечек PSP/памяти между программами, перенос CWD/окружения явный.

### R6. EXEC — снимок родителя в `ParentSnapshot`
Ребёнок загружается в тот же `DosSystem`, но перед подменой память+CPU+параметры родителя сохраняются в `parent_stack` (поддержка вложенного EXEC). Восстановление — в `finish_child()`. С 06.11.2026 жизненный цикл живёт в `crate/dos/src/process.rs` (`ProcessManager`), а не в `system.rs`.

### R7. Окружение DOS — конфигурируемое (`EnvironmentConfig`)
Переменные (PATH/COMSPEC/PROMPT) задаются в `[environment]` config.toml, в PSP строятся динамически с вычислением сегмента. Не хардкодить новые переменные в загрузчике — только через конфиг. При EXEC наследование окружения: `resolve_child_env_seg()` читает PSP+0x2C родителя при env=0.

### R8. Вывод DOS — в VRAM и stdout одновременно
`tty_write()` пишет и в видеопамять и в stdout: программы должны быть "видимы" и в консоли, и в графическом окне.

### R8.1. SYSVARS/List of Lists инициализируются при загрузке
`loader::load_executable()` вызывает `DosSystem::init_sysvars()` (сегмент `60:0026`), INT 21h/AH=52h возвращает `sysvars_segment:offset`; `init_memory_map()` в mcb.rs при этом не используется (цепочка MCB строится вручную в загрузчиках).

### R9. Документация синхронна с кодом
При любом функциональном изменении обновляются: AGENTS.md, CHANGELOG.md, DESIGN.md, ERRORS.md, GOALS.md, README.md, SKILL.md, TODO.md, MEMORIES.md + `docs/`. Документы на русском (основной язык), детали почему/как поменять — обязательны.

## Хронология

### 2026-11-26/28 — LFN: 8.3-алиасы, атрибуты, единый резолвер пути, FindFirst (aibranch)

- **`filesystem/attr.rs`** (новый) — sidecar `fs_attr.toml`: DOS-атрибуты + персистентные 8.3-алиасы.
  Алиас детерминированный (`PREFIX~N.EXT`, база ≤8): `LONGFILENAME.TXT` → `LONGFI~1.TXT` (сверено
  с оракулом DOSBox-X `PROBE2.OUT`). При недоступном на запись хосте — `./state/<диск>/`.
  Атомарная запись (`tmp`+rename), merge при внешнем изменении, служебные файлы невидимы гостю (Б265).
- **`filesystem/path.rs`** — единый резолвер: `split`/`walk`/`walk_alias`/`LastComponent` —
  case-insensitive проход компонент + обратный поиск алиаса (`host_name_for_alias`). На него
  переведены FS, BAT-интерпретатор (`resolve_command`, `shell_exists`) и `src/app.rs`
  (`dos_path_to_host`). Б138: `C:FOO` — относительно CWD диска C.
- **FindFirst/FindNext** — DTA-хедер целиком (drive/шаблон/attr/search_id), контексты по
  `search_id` (Б262), короткое имя в DTA — алиас (`FoundFile.name_83`).
- **INT 21h**: AH=43h get/set (set — в sidecar), AH=29h — полный FCB-разбор, AH=3Dh открытие по алиасу.
- **EXEC**: `init_program_flags()` — Entry-флаги `IF|0x02`, TF/DF сброшены (Б73); AX..BP не обнуляются (#33).
- **Тесты DOS**: 28 интеграционных (новые `find_test.rs` 5, `lfn_test.rs` 7, `int21_find_test.rs` 1)
  + 12 юнит; зонды `test/probe_dta.asm`, `test/probedt2.asm` (оракул `PROBE2.OUT`).
- **Документация** синхронизирована (28.11.2026): добавлены `STATUS.md`, `docs/filesystem.md`.

### 2026-11-24/25 — x87 FPU, единый stop-report, тесты, мелкие фиксы (aibranch)

- **x87 FPU** — новый `crate/x86/src/fpu/` (f80, arith, convert, state, control, esc): программная эмуляция 80-битного `F80`, базовые арифметические/конверсия, состояние x87, ESC-диспетчер D8–DF, #NM при CR0.EM/TS. Тесты: `test/test_fpu.asm` + 170 юнит-тестов в fpu/.
- **emu_diag** — новый лист-крейт: `StopKind`, `StopReport` (текст/JSON, snapshots), `TraceFormat` (default/fixed; dosbox/json — stubs), `StopFormat` (text/json). Не зависит от CPU/шины/DOS.
- **`stop.rs` (x86)** — единая точка фатальной остановки (`build`/`finish`/`halt`/`halt_modrm`); dos-слой дополняет отчёт `DosSnap`. Заменил 4 прежних дубля halt-логики.
- **Фиксы**: AAA (0x37)/AAS (0x3F) реализованы (`alu/bcd.rs`); SHLD/SHRD `count==0 || count>w` → no-op (`bit.rs::double_shift`); начальные GDTR/IDTR = 0xFFFF (cpu.rs); `inhibit_interrupts` — корректный shadow (`intr_shadow_arm`, коммит в конце `step()`); AA/AAS/SHLD/SHRD — юнит-тесты.
- **Тесты DOS** — `crate/dos/tests/` (loader_test 5, int21_file_test 2, path_test 7) + юнит-тесты в src (loader 2, exe_header 1, device 3). Оборвязка x86 `tests/common/mod.rs` (код вне IVT, 1MB RAM) — `RUST_MIN_STACK` больше не нужен.
- **INT 21h/AH=57h** — AL=02/04 (get access/create date-time), AL=03/05 (set, no-op). **AH=33h** — AL=02 (swap), 05 (boot drive), 06 (версия DOS 6.22).
- **Документация** синхронизирована: CHANGELOG/TODO/ERRORS/README/AGENTS/SKILL/DESIGN/GOALS + docs/*; добавлен `docs/x87-fpu.md`.

### 2026-11-06/07 — память, MCB, EXEC-жизненный цикл, процесс-менеджер

- `crate/dos/src/process.rs` (Ver 5) — `ProcessManager` перенесён из `system.rs`: `start_child()`/`finish_child()`, `ParentSnapshot` (registers, tracer, DTA, MCB, console_input, break_check, child_psp), `current_psp`, раздельные tracer'ы детей (`logopcode_<имя>.txt`).
- `loader/mod.rs` (Ver 3) — PSP-хелперы: `load_executable_in_place`, `prepare_child_psp`, `write_command_tail`, `write_fcb_block`, `resolve_child_env_seg`, `finalize_child_context`, `finalize_mcb_owner`, `setup_child_segments`, `push_child_return`; `load_executable()` теперь вызывает `init_sysvars()`.
- MCB (e34ed4c, 93605c5) — защита от зацикливания цепочки, `max_available`, `max_available_at`, коалесценция, `modify` grow.
- `dispatch.rs` (Ver 3) — добавлены AH=38h (country), AH=50h/51h/52h/57h/62h (PSP/List of Lists/file dates).
- INT 21h/AH=30h теперь возвращает AL=06, BH=16 (6.22) без CF.
- 5a75460 — `shift.rs` переведён на `u128` (RCL/RCR без UB), `loader` и `process` - правки распределения памяти EXE/COM.

### 2026-11-03 — GOALS.md
Создан `GOALS.md` — цели, приоритеты (P1–P6), векторы и этапы (корректное ядро → играбельность → железо и платформы → v1.0). README/TODO/SKILL/MEMORIES перелинкованы на новый документ.

### 2026-11-03 — «много хороших изменений» (aibranch)
Основная тема — BAT-интерпретатор + EXEC + окружение:

- `crate/dos/src/bat/` — `runner.rs` (852 строки), `BatConfig`, `ShellState`, `run_bat()`. Команды echo/cd/cls/goto/if errorlevel/if exist/set/pause/call/exit/rem/смена диска. `%0-%9`/`%VAR%`/`%%`/`@`.
- `start_child()`/`finish_child()`/`ParentSnapshot`/`ExecRequest` — EXEC в `system.rs`.
- `interrupts/dos/exec.rs` — INT 21h AH=4Bh/4Dh.
- `EnvironmentConfig` в `emu_config`, секция `[environment]` в config.toml, `build_environment_block()` возвращает сегмент.
- Поиск программ по PATH: `App::resolve_program_path()`, `FileSystem::{set_program_location, set_search_path_from_env, search_candidates, resolve_for_open}`, `find_first()` перебирает каталоги.
- INT 21h AH=33h (break check, boot drive, версия DOS).
- Конец выхода программы: `App::run()/run_with_graphics()` → `Result<u8, ...>`, `main` через `process::exit`.
- Тесты: chain.bat, fail.bat, build.bat, recurce.bat, testexec.asm; test.sh расширен.

### 2026-10-25 — VGA-подсистема, разбиение файлов
- VGA: CRTC (0x3D4/0x3D5), attribute controller (0x3C0/0x3C1), DAC, текстовый буфер 0x4000, render_text/render_mode13/render_planar.
- SVGA/VBE: 101h/103h/105h/112h, LFB 0xE0000000, банкинг.
- Разбиение `alu.rs`, `mov.rs`, `dos.rs`, `video.rs` на подкаталоги.
- stdin_bridge (crossterm raw mode), CpuConfig, disable_change_flags.

## Ловушки (почему код так выглядит)

- **RCL/RCR** — `wide = 64` при 32-bit, сдвиг `1u64 << 64` — UB. Закрыто: `shift.rs` на u128 (5a75460). При правках не возвращать «узкие» сдвиги.
- **SHLD/SHRD** — `imm = 0` не покрывался `if imm > 31`, `>> 32` — UB. Закрыто: `double_shift()` no-op при `count == 0 || count > w` (`bit.rs`). Юнит-тесты `shld_count_zero_is_noop`/`shld_word_count_over_width_is_noop`.
- **SYSVARS** — адрес `60:0026`, НЕ `0000:0040` (README/CHANGELOG ранее содержали ошибку; исправлено 25.11.2026).
- **`inhibit_interrupts`** — коммитится в КОНЦЕ `step()` из `intr_shadow_arm`: флаг виден ровно одну следующую инструкцию. Не сбрасывать в `step()` вручную.
- **ESC x87** — CR0.EM/TS → #NM, но реализуется halt'ом + лог (не IRQ), unmasked-исключение — тоже halt (ERRORS.md #41). Не «молчаливые» no-op: необработанные кодировки → `stop::halt_modrm(StopKind::FpuEsc)`.
- **BAT display borrow** — дисплей в `runner.rs` передаётся по значению `Option<&mut dyn Display>` через всю цепочку; заимствование окна живёт только на время вызова (`child_loop`), чтобы BorrowChecker не растягивал borrow на итерации.
- **`--no-stdin-keys` + интерактивная программа** — `NO_STDIN_KEYS_ERR` в `stdin_bridge.rs`; в BAT-ветке своя константа `NO_STDIN_MSG` (дублирование, ждёт унификации).
- **`tty_write`** — индекс `cursor_row * 80 + cursor_col` без bounds-check в `bios.rs` (ERRORS.md #3); писать в CRTC напрямую может увести за буфер.
- **`file_ops.rs` / `misc.rs`** — отдельные копии перевода epoch→дата; правки дат делать в обеих (или выносить в `datetime.rs`).
- **Диск C:** — хардкод во многих местах (`get_current_drive`, `get_current_directory` при DL=0). При введении других дисков искать все такие места.
- **8.3-алиасы** — генерируются при первом листинге; открытие по алиасу возможно только ПОСЛЕ
  листинга каталога (иначе алиаса нет в sidecar). Не рассчитывать на алиасы «вслепую» в новых
  местах без `walk_alias`-резолва.
- **Sidecar запись** — `AttrStore` пишется через `Drop`+`flush_attr`: при kill(-9) последние алиасы
  могут потеряться (перегенерируются заново — детерминизм сохраняется).
- **Пути** — всегда резолвить через `split`/`walk` (`path.rs`); ручные case-insensitive циклы
  (как в старом `resolve_command`) рассинхронизируются с алиасами.

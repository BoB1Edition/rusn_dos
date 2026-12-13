# Конфигурация — загрузка, форматы, ошибки, environment, диски

Владелец разбора конфигурации — крейт `crate/emu_config` (`load.rs`, T0.7.1, 30.11.2026).
Сторонний крейт `config` больше не используется. Формат определяется **содержимым файла**,
а не расширением.

## Форматы: TOML и JSON (Б99)

`load::detect(text)` возвращает:

- `Format::Json`, если текст (после BOM/пробелов) начинается с `{`;
- `Format::Toml` во всех остальных случаях (включая пустой файл и файл с комментариями).

Детект однозначен: валидный TOML не может начинаться с `{` на верхнем уровне. Поэтому любой файл,
переданный в `-c`, корректно распознаётся; расширения `.toml`/`.json` не играют роли.

Пример JSON-конфига (сокращённый, полный — `config.json` в корне репозитория):

```json
{
  "title": "rust_dos",
  "drivers": [{ "letter": "C", "path": "./app", "read_only": false }],
  "environment": { "COMSPEC": "C:\\COMMAND.COM", "PATH": "C:\\;C:\\TASM\\BIN", "PROMPT": "$P$G" },
  "machine": { "a20_enable": false, "ems": false, "dpmi": false },
  "video": { "type": "vga", "available_types": ["vga", "svga"] }
}
```

## API загрузчика

```rust
pub enum Format { Toml, Json }

pub enum ConfigError { Io { path, source }, Toml { path: Option<PathBuf>, source }, Json { .. } }
// Display/Error/source/with_path; fn is_not_found(&self) -> bool

pub fn detect(text: &str) -> Format;
pub fn parse<T: DeserializeOwned>(text: &str) -> Result<T, ConfigError>;
pub fn read<T: DeserializeOwned>(path: &Path) -> Result<T, ConfigError>;
pub fn read_if_exists<T: DeserializeOwned>(path: &Path) -> Result<Option<T>, ConfigError>;
```

- `parse()` не знает имени файла — `read()` подставляет его в ошибку (`with_path`),
  поэтому сообщение об ошибке всегда называет файл.
- `read_if_exists()` превращает `NotFound` в `Ok(None)` — для опционального файла по умолчанию.

## Семантика ошибок

| Сценарий | Поведение | Код |
|----------|-----------|-----|
| `-c FILE` задан, файла нет | фатальная ошибка (exit code 1) | Q143=B |
| `-c FILE` задан, файл битый (томл/json) | фатальная ошибка, НЕ дефолты | Б102 |
| `-c` не задан, `config.toml` есть | загружается `config.toml` | — |
| `-c` не задан, `config.toml` отсутствует | встроенные дефолты (+ `log::info`) | — |
| конфиг начинается с `{` | разбирается как JSON | Б99 |

Реализация: `App::load_from_file(Option<PathBuf>) -> Result<Self, ConfigError>` в `src/app.rs` —
```rust
Some(path) => emu_config::load::read(&path),      // фатально
None       => match emu_config::load::read_if_exists::<Self>("config.toml")? {
    Some(a) => Ok(a),
    None    => Ok(Self::default()),               // дефолты
}
```

## Структура конфигурации

Корневой тип — `App` (`src/app.rs`), десериализуется целиком:

| Поле | Тип | Назначение |
|------|-----|------------|
| `config_version` | u32 | версия схемы (2); иная — ошибка (Q163) |
| `title` | String | заголовок окна |
| `cpu` | CpuConfig | `model` (имена из `CpuModel`, напр. `i486dx2`), `fpu` |
| `machine` | MachineConfig | `memory_kb`, `a20_enable`, `ems`, `xms`, `umb`, `dpmi`, `disable_change_flags` |
| `video` | VideoConfig | `type`, `available_types`, `width`/`height` (размер ИГРОВОГО окна, Q162=A), `scale`, `fullscreen`, `keep_aspect`, `vbe` |
| `sound` | SoundConfig | `type`, `available_types` |
| `filesystem` | FilesystemConfig | `open_search` (none/append), `append_path`, `time_source` (host/fixed), `tz_offset_minutes` (±1440), `attr_store` (auto/off) |
| `shell` | ShellConfig | `exe_search` (cwd/path — без program_dir, Q138=A) |
| `time` | TimeConfig | `deterministic` (default true), `fps` (≥1), `base_date` (YYYY-MM-DD 1980..2107) |
| `providers` | ProvidersConfig | `shell/xms/ems/dpmi/mouse` (auto) |
| `interrupts` | InterruptsConfig | `locked_vectors`; `pic_master_base`/`pic_slave_base` — ФИКСИРОВАНЫ 08h/70h (Q210=A), иначе ошибка |
| `ports` | PortsConfig | `absent`, `planned` |
| `run` | RunConfig | `program`, `startdir`, `workdir`, `args`, `max_call_depth` (1..=255) |
| `toolchain` | ToolchainConfig | `tasm_dir`, `dosbox_x` (для зондов) |
| `log` | LogConfig | `level`, `trace_opcodes`, `trace_dir`, `log_format`, `stop_report` |
| `gui` | GuiConfig | `show_stop_panel` (без размера окна — Q162=A) |
| `drivers` | Vec\<DriverConfig\> | `[[drivers]]` — буква → host-каталог (`read_only`, `mount_system` для R:) |
| `environment` | EnvironmentConfig | переменные окружения DOS (PATH/COMSPEC/PROMPT…); ключи нормализуются |

Все структуры-секции имеют `#[serde(default, deny_unknown_fields)]`:
пропущенная секция берётся из `Default` (тест `empty_section_equals_default`),
а **неизвестный ключ — фатальная ошибка** (Q164: `widht`, `memorykb`, `readonly` и т.п.
отвергаются). Значения дополнительно проверяются `validate()`: словари
(`open_search`, `attr_store`, `time_source`, `exe_search`, `level`, форматы),
числовые guard'ы (width/height/scale/fps≥1, max_call_depth 1..=255, tz ±1440),
базы PIC. Часть секций пока без `validate()` (machine/sound/providers/ports/gui) — расширяется.

## EnvironmentConfig: нормализация ключей (Б269, Б271, Q144=A)

`[environment]` — плоская карта `название = значение`:

- Ключи приводятся к **верхнему регистру** при разборе; `get(key)` регистронезависим (Б269).
- Если в файле два ключа различаются только регистром (`path` и `PATH`), побеждает
  **лексикографически больший ИСХОДНЫЙ ключ** (побайтовое сравнение: `'p'` > `'P'` → `path`
  выигрывает), отброшенный ключ логируется через `log::warn` (Б271, Q144=A).
- `environment_serializes_flat` — сериализация остаётся плоской (без `[variables]`).

## Диски (`[[drivers]]`)

```toml
[[drivers]]
letter = "C"
path = "./app"          # host-каталог
read_only = false
```

- `letter` регистронезависима, нормализуется в верхний регистр.
- Диск C: должен присутствовать (многие программы его ожидают).
- Резервная буква **R:** монтируется только с `mount_system = true` (или из CLI
  `--mount R=...` — явное разрешение); иначе объявленный R: игнорируется с `log::info`.
- `--mount X=PATH[,ro|rw]` (CLI) — добавить/перезаписать диск через
  `App::upsert_mount()` (`ro` → read_only, `rw`/без суффикса → read_write).
- Пример дефолтного `config.toml` монтирует C: (`./app`), Z: (`/tmp/mgk/`, read_only) и D:
  (`./test2` — рабочая площадка LFN-зондов).
- Авто-монтирование: если программа лежит вне смонтированных дисков, в каталог программы
  автоматически монтируется read-only диск (сначала C:, если свободен, иначе R:).

## Секция `[time]`

```toml
[time]
deterministic = true   # время = эпоха + такты/hz; false — host-время (SystemTime::now)
fps = 60               # бюджет кадра в тактах: frame_cycles = cpu_hz / fps
base_date = "1994-01-01"  # опц.: стартовая эпоха, YYYY-MM-DD в 1980..2107
```

`base_date` валидируется через `dos::calendar::parse_date` (один владелец формата).
Подробнее о тракте времени — `docs/timing.md`.

## CLI-флаги, связанные с конфигом

```text
-c, --config <FILE>   путь к конфигу (TOML/JSON); опционален
    --max-call-depth <N>  лимит вложенности BAT (1..=255, default 20) — оверрайд конфига
    --no-log / --graphics / --no-stdin-keys / --mount X=PATH[,ro|rw]
    --log-format <FMT> / --stop-format <FMT>   — оверрайд [log]
```

Политика: CLI переопределяет конфиг в ОДНУ сторону — `apply_cli_overrides()`
в `main.rs` сверху десериализованного `App` (log-форматы, глубину, диски).
Ошибки парсинга/валидации — фатальные (exit code 1).

## Рабочая директория и текущий диск (`-w`, Б272)

`-w <path>` подкоманды `Run`:

- `-w d:\` или `-w d:\dir` — явная DOS-буква: `apply_workdir()` делает `d` **ТЕКУЩИМ диском**
  (`set_current_directory` + `set_current_drive`), а не только задаёт его CWD.
- Прочее (host-путь, `./`) — «неявный» workdir: меняется CWD на диске программы, диск не трогается.
- Поведение покрыто тестом `workdir_switches_current_drive` (`src/app.rs`).

## Тесты

- `crate/emu_config` — **28 юнит**: `load.rs` (детект формата, оба формата → тот же тип,
  битый TOML/JSON — типизованные ошибки, отсутствие файла — `is_not_found`,
  `read_if_exists` → `None`, чтение JSON-файла), `lib.rs` (дефолты секций,
  `deny_unknown_fields`, словари, числовые guard'ы, environment-ключи Б269/Б271,
  базы PIC Q210).
- `src/app.rs` + `src/main.rs` (бинарник) — **35 тестов**: конфиг (Q143=B/Б102/Б99/Б272,
  версия, неизвестные секции, валидация словарей/форматов), монтирования дисков
  (auto C:/R:, upsert_mount), CLI-оверрайды, `host_exit_code`.

```bash
cargo test -p emu_config
cargo test            # бинарник: тесты app.rs
cargo run Run test/test1 -c myconfig.json
```

## Полезные ссылки

- `ERRORS.md` — Б99, Б102, Б269, Б271, Б272, Q143=B, Q144=A.
- `docs/build.md` — CLI и пример `config.toml`.
- `docs/architecture.md` — место `emu_config` в архитектуре.

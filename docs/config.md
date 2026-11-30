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
| `title` | String | заголовок окна |
| `resolution` | Resolution | размер окна хоста (default 320×240) |
| `machine` | MachineConfig | `a20_enable`, `ems`, `dpmi`, `disable_change_flags` |
| `video` | VideoConfig | `type`, `available_types` |
| `sound` | SoundConfig | `type`, `available_types` |
| `drivers` | Vec\<DriverConfig\> | `[[drivers]]` — буква → host-каталог |
| `environment` | EnvironmentConfig | переменные окружения DOS |
| `cpu` | CpuConfig | `name`, `type`, `features` (задел) |

Все поля имеют `#[serde(default)]` — пропущенный ключ не ломает загрузку (в отличие от битого
значения). Неизвестные ключи (кроме `environment`) игнорируются — строгая валидация схемы
планируется отдельно (TODO.md 9.5).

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
- Пример дефолтного `config.toml` монтирует C: (`./app`), Z: (`/tmp/mgk/`, read_only) и D:
  (`./test2` — рабочая площадка LFN-зондов).
- `--mount` объявлен в CLI, но не обрабатывается (ERRORS.md #20).

## Рабочая директория и текущий диск (`-w`, Б272)

`-w <path>` подкоманды `Run`:

- `-w d:\` или `-w d:\dir` — явная DOS-буква: `apply_workdir()` делает `d` **ТЕКУЩИМ диском**
  (`set_current_directory` + `set_current_drive`), а не только задаёт его CWD.
- Прочее (host-путь, `./`) — «неявный» workdir: меняется CWD на диске программы, диск не трогается.
- Поведение покрыто тестом `workdir_switches_current_drive` (`src/app.rs`).

## CLI-флаги, связанные с конфигом

```text
-c, --config <FILE>   путь к конфигу (TOML/JSON); опционален
    --max-call-depth <N>  лимит вложенности BAT (1..=255, default 20) — не из конфига
    --no-log / --graphics / --no-stdin-keys / --mount
```

Политика: CLI переопределяет конфиг только в одном направлении — клиентская часть («где взять
конфиг») решается в `main.rs`, содержимое десериализуется в `App`. Валидация
`--max-call-depth` (0 или >255 → ошибка) живёт в `run_main()`.

## Тесты

- `crate/emu_config/src/load.rs` — 8 юнит: детект формата, оба формата → тот же тип,
  битый TOML/JSON — типизованные ошибки, отсутствие файла — `is_not_found`,
  `read_if_exists` → `None`, чтение JSON-файла.
- `crate/emu_config/src/lib.rs` — 3 юнит: case-insensitive ключи (Б269), плоская сериализация,
  детерминизм коллизий (Б271, Q144=A).
- `src/app.rs` — 4 юнит: отсутствующий явный конфиг фатален (Q143=B), битый фатален (Б102),
  JSON принимается (Б99), `-w d:\` переключает диск (Б272).

```bash
cargo test -p emu_config
cargo test            # бинарник: тесты app.rs
cargo run Run test/test1 -c myconfig.json
```

## Полезные ссылки

- `ERRORS.md` — Б99, Б102, Б269, Б271, Б272, Q143=B, Q144=A.
- `docs/build.md` — CLI и пример `config.toml`.
- `docs/architecture.md` — место `emu_config` в архитектуре.

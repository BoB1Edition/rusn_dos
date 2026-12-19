# Файловая система: диски, пути, FindFirst, 8.3-алиасы (LFN), атрибуты

Реализация — `crate/dos/src/filesystem/`. Описывает, как DOS-то-диски видят каталоги хоста:
разбор путей, поиск файлов, длинные имена (8.3-алиасы) и DOS-атрибуты.

## Структура модуля

```
crate/dos/src/filesystem/
├── mod.rs      — FileSystem (диски, устройства, открытые хендлы, алиасы/атрибуты, даты)
├── types.rs    — DiskDriver, DeviceKind, FileHandle, FoundFile, SearchHeader, SearchContext
├── path.rs     — split / walk / walk_alias / LastComponent / resolve_device
├── device.rs   — открытие хендлов (диск/устройство), read/write/seek/close
├── find/
│   ├── mod.rs     — FindFirst/FindNext: DTA-хедер, контексты поиска
│   ├── wildcard.rs — шаблоны DOS (*/?) и маска атрибутов, 8.3-формат
│   └── time.rs    — DOS-дата/время (системный календарь)
├── search.rs   — поиск по каталогам поиска (PATH / каталог программы)
└── attr.rs     — sidecar fs_attr.toml: DOS-атрибуты + персистентные 8.3-алиасы LFN
```

`FileSystem` — единая точка входа для обработчиков INT 21h (AH=29h, 3Bh–43h, 4Eh–4Fh, 57h),
BAT-интерпретатора (`resolve_command`, `shell_exists`) и `src/app.rs` (`dos_path_to_host`).

## Диски и устройства

- **Диски** — `DiskDriver { letter, root_path, read_only }`, регистрируются через
  `add_driver()` из `[[drivers]]` config.toml. Текущий диск — `current_drive`, по каждому диску —
  `current_directories` (CWD).
- **Устройства DOS** — запись `DeviceKind`; имена: CON, NUL, COM1–4, LPT1–4, PRN (LPT1), AUX (COM1),
  CLOCK$, EMMXXXX0. Разбор — `resolve_device()` (case-insensitive, отбрасывание расширения и `:`).
  Хендлы 0–4 зарегистрированы: 0/1/2 = CON (stdin/stdout/stderr), 3 = AUX, 4 = PRN.
- **Хендлы** — `open_files: HashMap<u16, FileHandle>` (Disk = `std::fs::File`, Device = `DeviceKind`);
  `handle_paths` хранит host-путь открытого дискового файла (для AH=57h).

## Разбор пути: `path::split` + `walk`

Единый резолвер (с 28.11.2026) заменил ручные case-insensitive циклы.

```rust
pub enum LastComponent { MustExist, MayBeMissing }   // open vs create

pub fn split(dos_path: &str) -> DosPath {
    // { drive: Option<char>, comps: Vec<&str>, absolute: bool }
    // "C:\\DIR\\File.txt"  -> drive=C, comps=["DIR","File.txt"], absolute=true
    // "C:FOO"              -> drive=C, comps=["FOO"], absolute=false  (Б138: CWD диска C)
    // "..\\UP.TXT"         -> drive=None, comps=["..","UP.TXT"]
}
```

- `walk(root, base, comps, last)` — проход компонент от корня; каждый компонент сначала резолвится
  точно, затем case-insensitive по каталогу, затем — через колбэк алиасов (`walk_alias`).
- `..` клампается к корню (не уходит выше mount). Пустые и `.` пропускаются.
- `MayBeMissing` позволяет create-операциям создавать последний компонент.
- Пути имеют диск-относительную семантику: `C:FOO` = `C: + CWD(C)\FOO`, `\FOO` = корень текущего
  диска, `FOO` = `CWD + PATH-поиск` (для открытия «голых» имён через `resolve_for_open`).

## FindFirst / FindNext

INT 21h AH=4Eh/4Fh. Модель соответствует DOS + оптимизация DOSBox:

- `find_first(path, attr, dta_addr) -> Result<Option<(search_id, FoundFile)>, String>`
  собирает `entries: Vec<FoundFile>` и кладёт контекст в `search_contexts` по **`search_id`**,
  а не по адресу DTA (Б262): FindNext работает даже если программа перенесла DTA.
- DTA-хедер (смещение 0x00–0x13) заполняется целиком:
  drive (1-based), шаблон 8.3 (space-padded, `*`→`?`), attr из CX, `search_id` в `DTA+0x0D`.
- `find_next(search_id)` использует id из текущего DTA.
- Атрибуты: запись включается, если `(entry.attr | search_attr)` включает обязательные биты;
  hidden входит в `*.*` только если attr содержит 0x02.
- Имя в DTA — **8.3-алиас** (`FoundFile.name_83`, например `LONGFI~1.TXT`), а не длинное хост-имя.
- DOS-дата/время: `system_time_to_dos_datetime[_tz]()` — обёртка над единым
  `calendar::dos_datetime_from_unix` (кламп 1980..2107, TZ-сдвиг `tz_offset_minutes`).
- Политики ФС применяются из конфига: `FileSystem::apply_config(&FilesystemConfig)`
  (open_search / append_path / tz_offset_minutes / attr_store) — тест `fs_config_test.rs`.

## 8.3-алиасы (LFN, `attr.rs`)

Проблема: DOS-программы знают только `X.XXX` (8+3), хост — длинные имена. Решение:

1. При первом листинге каталога `short_name()` смотрит: имя уже валидное 8.3 (`is_valid_83`) →
   используется как есть; иначе генерируется детерминированный алиас.
2. Алиас: `alias_parts()` → чистит имя (убирает пробелы/точки/недопустимые символы), берёт
   префикс ≤6 и расширение ≤3; `make_alias("LONGFI", "TXT", 1)` → `LONGFI~1.TXT`
   (суммарно база ≤ 8 → `ANOTHERLONG…` → `ANOTHE~1`). Сверено с оракулом DOSBox-X (`PROBE2.OUT`).
3. Алиас сохраняется в sidecar `<mount>/fs_attr.toml` (код записи — путь от корня тома, uppercase)
   и при повторных запусках остаётся тем же (персистентность `Aliases`).
4. При открытии/поиске резолвер (`walk_alias` → `host_name_for_alias`) находит реальный хост-файл
   по алиасу: `open "C:\LONGFI~1.TXT"` открывает `LONGFILENAME.TXT`.

Особенности:

- **Расположение sidecar**: `<mount>/fs_attr.toml`; если хост-каталог не пишется read-only —
  `./state/<диск>/fs_attr.toml` (определяется write-probe `.rusn_write_probe`).
- **Служебные файлы** (`fs_attr.toml`, `fs_attr.toml.tmp`, `.rusn_write_probe`) **невидимы гостю**:
  исключаются из листинга, open/create/delete по ним запрещены (в т.ч. по алиасу). Б265.
- **Атомарность**: запись через `.tmp` + rename; при изменении sidecar извне — merge
  (чужие записи добавляются, свои сохраняются). `flush_attr()` вызывается из `Drop`.
- **Отключение**: `set_attr_store_enabled(false)` (используется в юнит-тестах: Q85) — sidecar
  не создаётся вообще.

## DOS-атрибуты (AH=43h)

`FileSystem::path_attributes() / set_path_attributes()`:

- `AH=43h/AL=00` (get) — явный атрибут из sidecar, иначе `host_attr_pub` (readonly из хост-файла)
  + бит директории `0x10`. Устройства возвращают `0x20` (archive).
- `AH=43h/AL=01` (set) — атрибут пишется в sidecar (хост не трогается). Hidden выпадает из
  FindFirst с attr=0.

## Поиск файлов по PATH

- `search_path: Vec<(char, String)>` — каталоги PATH; `set_program_location()` / `set_search_path_from_env()`.
- `resolve_for_open()` — «голый» файл (без диска/каталога) ищется: CWD → каталог программы → PATH.
- FindFirst по «голому» пути перебирает те же каталоги поиска.

## Интеграция с INT 21h

| AH | Функция | Использование |
|----|---------|---------------|
| 29h | Parse filename | `—` (FCB-разбор живёт в `interrupts/dos/misc.rs`, к FS не обращается) |
| 3Bh | CHDIR | `set_current_directory` |
| 3Ch/3Dh/3Eh/3Fh–42h | create/open/close/read/write/seek/delete | `device.rs`-хендлы |
| 43h | Get/Set attributes | `path_attributes`/`set_path_attributes` (sidecar) |
| 4Eh/4Fh | Find First/Next | `find_first`/`find_next` + DTA-хедер |
| 57h | Get/Set file date-time | `dos_datetime()` (TZ-aware) |

LFN-диспетчер (AH=71h) поверх этого слоя — TODO: файловые примитивы готовы, обработчики нет.

## Тесты

- Юнит: `attr.rs` (4), `find/tests.rs` (2), `device.rs` (3), `calendar.rs` (7), `loader/exe_header` —
  вместе с DOS-модулями, итого **33 юнит** на крейт.
- Интеграционные (`crate/dos/tests/`, итого **42**): `path_test.rs` (7) — резолвер путей;
  `find_test.rs` (5) — шаблоны/атрибуты; `lfn_test.rs` (7) — алиасы/персистентность/невидимость
  sidecar; `open_search_test.rs` (9) — открытие «голых» имён и поиск по search-каталогам;
  `fs_config_test.rs` (3) — `apply_config` (open_search/append/tz/attr_store);
  `int21_file_test.rs` (2), `int21_find_test.rs` (1); `loader_test.rs` (8).
- DOS-зонды: `test/probe_dta.asm`, `test/probedt2.asm` (сверка 8.3-алиасов с DOSBox-X `PROBE2.OUT`).

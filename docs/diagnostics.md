# Диагностика эмулятора — emu_diag, stop, трассировка

Как эмулятор сообщает об ошибках, фатальных остановках и как читать/трассировать исполнение. Спецификация живёт в `crate/emu_diag` (лист-крейт) + `crate/x86/src/stop.rs` (точка остановки) + `crate/x86/src/tracer.rs` (трасса).

## Принципы

1. **Одна точка остановки.** Все фатальные остановки CPU проходят через `crate/x86/src/stop.rs`: `stop::halt(cpu, kind, detail)` / `stop::halt_modrm(cpu, kind, detail, modrm)`. НЕ писать на местах `log + halted = true` вручную.
2. **Лист-крейт данных.** `emu_diag` содержит только сериализуемые structs и форматы; не знает про CPU/шину/DOS. Слои наполняют его: x86 → регистры/FPU/ModRM, dos → PSP/AH, bus → порт.
3. **Формат вывода выбирается.** `TraceFormat` (трасса) и `StopFormat` (отчёт) парсятся из строк (`default|dosbox|json|fixed`, `text|json`); в CLI проброшены как `--log-format` / `--stop-format` (13.12.2026; DosBox/JSON-трассы — заглушки → fallback Default).
4. **Отличимый код выхода.** `emu_diag::EXIT_EMULATOR_STOP = 70` — процесс завершается 70 при фатальной остановке эмулятора (не путать с кодом DOS-программы). См. `src/app.rs::host_exit_code`.

## StopKind — класс остановки

| Variant | `as_str()` | Когда |
|---------|-----------|-------|
| `Opcode` | `opcode` | однобайтовый опкод не реализован |
| `Opcode0F` | `opcode_0f` | двухбайтовый 0F xx не реализован (например BSF/BSR/IMUL 0F AF) |
| `FpuEsc` | `fpu_esc` | необработанная x87-кодировка (ESC D8–DF) |
| `Interrupt` | `interrupt` | вектор без нативного обработчика (например INT 33h мышь) |
| `Port` | `port` | порт из класса Planned/Unknown |
| `Mmio` | `mmio` | MMIO вне описанной карты |
| `ModelGate` | `model_gate` | опкод новее выбранной модели CPU |
| `ExceptionUnhandled` | `exception_unhandled` | исключение при незаполненном векторе IVT |
| `HaltedIfClear` | `halted_if_clear` | HLT при IF=0 (проснуться некому) |
| `InvalidEncoding` | `invalid_encoding` | #UD-кодировка без fault-инфраструктуры |

## StopReport — отчёт об остановке

```json
{
  "kind": "opcode_0f",
  "detail": "0F AFh not implemented",
  "cs": 4096, "ip": 256,
  "bytes": [15, 175, 193],
  "prefixes": {"operand32": false, "address32": false, "lock": false, "rep": null, "segment": null},
  "modrm": {"byte": 193, "mod": 3, "reg": 0, "rm": 1},
  "regs": {"eax": ..., "eflags": ...},
  "fpu": {"control": ..., "status": ..., "tags": ..., "top": ..., "st": [...]},
  "port": null,
  "dos": {"ah": 75, "al": 0, "psp": ..., "exit_code": 0},
  "model": null
}
```

- `cs:ip` — адрес НАЧАЛА инструкции (с префиксами), не текущий IP.
- `to_text()` — человекочитаемый мультистрочный; `to_json()` — pretty-printed JSON (круглый через serde).
- `StopFormat::Text` / `StopFormat::Json` — выбор рендера.

### Пример текстового вывода

```
=== STOP: x87 INSTRUCTION NOT IMPLEMENTED ===
Reason : x87 D9h /7
CS:IP  : 072F:00000123
Bytes  : D9 3E 00 02
Prefix : 66=0 67=0 lock=0 rep=- seg=-
ModRM  : 3E (mod=0 reg=7 rm=6)
EAX=... EBX=... ECX=... EDX=...
FPU    : CW=037F SW=3800 TW=FFFF TOP=7
DOS    : AH=4B AL=00 PSP=072F exit=0
```

## Как слой добавляет контекст

- **x86** (`stop::build`) — регистры, префиксы, байты, ModRM (`halt_modrm`), FPU (`fpu_snap`: CW/SW/TW/TOP + ST0..2).
- **dos** (`interrupts/mod.rs` для вектора без обработчика) — `report.dos = Some(DosSnap{ah, al, psp, exit_code})`, затем `x86::stop::finish`.
- **bus** — для `StopKind::Port`/`Mmio` в будущем — `PortSnap{port, value, write}`.

## Трассировка (TraceFormat)

`tracer.rs` пишет строку на инструкцию без аллокаций, формат задаётся `TraceFormat`:

| Format | Вид | Статус |
|--------|-----|--------|
| `Default` | `0x1000:0x0100: CD 21` | ✅ |
| `Fixed` | `1000:00000100  CD 21` | ✅ |
| `DosBox` | DOSBox-X cpuLogType=1 layout | ❌ заглушка (`is_stub()` → fallback Default) |
| `Json` | машиночитаемая трасса | ❌ заглушка → fallback Default |

- `execute_esc` содержит точек, `tracer.rs` — юнит-тесты форматирования (4).
- Tracer: `FileTracer` (в `logopcode_<имя>.txt`) и `NullTracer` (no-op, `#[inline]`, компилируется в ноль).
- `X86Cpu::new_with_tracer(path)` — включить файловую трассу; `--no-log` — отключить.

## Как это расширять

1. Новый класс остановки → добавить `StopKind` variant (+ `as_str`/`title`), поправить `to_text` если нужно.
2. Новый снапшот (например звук, мышь) → struct + `Option`-поле в `StopReport`, заполнить в соответствующем слое.
3. Новый формат трассы → variant `TraceFormat`, реализовать синк в `tracer.rs`, `is_stub` вернуть `false`.
4. CLI уже проброшен (`--log-format`/`--stop-format` в `src/main.rs` → `apply_cli_overrides`).

## Прочее

- `EXIT_EMULATOR_STOP = 70` — код выхода при фатальной остановке (см. принцип 4).
- `StopKind::HaltedIfClear` — новый (13.12.2026): HLT при IF=0 (проснуться некому).
- Количество тестов `emu_diag`: 5 юнит.

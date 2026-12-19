# Porting Guide — Adding New Peripherals and Systems

## Adding a New Peripheral

Peripherals implement the `Peripheral` trait from `crate/bus/src/peripheral.rs`:

```rust
pub trait Peripheral {
    fn port_read(&mut self, _port: u16) -> u8 { 0 }
    fn port_write(&mut self, _port: u16, _val: u8) {}
    fn mem_read(&mut self, _addr: u32) -> u8 { 0 }
    fn mem_write(&mut self, _addr: u32, _val: u8) {}
    fn tick(&mut self) {}
}
```

The `Display` trait (in `crate/bus/src/display.rs`) has an optional `pump_events()` method — override it to re-display the last frame during keyboard-wait suspend (used by `EmuWindow` to keep the window alive).

> **Замечание**: на текущий момент `Peripheral::tick()`, `mem_read()`, `mem_write()` не вызываются
> Motherboard автоматически (порты диспетчеризуются напрямую) — см. ERRORS.md #7.
> Время-зависимые устройства (PIT/PIC/video) тактируются через `Machine::add_cycles()`
> (такты CPU → тики → `advance`), НЕ через `tick()` — см. `docs/timing.md`.

### Steps

1. **Create a new file** in `crate/bus/src/peripherals/` or in a subdirectory for complex peripherals (e.g. `video/`, `audio/`), e.g. `mouse.rs`
2. **Add it to `crate/bus/src/peripherals/mod.rs`**
3. **Add a field** to `Motherboard` in `crate/bus/src/motherboard.rs`
4. **Initialize** in `Motherboard::new()`
5. **Route I/O ports** in `Motherboard::in_port()` / `Motherboard::out_port()`
6. **Route MMIO** in `Motherboard::read_mem_u8()` / `write_mem_u8()` if needed
7. **Time-driven devices**: add a step in `Motherboard::add_cycles()` (convert CPU cycles to device ticks; no host timers) — like PIT/PIC/video. For display-driven poll (keyboard), wire into `DosSystem::step_frame()` instead.

### Example: Peripheral with Port I/O

```rust
// crate/bus/src/peripherals/mouse.rs
use crate::Peripheral;

pub struct Mouse {
    pub x: u16,
    pub y: u16,
    pub buttons: u8,
}

impl Mouse {
    pub fn new() -> Self {
        Self { x: 0, y: 0, buttons: 0 }
    }
}

impl Peripheral for Mouse {
    fn port_read(&mut self, port: u16) -> u8 {
        match port {
            0x23C => self.buttons,
            0x23D => self.x as u8,
            0x23E => (self.x >> 8) as u8,
            _ => 0,
        }
    }

    fn port_write(&mut self, port: u16, val: u8) {
        // handle command port
    }

    fn tick(&mut self) {
        // update internal state
    }
}
```

## Adding a DOS Device Name

DOS applications reference character devices by name (CON, NUL, PRN, etc.) via INT 21h file operations. The filesystem now lives in `crate/dos/src/filesystem/`:

1. Add a variant to `DeviceKind` in `crate/dos/src/filesystem/types.rs`:
   ```rust
   pub enum DeviceKind {
       Con, Nul, Com(u8), Lpt(u8), Clock, Ems, MyDevice,
   }
   ```
2. Add the name to `resolve_device()` match block in `crate/dos/src/filesystem/path.rs`
3. Handle reads/writes in `read_file()` / `write_file()` for the new device (filesystem core)
4. Handle IOCTL in `ioctl()` (INT 21h / AH=44h) if the device needs special status

Device names are case-insensitive, ignore extensions (CON.TXT == CON), and strip trailing colons (LPT1: == LPT1).

All file handles 0–4 are pre-registered as character devices:

## 8.3-алиасы и DOS-атрибуты (LFN)

Хост может содержать длинные имена (`LONGFILENAME.TXT`), которые DOS-программы не видят. Файловая
система решает это через `filesystem/attr.rs`:

- **Генерация алиаса** — при первом листинге (FindFirst) `short_name()` создаёт детерминированный
  8.3-алиас (`LONGFI~1.TXT`), сохраняет его в sidecar `<mount>/fs_attr.toml` и возвращает в DTA.
- **Открытие по алиасу** — `host_name_for_alias()` находит реальный хост-файл; этот обратный поиск
  подключён в единый резолвер `path::walk_alias()`. Благодаря этому `open "C:\LONGFI~1.TXT"` работает.
- **Атрибуты** — AH=43h/AL=01 пишет атрибут в sidecar (`set_path_attributes()`); без явной записи
  атрибут выводится из host-metadata. Hidden-файлы исключаются из FindFirst с attr=0.

Правила для новых мест: не писать свои case-insensitive циклы и ручную генерацию коротких имён —
используйте `path::split`/`walk`/`walk_alias` и `attr.rs`-хелперы. Служебные файлы sidecar
(`fs_attr.toml`, `*.tmp`, `.rusn_write_probe`) невидимы гостю (листинг/open/create/delete).

## Registering a BIOS/DOS Interrupt Handler

For software interrupts (INT 10h, 16h, 33h, etc.):

1. **Create handler** in `crate/dos/src/interrupts/`
   - New file for new interrupt groups (e.g., `mouse.rs` for INT 33h — ещё не реализован)
   - Or add to existing `bios.rs`, `dos.rs`, or `ems.rs`
2. **Add to dispatch** in `crate/dos/src/interrupts/mod.rs`:
   ```rust
   mod mouse;
   mouse::handle_int33(sys);
   ```
3. **Set IVT entry** in `crate/dos/src/ivt.rs` (CS=0xF000 + offset)

> Обработчик по-прежнему вызывается через `dispatch(vector)` из `step_frame()` (после suspend/resume re-dispatch). Вектор без обработчика завершается фатальной остановкой `StopReport::Interrupt`; при желании мягкого поведения добавьте ветку в `interrupts/mod.rs`.

### Implementing Non-Blocking Keyboard Input

For functions that need to wait for a key (INT 21h / AH=01h, AH=0Ah, AH=3Fh handle=0, INT 16h / AH=00h):

```rust
// In your handler:
if let Some(key) = sys.machine.keyboard.pop_key() {
    // process key
} else {
    sys.suspend_for_key(vector_number);
    // Execution resumes automatically when a key arrives
}
```

The `suspend_for_key()` mechanism saves only the interrupt vector (`SuspendedCall`). The main loop (`step_frame()`) detects the suspended state, calls `pump_events()` to keep the window alive, and re-dispatches the original INT when a key arrives.

## Implementing Buffered Input

For INT 21h / AH=0Ah (used by most text programs):

1. On first call (detect via `!sys.console_input.active`), save buffer address and max chars
2. On subsequent calls (after suspend/resume), pop a key from the keyboard buffer
3. Handle: Enter → finalize, Backspace → delete last, Esc → clear, Ctrl+C → INT 23h
4. Call `sys.suspend_for_key(0x21)` to wait for the next key

`ConsoleInputState` in `system/types.rs` tracks: `active`, `buffer_seg`, `buffer_off`, `max_chars`, `current_count`.

## EXEC (INT 21h/AH=4Bh) — дочерние процессы

1. Парсинг параметрического блока ES:BX (`exec_program()` в `crate/dos/src/interrupts/dos/exec.rs`) → `ExecRequest`.
2. `step_frame()` ловит `exec_request` → `ProcessManager::start_child()` (crate/dos/src/process.rs).
3. Ребёнок грузится in-place (`loader::load_executable_in_place` → `prepare_child_psp`/`finalize_child_context`).
4. Завершение ребёнка → `finish_child()` (восстановление снимка родителя из `parent_stack`).
5. Код возврата — через INT 21h/AH=4Dh (`get_return_code`).

## Adding a New System Crate (x87 / standalone)

For subsystems inside x86 (e.g. it's already there — the FPU):

1. Create a subdirectory `crate/x86/src/fpu/` with `mod.rs` re-exporting public funcs
2. Logic per file: `f80.rs` (value type), `arith/`, `convert/`, `state/`, `control.rs`, `esc/` (opcode dispatcher, per-D8..DF submodules)
3. Wire into executor: for x87 ESC range (D8–DF) call `execute_esc(cpu, machine, opcode)` instead of a plain halt
4. Termination/report: use `crate::stop::{halt, halt_modrm}`; diagnostics structs come from `emu_diag` (leaf crate)

For standalone emulated systems (NES, Mega Drive, ...), the flow is:

### Structure

Each system is a separate crate in `crate/<name>/`:

```
crate/<name>/
├── Cargo.toml
└── src/
    └── lib.rs        — System struct, step(), load_rom()
```

### Minimum Requirements

1. **Cargo.toml** — add to workspace in root `Cargo.toml`, depend on `bus` + `log`
2. **System struct** — hold emulator state, `halted: bool`
3. **`step()`** — execute one CPU/cycle
4. **`load_rom()` / `load_cd_image()`** — load media

### Integration

- Systems that use the DOS x86 core: extend `DosSystem` or create a similar wrapper
- Standalone systems: implement `Cpu` trait from `bus::Cpu` and drive from `main.rs`
- Each system can optionally implement `Machine` for memory/peripheral access

### Example: New System Skeleton

```rust
// crate/<name>/src/lib.rs
use bus::{Cpu, Machine};

pub struct MySystem {
    pub halted: bool,
    // CPU, RAM, peripherals...
}

impl MySystem {
    pub fn new() -> Self { Self { halted: false } }
    pub fn load_rom(&mut self, data: &[u8]) {
        // load ROM into memory
    }
    pub fn step(&mut self) {
        // execute one frame/instruction
    }
}
```

## Feature Flags (Planned)

Future feature gates for conditional compilation:

```toml
[features]
default = ["full"]
full = ["audio", "video", "storage", "network", "gui"]
x86-only = []
audio = ["bus/audio"]
video = ["bus/video"]
```

Not yet implemented — currently all features are always compiled.

## Debugging

- `RUST_LOG=info` / `RUST_LOG=debug` / `RUST_LOG=trace` for logging
- Opcode tracer writes to `logopcode.txt`
- Use `X86Cpu::new_with_tracer("logopcode.txt")` for instruction-level debugging
- Fatal stops print `emu_diag::StopReport::to_text()`; parse the JSON for machine-readable diagnostics (`StopReport::to_json()`)

## Testing

```bash
# Run all tests
cargo test

# Run x86 instruction tests only (no RUST_MIN_STACK needed)
cargo test -p x86

# Run DOS tests
cargo test -p dos

# Run with logging
RUST_LOG=debug cargo test

# Run a DOS program
cargo run Run test/simple.com
cargo run Run test/simple.exe --graphics
```

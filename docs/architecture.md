# Architecture — rusn_dos

## Overview

rusn_dos is a multi-system emulator written in Rust. Its primary target is IBM PC-compatible DOS emulation with an x86 (80386+) CPU core. Additional emulation targets (NES, Mega Drive, SNES, Saturn, Dreamcast, JVM) are scaffolded but not yet implemented.

```
┌──────────────────────────────────────────────────────────┐
│                    rusn_dos (binary)                       │
│  src/main.rs  ─  src/app.rs  ─  config.toml               │
├──────────────────────────────────────────────────────────┤
│  dos crate       DOS API, loaders, FS, EMS, MCB           │
│  x86 crate       80386 CPU decoder/executor                │
│  bus crate       Machine, Cpu, Peripheral, Memory          │
│  gui crate       minifb window, keyboard input             │
│  emu_config      Config types (Resolution, Video, Sound…), load (TOML/JSON) │
│  nes/megadrive/…  stubs                                   │
└──────────────────────────────────────────────────────────┘
```

## Crate Layout

### `bus` — Core Traits and Hardware

Defines abstract interfaces and concrete motherboard peripherals.

| Module | Contents |
|--------|----------|
| `machine.rs` | `Machine` trait — memory, ports, interrupts, halt + `cycles()`/`add_cycles()` (время) |
| `cpu.rs` | `Cpu` trait — `step()`, `is_halted()`, `halt()` |
| `memory.rs` | `Memory` — boxed-slice RAM, bounds-checked access |
| `peripheral.rs` | `Peripheral` trait — `port_read/write`, `mem_read/write`, `tick` (tick не диспетчеризуется; время — через `add_cycles`) |
| `display.rs` | `Display` trait — window, key polling, pixel buffer |
| `motherboard.rs` | `Motherboard` — `Memory` + `Keyboard` + `VideoMemory` + `Pic` + `Pit` + `cycles`/`cpu_hz`, implements `Machine` |
| `peripherals/` | `pic.rs` (8259A ×2 cascade), `pit.rs` (8254 — тайминг-модель), `keyboard.rs` (8042), `video/` (VGA — core, dac, planar, render, peripheral, vbe, types), `fonts_vga8x16.rs` |

**Trait `Machine`** — the system bus that CPU uses to access memory, I/O ports, and interrupts:

```rust
pub trait Machine {
    fn read_mem_u8(&self, addr: u32) -> u8;
    fn write_mem_u8(&mut self, addr: u32, val: u8);
    fn in_port(&mut self, port: u16) -> u8;
    fn out_port(&mut self, port: u16, val: u8);
    fn trigger_irq(&mut self, irq_line: u8);
    fn handle_software_interrupt(&mut self, vector: u8) -> bool;
    fn is_halted(&self) -> bool;
    fn halt(&mut self);
    fn cycles(&self) -> u64;          // такты машины (время)
    fn add_cycles(&mut self, n: u64); // «прокрутить» n тактов → PIT/видео
}
```

Default implementations provide `read_mem_u16/32`, `write_mem_u16/32`, `in_port16/32`, `out_port16/32`.

### `x86` — CPU Core

Full 80386+ real-mode CPU implementation (partial protected mode) + software x87 FPU.

| Module | Contents |
|--------|----------|
| `registers.rs` | `Registers` — EAX..EDX, ESI..EDI, EBP, ESP, EIP (32-bit), CS/DS/ES/SS/FS/GS, EFLAGS |
| `flags.rs` | Flag constants (CF, PF, AF, ZF, SF, OF, IF, DF, TF, IOPL, NT), `compute_flags_u8/16/32()`, `compute_logical_flags_*()` |
| `cpu.rs` | `X86Cpu` struct, `PrefixState` (66/67/0F/F2/F3/F0/seg overrides), instruction fetch, `Cpu` trait impl, `intr_shadow_arm`/`inhibit_interrupts`, idle-HLT (`idle_hlt`), REP-перезапуск (`rep_restart`) |
| `modrm.rs` | ModRM decoder with 16/32-bit addressing, SIB, segment defaults |
| `executor/` | `execute(opcode)` and `execute_0f(opcode)` dispatch (single-byte + 0F prefix) — `mod.rs`, `one.rs`, `two.rs` |
| `timing.rs` | Instruction cost in cycles (T0.1.1): base + prefixes; `IDLE_CYCLES` для HLT |
| `model.rs` | `CpuModel` + частоты (`cpu_hz_nz`, NonZeroU32) |
| `tracer.rs` | Instruction logging via `Tracer` trait — `FileTracer` + `NullTracer`, format-aware (`TraceFormat`) |
| `stop.rs` | Single fatal-stop point: `build`/`finish`/`halt`/`halt_modrm` → `emu_diag::StopReport` |
| `fpu/` | x87 FPU: `f80.rs` (80-bit format), `arith/` (`types`, `util`, `basic`, `cmp`, `integer`), `convert/` (`int`, `float`, `bcd`), `state/` (`tag`, `fpu`), `control.rs`, `esc/` (`d8`, `d9`, `dc`, `dd`, `misc` — D8–DF dispatcher), `mod.rs` |
| `instructions/` | 11 instruction category modules (`alu/` subdir, `mov/` subdir, `system/` subdir, `bit`, `shift`, `control`, `exchange`, `group`, `stack`) |

### `emu_diag` — Diagnostics Leaf Crate

Serializable-only leaf crate (no CPU/bus/DOS dependencies):

| Module | Contents |
|--------|----------|
| `lib.rs` | Re-exports модулей (лист-крейт); `kind.rs` — `StopKind` (Opcode, Opcode0F, FpuEsc, Interrupt, Port, Mmio, ModelGate, …) + `EXIT_EMULATOR_STOP`; `snap.rs` — снапшоты RegsSnap/PrefixSnap/ModRmSnap/FpuRegSnap/FpuSnap/PortSnap/DosSnap; `report.rs` — `StopReport` `to_text()`/`to_json()` + `Display`; `format.rs` — `TraceFormat` (Default/Fixed; DosBox/Json stubs) и `StopFormat` (text/json) |

### `dos` — DOS Layer

Connects x86 CPU to DOS environment.

| Module | Contents |
|--------|----------|
| `system/` | `DosSystem` — Motherboard + X86Cpu + FileSystem + EMS + DTA + suspend (idle-HLT) + `ProcessManager` + SYSVARS (60:0026) + гостовые часы/бюджет кадра. Файлы: `mod.rs`, `ems.rs`, `types.rs`, `machine.rs`, `mem.rs`, `construct.rs`, `clock.rs`, `render.rs`, `step.rs`, `sysvars.rs` |
| `calendar.rs` | Единый календарь DOS: Hinnant, `dos_date/time`, кламп 1980..2107, `parse_date` |
| `process.rs` | `ProcessManager` — жизненный цикл EXEC: `start_child()`/`finish_child()`, `ParentSnapshot` (память+CPU+DTA+break_check+tracer), `current_psp` |
| `ivt.rs` | IVT initialization (0x00000-0x003FF), internal handler routing via CS=0xF000 |
| `interrupts/` | `dos/` (INT 21h subdir: dispatch, console, file_ops, dir, find, memory, exec, misc), `bios.rs` (INT 10h/12h/15h/16h/1Ah/08h), `ems.rs` (INT 67h EMS 4.0) |
| `loader/` | `mod.rs` (dispatch COM/EXE, `load_executable`, `load_executable_in_place`, PSP-хелперы, `init_sysvars`), `com_loader`, `exe_loader`, `exe_header`, `psp` |
| `filesystem/` | Multi-drive filesystem (`mod.rs`: `FileSystem` core + LFN/attr layer; `types.rs`: `DiskDriver`, `DeviceKind`/`FileHandle`, `FoundFile`, `SearchHeader`/`SearchContext`; `path.rs`: DOS→host path resolution — `split`/`walk`/`walk_alias`/`LastComponent` + `resolve_device`; `device.rs`: handle I/O; `find/`: wildcard matching + 8.3 formatting + DTA search + `system_time_to_dos_datetime[_tz]` (`mod.rs` — FindFirst/FindNext, `wildcard.rs` — маски/атрибуты, `time.rs` — DOS-дата/время); `search.rs`: PATH/program-location search helpers; `attr.rs`: sidecar DOS-атрибутов и персистентных 8.3-алиасов LFN) |
| `bat/runner/` | BAT-интерпретатор: `exec.rs` (run_batch/exec_line/run_command/run_external), `commands.rs` (встроенные команды), `resolve.rs` (resolve_command, PATH), `flow.rs` (Flow), `types.rs` (BatConfig/ShellState/PumpFn), `util.rs` |
| `mcb/` | DOS Memory Control Block allocator (`mod.rs` — MCB + сигнатуры; `chain.rs` — init_memory_map/dump_chain; `alloc.rs` — allocate/free/coalesce; `modify.rs` — modify; `query.rs` — max_available/max_available_at) |
| `consts.rs` | Memory size constants (DOS_MEMORY_SIZE, MCB, MAX_MCB_SEGMENT) |

#### Key Structures in `DosSystem`

- **`dta_segment` / `dta_offset`** — configurable Disk Transfer Area address (set via INT 21h / AH=1Ah). Default: PSP segment, offset 0x0080.
- **`suspended: Option<SuspendedCall>`** — non-blocking keyboard wait. When a DOS/BIOS function needs a key but the buffer is empty, the call is suspended and the main loop polls keys instead of busy-waiting.
- **`console_input: ConsoleInputState`** — state for INT 21h / AH=0Ah (buffered input), tracks active flag, buffer address, max chars, current count.
- **`process_manager: ProcessManager`** — EXEC state: `parent_stack: Vec<ParentSnapshot>`, `current_psp`, tracer management (`log_prefix`, `trace_enabled`). `start_child()` snapshots the parent (registers, tracer, DTA, MCB, console_input, break_check), loads the child in-place, creates a per-child tracer (`logopcode_<name>.txt`); `finish_child()` restores the parent and sets AX/CF for AH=4Dh.
- **`sysvars_segment` / `sysvars_offset`** — List of Lists pointer (INT 21h/AH=52h) at **`60:0026`**. Filled by `init_sysvars()` (called from `loader::load_executable`): MCB chain segment, DPB/SFT/CDS pointers (stubs 0xFFFF:0xFFFF), sector size, boot drive, extended memory.

#### EXEC flow (`ProcessManager`)

1. INT 21h/AH=4Bh/AL=00 parses the parameter block ES:BX → `ExecRequest` (path, env, command tail, FCBs).
2. `step_frame()` sees `exec_request` → `ProcessManager::start_child()`.
3. Child loaded in place: `load_executable_in_place()` allocates MCB from parent's memory, builds PSP (command tail/FCBs), zeroes BSS, applies relocations, sets CS:IP/SS:SP.
4. Child runs; on terminate → `finish_child()`: frees child's MCB, restores parent snapshot, sets `child_exit_code/type`, AX=exit code, CF=0.
5. INT 21h/AH=4Dh exposes the code via `get_return_code()`.

#### `FileHandle` — Disk vs Device

File handles 0–4 are pre-registered as character devices:
- 0 = CON (stdin)
- 1 = CON (stdout)
- 2 = CON (stderr)
- 3 = AUX (COM1)
- 4 = PRN (LPT1)

Device names recognized: CON, NUL, COM1-4, LPT1-4, CLOCK$, EMMXXXX0, PRN, AUX. `resolve_device()` parses device names from DOS paths with path prefix and extension stripping. `match_pattern()` handles `*`/`?` wildcards. `format_83()` produces space-padded 8.3 names; for long host names the file system generates persistent 8.3 aliases (see `attr.rs`).

### `gui` — Window and Input

minifb-based implementation of the `Display` trait. Tracks previous frame's keys to detect new presses. Keyboard mapping from minifb `Key` to DOS (scancode, ASCII) pairs via `minifb_to_dos()`. Implements `pump_events()` to re-display the last cached frame via `pump()` when 50ms have elapsed (keeps window alive during keyboard-wait suspend).

### `emu_config` — Configuration Types and Loader

Config types with serde deserialization + the single config loader:

- `Resolution` — host window size (устарел: размер игрового окна живёт в `[video]`, Q162=A)
- `MachineConfig` — A20, EMS, XMS, UMB, DPMI, disable_change_flags
- `VideoConfig` — type + available_types + width/height/scale/fullscreen/keep_aspect
- `SoundConfig`, `CpuConfig` (model/fpu), `DriverConfig` (letter/path/read_only/mount_system)
- `FilesystemConfig` — open_search/append_path/time_source/tz_offset_minutes/attr_store
- `ShellConfig` — exe_search (Q138=A: cwd/path, без program_dir)
- `TimeConfig` — deterministic/fps/base_date (T0.1.4)
- `InterruptsConfig` — locked_vectors + pic_master_base/slave (фиксированы 08h/70h)
- `RunConfig`, `ToolchainConfig`, `LogConfig`, `GuiConfig`, `PortsConfig`, `ProvidersConfig`
- `EnvironmentConfig` — DOS environment variables (PATH/COMSPEC/PROMPT): keys normalized to
  uppercase on parse (Б269), `get()` case-insensitive, duplicate keys resolved deterministically
  with `log::warn` (Б271, Q144=A)
- `load.rs` (T0.7.1, 30.11.2026) — format decided by content, not extension: JSON if the text
  starts with `{`, otherwise TOML (`detect()`, Б99). `parse::<T>(&str)`, `read::<T>(&Path)`,
  `read_if_exists::<T>(&Path)`; errors — typed `ConfigError::{Io,Toml,Json}` (`is_not_found()`).
  Explicit `-c FILE` missing/broken — fatal (Q143=B, Б102); without `-c` a missing `config.toml`
  means built-in defaults. All sections `deny_unknown_fields` (Q164) + `validate()`.
  See [docs/config.md](config.md).

PATH splitting for program search lives in the DOS filesystem (`dos::filesystem::path::parse_search_path`
→ `(drive, dir)` pairs), used by `src/app.rs` and the BAT interpreter.

## Interrupt Handling Flow

```
Software Interrupt (INT n)
  │
  ├── CPU pushes flags, CS, IP
  ├── CPU disables IF, TF
  ├── Reads handler CS:IP from IVT[vector*4]
  │
  └─► DosSystem::dispatch() [via CpuBus]
        │
        ├── INT 08h → bios.rs (IRQ0: BDA тики 0x046C, midnight 0x0470,
        │             цепочка INT 1Ch (если vector 1Ch установлен гостем и не suspended), EOI)
        ├── INT 09h → EOI only
        ├── INT 10h → bios.rs (Video)
        ├── INT 12h → bios.rs (Memory size)
        ├── INT 15h → bios.rs (Extensions, A20)
        ├── INT 16h → bios.rs (Keyboard)
        ├── INT 1Ah → bios.rs (Clock: BDA read/set)
        ├── INT 1Ch → logged (интернальный дефолт)
        ├── INT 20h → halt
        ├── INT 21h → dos.rs (DOS API, см. docs/dos-api.md)
        ├── INT 2Fh → dos.rs (Multiplex)
        ├── INT 67h → ems.rs (EMS 4.0)
        └── other → far call via IVT
```

Hardware IRQ path (время идёт тактами, P4):

```
add_cycles(n) ─► Pit::advance(ticks) ─► front IRQ0 ─► Pic::trigger_irq(0)
DosSystem::step() ─► Ibis: pic.has_pending() → is_internal → raise_interrupt(08h)
```

### EXEC (INT 21h/AH=4Bh) в цикле

```
step_frame():
  ...
  if exec_request.is_some():
    process_manager.start_child(self)   // снимок родителя, загрузка ребёнка in-place
  if program_terminated || halted:
    if !parent_stack.is_empty():
      process_manager.finish_child(self) // восстановление родителя, AX=exit code
```

### Suspend/Resume for Keyboard Input

INT 21h / AH=01h, AH=3Fh (handle=0), AH=0Ah, and INT 16h / AH=00h use `suspend_for_key()` when the keyboard buffer is empty:

1. Save the interrupt vector in `SuspendedCall` (cs/ip/flags/sp/ss are unused — re-dispatch approach)
2. In `step_frame()`, detect `suspended.is_some()`, call `pump_events()` to refresh the window, poll keyboard, and render dirty frames during wait
3. When a key arrives, call `self.dispatch(vector)` to re-execute the original INT
4. The original INT now finds a key in the buffer and completes normally

Note: The previous approach (saving/rewinding CS:IP:SP:SS:flags) has been replaced with the simpler re-dispatch mechanism.

## Main Loop (`DosSystem::step_frame`)

```
step_frame(display):
  frame_cycles = cpu_hz / fps          // T0.1.5: бюджет в ТАКТАХ, не в инструкциях
  while not stopped AND (cycles - start) < frame_cycles:
    if suspended:                       // ожидание клавиши (idle-HLT)
      step()                            // idle-квант: такты идут, guest-код не исполняется
      every 256 idle: pump_events + poll keys + render dirty
      if key available: resume + re-dispatch(original INT)   // dispatch(vector)
    else:
      step()                            // 1 инструкция + цикли (timing::instruction_cycles)
    if pending_interrupt: dispatch(vector); continue
    if PIC has pending AND can_accept_intr:
      internal-only while suspended (Б309) → acknowledge → raise_interrupt(vector)
    if exec_request: start_child()
    if child finished (is_stopped()/program_terminated) AND parent pending: finish_child()
    every 256 steps: poll keys
  if VRAM dirty: render frame
```

## Memory Map (Real Mode)

| Range | Content |
|-------|---------|
| 0x00000-0x003FF | IVT (256 vectors × 4 bytes) |
| 0x00400-0x004FF | BIOS Data Area |
| 0x00500-0x9FFFF | Conventional Memory (DOS) |
| 0xA0000-0xBFFFF | Video RAM (VGA) |
| 0xC0000-0xEFFFF | ROM/Expansion |
| 0xF0000-0xFFFFF | BIOS area (internal handlers) |
| 0xFE000-0xFE1FF | VBE BIOS ROM |
| 0x100000-0xEFFFFFF | Extended Memory (XMS) |
| 0xE0000000-0xE03FFFF | VBE LFB (Linear Frame Buffer) |

SYSVARS (List of Lists) `60:0026` — инициализируется `DosSystem::init_sysvars()`: сегмент первого MCB (−2), DPB/SFT/CLOCK$/CON/CDS указатели (заглушки), размер сектора, boot drive=3, extended memory (KB).

## Video System

### VideoMemory (`crate/bus/src/peripherals/video.rs`)

Supports five video modes:
- **Text80x25** — VGA 80×25 text mode with 8×16 font. Cursor tracked via `cursor_row`/`cursor_col`. Teletype output via `write_tty()` handles backspace (0x08), line feed (0x0A), carriage return (0x0D), and scrolling via `scroll_up()`. `scroll_window()` scrolls or clears rectangular regions (INT 10h AH=06h/07h).
- **Mode13h** — 320×200×8 VGA graphics mode. Framebuffer at 0xA0000.
- **Mode0Dh** — 320×200×16 planar VGA (4 bitplanes)
- **Mode0Eh** — 640×200×16 planar VGA
- **Mode10h** — 640×350×16 planar VGA
- **Mode12h** — 640×480×16 planar VGA

**VGA DAC Palette**: Full 18-bit palette (`dac: [[u8; 3]; 256]`, 6-bit per channel). Default palette has 16 CGA colors, indices 16–31 mirror 0–15, indices 32–255 approximate BIOS ramp. Ports 0x3C6 (pixel mask), 0x3C7 (read index), 0x3C8 (write index), 0x3C9 (DAC data with auto-increment).

**VGA Sequencer (0x3C4/0x3C5)**: `seq_regs[5]` with defaults `[0x01, 0x0F, 0x0F, 0x00, 0x02]`. Map mask used for planar write enable.

**VGA Graphics Controller (0x3CE/0x3CF)**: `grc_regs[9]` — supports read modes 0/1, write modes 0–3, bit mask, rotate/ALU function, set/reset, and color compare/don't care. `planar_read()` and `planar_write()` implement the full VGA planar memory access logic.

**VGA CRTC (0x3D4/0x3D5)**: `crtc_regs[0x19]` — start address (0x0C/0x0D), cursor address (0x0E/0x0F), offset (0x13), cursor scanlines (0x0A/0x0B). Methods: `start_address()`, `offset_bytes()`, `cursor_address()`, `cursor_enabled()`, `set_cursor_cell()`, `sync_cursor_from_crtc()`. BIOS cursor position is synced to CRTC cursor registers.

**VGA Attribute Controller (0x3C0/0x3C1)**: `ac_regs[0x15]` with flip-flop index/data register. Mode-dependent defaults. `ac_dac_index()` and `ac_dac_index_graphics()` map 4-bit color indices through palette + color select. `plane_enable()` (reg 0x12), `blink_enabled()` (reg 0x10 bit 3).

**VBE (VESA BIOS Extensions)**: Support for modes 101h (640×480×256), 103h (800×600×256), 105h (1024×768×256), 112h (24-bit). LFB at 0xE0000000 (VBE_LFB_SIZE = 1024×768×4). Bank switching via A0000 window. `vbe_info_block()` returns 256-byte VBE info block. `set_vbe_mode()` configures framebuffer.

**VGA Input Status (port 0x3DA)**: `input_status_1()` simulates vertical/horizontal retrace timing progressing from CPU cycles (`video.advance_cycles`, Б298 — not wall-clock). Resets `attr_flip_flop` on read (anti-tear).

Rendering pipeline:
1. Text mode: `VideoMemory::render_text()` — renders 640×400 using CRTC start address, line offset, cursor position/scanline, attribute controller DAC mapping, and blinking.
2. Planar modes: `VideoMemory::render_planar()` — packs 4-bit color from 4 planes into RGBA buffer using CRTC start address and offset.
3. Graphics mode 13h: `VideoMemory::render_mode13()` — framebuffer to RGBA buffer using CRTC start address and offset.
4. VBE modes: `VideoMemory::render_vbe()` — renders LFB content to RGBA buffer.
5. `scale_buffer()` — generic scaler to display resolution (nearest-neighbor).

### File System (`crate/dos/src/filesystem/`)

Multi-drive virtual filesystem with:
- **`DiskDriver`**: Maps drive letter to host directory
- **File handles**: 0–4 pre-registered as CON/CON/CON/AUX/PRN. File handles 5+ for disk files.
- **Device I/O**: CON writes to stdout, NUL discards data, PRN/AUX logs, CLOCK$/EMMXXXX0 ignored
- **`resolve_device()`**: Parses DOS device names with path prefix stripping, trailing colon support, extension stripping
- **Path resolution** (`path.rs`): unified `split()` → `{drive, comps, absolute}`, `walk()`/`walk_alias()` walks components case-insensitively (with `..` clamping to root), `LastComponent::{MustExist, MayBeMissing}` for open vs create. Drive-relative paths (`C:FOO`) resolve against the drive's CWD (Б138).
- **8.3-алиасы / LFN** (`attr.rs`): host files with long/uppercase-hostile names are presented to the guest as deterministic persistent short names (`LONGFILENAME.TXT` → `LONGFI~1.TXT`), generated on first directory listing and stored in sidecar `<mount>/fs_attr.toml` (or `./state/<disk>/fs_attr.toml` on read-only hosts). `host_name_for_alias()` maps an alias back to the real host file for open/chdir. Sidecar files (`fs_attr.toml`/`*.tmp`/`.rusn_write_probe`) are invisible and inaccessible to the guest.
- **DOS-атрибуты** (`attr.rs`): INT 21h/AH=43h get/set — explicit attributes live in the sidecar; without an explicit entry the attribute is derived from host metadata (`host_attr_pub`), and directories always report 0x10. Hidden files are filtered out of `FindFirst` when attr=0.
- **`match_pattern()`**: Recursive wildcard matcher (`*` and `?`) for FindFirst/FindNext
- **`format_83()` / DTA**: FindFirst fills the full DTA header (drive, 8.3 template with `*`→`?`, attr, `search_id`); search contexts are keyed by `search_id` (not DTA address) so FindNext survives DTA moves (Б262). `FoundFile.name_83` carries the 8.3 (alias) name.
- **`system_time_to_dos_datetime[_tz]()`**: epoch → DOS date/time word pair with optional TZ offset; used by AH=57h and FindFirst.

### Motherboard (`crate/bus/src/motherboard.rs`)

Concrete `Machine` impl with:
- **A20 gate**: `apply_a20_mask()` wraps addresses when disabled. Controlled via port 0x92 or keyboard controller 0x64/0x60 command 0xD1.
- **Port dispatch**: Routes I/O to Keyboard, PIC, PIT, VideoMemory peripherals (all VGA ports: 0x3C0-0x3C9, 0x3CE-0x3CF, 0x3D4-0x3D5, 0x3DA).
- **MMIO**: Routes VBE LFB (0xE0000000+) and VBE ROM (0xFE000-0xFE1FF) to VideoMemory.
- **Interrupts**: `trigger_irq()` delegates to PIC.
- **A20 gate readback**: Port 0x92 bit 1 returns A20 state.

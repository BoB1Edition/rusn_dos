# Bus crate — трейты, примитивы и материнская плата

## Обзор

`crate/bus` — ядро абстракций эмулятора. Определяет трейты для CPU, памяти, периферии и дисплея, а также реализует материнскую плату с конкретной периферией.

```
crate/bus/src/
├── lib.rs          — реэкспорт всех публичных типов
├── machine.rs      — Machine trait (системная шина)
├── cpu.rs          — Cpu trait
├── peripheral.rs   — Peripheral trait
├── display.rs      — Display trait (окно/ввод)
├── memory.rs       — Memory (boxed-slice RAM)
├── motherboard.rs  — Motherboard (реализует Machine)
└── peripherals/    — PIC, PIT, клавиатура, VGA, шрифты
    ├── mod.rs
    ├── pic.rs
    ├── pit.rs
    ├── keyboard.rs
    ├── video/        — VGA (разбит: core, dac, planar, render, peripheral, vbe, types)
    │   ├── mod.rs
    │   ├── core.rs
    │   ├── dac.rs
    │   ├── planar.rs
    │   ├── render.rs
    │   ├── peripheral.rs
    │   ├── vbe.rs
    │   └── types.rs
    └── fonts_vga8x16.rs
```

## Трейты

### `Machine` (машина/системная шина)

CPU и периферия взаимодействуют с системой исключительно через `&mut dyn Machine`:

```rust
pub trait Machine {
    fn read_mem_u8(&self, addr: u32) -> u8;
    fn write_mem_u8(&mut self, addr: u32, val: u8);
    fn read_mem_u16(&self, addr: u32) -> u16 { /* lo | hi<<8 */ }
    fn write_mem_u16(&mut self, addr: u32, val: u16) { /* два байта */ }
    fn read_mem_u32(&self, addr: u32) -> u32 { /* два u16 */ }
    fn write_mem_u32(&mut self, addr: u32, val: u32) { /* два u16 */ }
    fn in_port(&mut self, port: u16) -> u8;
    fn out_port(&mut self, port: u16, val: u8);
    fn in_port16(&mut self, port: u16) -> u16;
    fn in_port32(&mut self, port: u16) -> u32;
    fn out_port16(&mut self, port: u16, val: u16);
    fn out_port32(&mut self, port: u16, val: u32);
    fn trigger_irq(&mut self, irq_line: u8);
    fn handle_software_interrupt(&mut self, vector: u8) -> bool;
    fn is_halted(&self) -> bool;
    fn halt(&mut self);
    fn cycles(&self) -> u64;         // счётчик тактов машины
    fn add_cycles(&mut self, n: u64); // «прокрутить» время: PIT/video-retrace
}
```

Методы `read_mem_u16/32`, `write_mem_u16/32`, `in_port16/32`, `out_port16/32` имеют реализации по умолчанию через последовательные однобайтовые вызовы (little-endian).

- `handle_software_interrupt` — CPU вызывает его при инструкции INT n. Если возвращает `true`, прерывание обработано внутренне; если `false` — CPU читает IVT и делает far jump на внешний обработчик.

### `Cpu` (процессор)

```rust
pub trait Cpu {
    fn step(&mut self, machine: &mut dyn Machine);
    fn is_halted(&self) -> bool;
    fn halt(&mut self);
}
```

Реализован в `crate/x86` как `X86Cpu`.

### `Peripheral` (периферийное устройство)

```rust
pub trait Peripheral {
    fn port_read(&mut self, port: u16) -> u8 { 0 }
    fn port_write(&mut self, port: u16, val: u8) {}
    fn mem_read(&mut self, addr: u32) -> u8 { 0 }
    fn mem_write(&mut self, addr: u32, val: u8) {}
    fn tick(&mut self) {}
}
```

Все методы опциональны. Периферия регистрируется в Motherboard и вызывается из `in_port`/`out_port`/`read_mem_u8`/`write_mem_u8`.

### `Display` (окно/ввод)

```rust
pub trait Display {
    fn is_open(&self) -> bool;
    fn size(&self) -> (usize, usize);
    fn poll_keys(&mut self) -> Vec<(u8, u8)>;
    fn update(&mut self, pixels: &[u32], width: usize, height: usize);
    fn pump_events(&mut self) {}
}
```

- `poll_keys()` — возвращает новые нажатия с прошлого вызова: `(scancode, ascii)`.
- `pump_events()` — опционально: перерисовывает последний кадр (используется при suspend для поддержания окна).

Реализован в `crate/gui` как `EmuWindow`.

### `Memory` (RAM)

```rust
pub struct Memory { data: Box<[u8]>, size: usize }

impl Memory {
    pub fn new(size: usize) -> Self;
    pub fn from_slice(data: Box<[u8]>) -> Self;
    pub fn read_u8(&self, addr: u32) -> u8;
    pub fn write_u8(&mut self, addr: u32, value: u8);
    pub fn len(&self) -> usize;
    pub fn is_empty(&self) -> bool;
    pub fn as_slice(&self) -> &[u8];
}
```

Обращается к памяти с контролем границ (лог на out-of-bounds, возврат 0 при чтении).

## Motherboard (материнская плата)

Реализует `Machine`, объединяя CPU, RAM и периферию:

Поля:

| Поле | Тип | Описание |
|------|-----|----------|
| `memory` | `Memory` | RAM |
| `video` | `VideoMemory` | VGA (текст/Mode13h/planar), DAC, CRTC, AC |
| `keyboard` | `Keyboard` | 8042 + BIOS буфер |
| `pic` | `Pic` | 8259A ×2, каскад (ICW/OCW, IRR/ISR, rotate, poll) |
| `pit` | `Pit` | 8254 (3 канала, режимы 0–5, latch) |
| `cycles` | `u64` | Счётчик тактов машины |
| `cpu_hz` | `NonZeroU32` | Частота модели CPU (используется в конверсии такты→тики) |
| `pit_acc` | `u64` | Остаток конверсии такты→тики PIT (накопление) |
| `halted` | `bool` | флаг останова машины |
| `a20_enabled` | `bool` | A20 gate |
| `a20_command_pending` | `bool` | Флаг ожидания команды A20 |

Создание: `Motherboard::new(memory_size, cpu_hz: NonZeroU32)` (частота из `CpuModel::cpu_hz_nz()`).

Порты I/O:

| Порты | Устройство | Метод |
|-------|-----------|-------|
| 0x60, 0x64 | Keyboard | `keyboard.port_read/write` |
| 0x20, 0x21, 0xA0, 0xA1 | PIC | `pic.port_read/write` |
| 0x40–0x43 | PIT | `pit.port_read/write` |
| 0x3C0, 0x3C1 | VGA Attribute Controller | `video.port_read/write` |
| 0x3C2 | VGA Miscellaneous Output | `video.port_read/write` |
| 0x3C4, 0x3C5 | VGA Sequencer | `video.port_read/write` |
| 0x3C6–0x3C9 | VGA DAC | `video.port_read/write` |
| 0x3CE, 0x3CF | VGA Graphics Controller | `video.port_read/write` |
| 0x3D4, 0x3D5 | VGA CRTC | `video.port_read/write` |
| 0x3DA | VGA Input Status 1 | `video.port_read` |
| 0xE0000000+ | VBE LFB | MMIO (read_lfb/write_lfb) |
| 0xFE000-0xFE1FF | VBE ROM | MMIO (vbe_info_block) |
| 0x92 | A20 gate | прямое чтение/запись |

MMIO (video):

| Диапазон (внутреннее смещение) | Режим | Назначение |
|-------|-------|------------|
| 0x18000–0x1FFFF | Text80x25 | Текстовый буфер B8000 |
| 0x00000–0x0FFFF | Planar | Плоскости VGA A0000 |
| 0x00000–0x0F9FF | Mode13h | Framebuffer A0000 |

### Прерывания

- `trigger_irq(irq 0..15)` — защёлкивает линию в PIC (8–15 через cascade-бит 2 мастера);
  арбитраж очереди — PIC (`pending_vector()`/`acknowledge()`), см. ниже.
- `handle_software_interrupt(vector)` — возвращает `is_internal(vector)` (CS=0xF000).

### Время (add_cycles)

```
add_cycles(n):
  cycles += n
  ticks = (pit_acc + n * PIT_HZ) / cpu_hz    # PIT_HZ = 1_193_182
  pit_acc = (pit_acc + n * PIT_HZ) % cpu_hz
  pit.advance(ticks) → фронт IRQ0 → pic.trigger_irq(0)
  video.advance_cycles(n, cpu_hz)            # retrace 0x3DA
```

### A20 gate

- `apply_a20_mask(addr)` — обнуляет бит 20 если `a20_enabled == false`.
- Управляется через порт 0x92 (бит 1) или keyboard controller (команда 0xD1).
- `a20_command_pending` — флаг, устанавливаемый при записи 0xD1 в 0x64, сбрасываемый при записи байта в 0x60.

## Периферия

### PIC (8259A ×2, каскад) — `pic.rs`

Два каскадированных контроллера: master 0x20/0x21 (база 08h), slave 0xA0/0xA1 (база 70h),
slave подключён к IRQ2 мастера. Состояние ПОСЛЕ POST (Q209=A): маски master F8h,
slave FFh, edge-triggered, 8086-режим.

Внутри каждый чип — `Chip { base, mask, irr, isr, lowest, icw_step, ... }`.

Методы:

- `trigger_irq(irq)` — флажок запроса (8–15 → в slave + cascade-бит мастера).
- `has_pending()` — дешёвый арбитраж (IRR & !mask).
- `pending_vector()` — какой вектор будет (предсказание; совпадает с `acknowledge()`).
- `acknowledge()` — признать линию: IRR↓, ISR↑, вернуть вектор (slave-вектор для
  каскада; спурийный `master+7` при замаскированном slave без потери запроса).
- `port_read/write(0x20/0x21, 0xA0/0xA1)` — ICW1-4, OCW1-3, EOI (specific/nonspecific/
  rotate/set-priority), poll, чтение IRR/ISR по OCW3, маски.

Упрощения (Б305): level-triggered хранится, но линии не отслеживаются; SFNM хранится,
вложенность slave не моделируется. Базы фиксированы 08h/70h (Q210=A) — конфиг
`[interrupts]` их проверяет, а не настраивает.

### PIT (8254) — `pit.rs`

Три канала (0x40–0x42), счётчик 14.31818 МГц / 12 = **1 193 182** Гц. Тактируется
ИЗВНЕ `Motherboard::add_cycles` → `Pit::advance(ticks)` (O(1) — деление на период).

- Программирование: порт 0x43 (SC/RW/mode/BCD), запись reload (RW=1 LSB, 2 MSB,
  3 оба байта), latch (RW=00), `reload==0` → 65536.
- Режимы: 0 (one-shot), 2 (rate generator), 3 (square wave, высокий (N+1)/2),
  4/5 (one-shot уровень на терминальном счёте); mode 6≡2, 7≡3; BCD-флаг хранится,
  счёт двоичный (Б291).
- `advance(ticks) -> u32` — фронты OUT канала 0; каждый фронт → `PIC.trigger_irq(0)`
  (Q194=A). `channel(ch)`/`out(ch)` — отладочные проекции.
- Состояние ПОСЛЕ POST: канал 0 = mode 3, reload 0, запущен.

Тесты моделей — юнит в `pit.rs` (9) и `pic.rs` (11), без хост-таймеров.

### Keyboard (8042)

Поля:

- `buffer: VecDeque<u16>` — BIOS-буфер клавиш (`(scancode << 8) | ascii`).
- `shift_flags: u8` — состояние Shift/Ctrl/Alt (BDA 0x417).
- `command_byte: u8` — состояние контроллера.

Методы:

- `push_key(scancode, ascii)` — добавить в буфер, обновить shift_flags.
- `pop_key()` — извлечь, обновить BDA.
- `peek_key()` — посмотреть без извлечения.
- `keyboard_read(port)` / `keyboard_write(port, val)` — порты 0x60/0x64.

### VGA (VideoMemory)

Полноценная эмуляция VGA:

- Текстовый режим 80x25 (640×400).
- Mode 13h (320×200×8, 256 цветов).
- Планарные режимы: Mode 0Dh (320×200×16), 0Eh (640×200×16), 10h (640×350×16), 12h (640×480×16) — write modes 0–3, read modes 0/1 (color compare), bit mask, ALU, latches.
- VBE (VESA BIOS Extensions): Mode 101h (640×480×256), 103h (800×600×256), 105h (1024×768×256), 112h (640×480×24-bit). LFB на 0xE0000000 (1024×768, 1MB), VBE ROM на 0xFE000 (512B), banking через окно A0000.
- DAC 18-bit палитра (256 цветов, 6 бит на канал).
- VGA Sequencer (0x3C4/0x3C5): маппинг страниц, режимы.
- VGA Graphics Controller (0x3CE/0x3CF): режимы чтения 0/1, записи 0–3, bit mask, ALU.
- VGA CRTC (0x3D4/0x3D5): start address, cursor, offset, scanlines.
- VGA Attribute Controller (0x3C0/0x3C1): palette mapping, blink, plane enable.
- VGA Input Status 1 (0x3DA): retrace тайминг, сброс flip-flop.

Подробнее — в `docs/architecture.md` (раздел Video System).

## Lib.rs — публичный API

```rust
pub use display::Display;
pub use machine::Machine;
pub use memory::Memory;
pub use peripheral::Peripheral;
pub use motherboard::Motherboard;
pub use cpu::Cpu;
pub use peripherals::pit::Pit;
pub use peripherals::video::{VideoMemory, VideoMode};
```

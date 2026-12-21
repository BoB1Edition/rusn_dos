# x87 FPU — Эмуляция сопроцессора (crate/x86/src/fpu/)

Программная эмуляция 80387 для real-mode DOS-приложений. Реализация живёт в `crate/x86/src/fpu/` и вызывается из декодера x86 через ESC-опкоды **D8h–DFh** (`execute_esc`).

## Зачем

DOS-программы использовали FPU для вычислений с плавающей точкой (игры, CAD, математические пакеты). Современные хосты не имеют нативного x87; 80-битный расширенный формат (`long double` не всегда доступен). Эмуляция даёт:

- достаточную точность (80-битная мантисса вместо f64) для DOS-софта;
- контроль исключений (CW/SW) в отличии от нативных f32/f64;
- единый тракт со всем остальным CPU (ModRM, память, трассировка, отчёты).

## Структура модуля

```
crate/x86/src/fpu/
├── mod.rs      — re-export'ы (F80, F80Class, операции arith/convert/state, execute_esc, константы CR0_*)
├── f80.rs      — 80-битный формат F80 (знак, экспонента, мантисса) + F80Class (NaN/Inf/Denorm/Zero/...)
├── arith/      — распакованные арифметика/округление:
│   ├── mod.rs     — re-export'ы операций arith (обратно-совместимый путь `arith::add` и т.д.)
│   ├── types.rs   — RoundingMode, ExceptionFlags, CmpResult
│   ├── util.rs    — Unpacked/UnpackedKind, распаковка, сдвиги с GRS, round_pack/round_single
│   ├── basic.rs   — add/sub/mul/div/sqrt, neg
│   ├── cmp.rs     — cmp, ftst
│   ├── integer.rs — round_to_integer (FRNDINT)
│   └── tests.rs   — юнит-тесты арифметики (59)
├── convert/     — конверсия F80 ↔ i16/i32/i64/f32/f64/BCD (80-бит, 18 цифр):
│   ├── mod.rs     — re-export'ы API convert
│   ├── util.rs    — Norm/normalize, round_shift, should_increment, from_u64_mag
│   ├── int.rs     — from_i16/i32/i64, to_i16/i32/i64
│   ├── float.rs   — from/to f32/f64 (+bits), overflow/nan-кодирование
│   ├── bcd.rs     — from_bcd/to_bcd, BCD_DIGITS (18 цифр)
│   └── tests.rs   — юнит-тесты конверсии (42)
├── state/       — состояние x87:
│   ├── mod.rs     — биты STAT_*/CTRL_* (12/6 + CTRL_DEFAULT), re-export'ы
│   ├── tag.rs     — Tag (Valid/Zero/Special/Empty)
│   ├── fpu.rs     — FpuState: CW/SW/TOP/Tag, стек из 8 F80, биты исключений
│   └── tests.rs   — юнит-тесты состояния (19)
├── control.rs  — FNINIT/FSTCW/FSTSW/FLDCW/FCLEX/FFREE/... control-инструкции
└── esc/        — execute_esc: диспетчер D8–DF, ModRM, #NM (CR0.EM/TS), unmasked-исключение:
    ├── mod.rs     — execute_esc (CR0.EM/TS → #NM), not_impl, константы CR0_*
    ├── d8.rs      — FADD/FMUL/FCOM/FCOMP/FSUB/FSUBR/FDIV/FDIVR (m32/STi)
    ├── d9.rs      — FLD/FST/FSTP m32, FLDCW/FNSTCW, FLD/FXCH/FCHS/FABS/FTST/FXAM/FLDPI.../FSQRT/FRNDINT
    ├── dc.rs      — FADD/.../FCOMPP (m64/STi)
    ├── dd.rs      — FLD/FST/FSTP m64, FFREE/FFREEP, FUCOM/FUCOMP/FUCOMPP, FNSTSW m16
    ├── misc.rs    — DA/DB/DE/DF (заглушки, FNINIT, FNSTSW AX)
    └── tests.rs   — юнит-тесты диспетчера (34)
```

## Формат F80 (`f80.rs`)

80-битный extended-формат IEEE-754:

| Бит | Поле |
|-----|------|
| 79     | знак (1) |
| 78–64  | экспонента (15), смещение = 16383 (0x3FFF) |
| 63–0   | мантисса (64, явный бит целой 1) |

Хранится в двух полях: `sign_exp: u16` (знак + экспонента) и `mant: u64`. `F80Class` описывает класс значения: `Zero, Normal, Denormal, Inf, NaN, Unsupported`. NaN может быть quiet/signaling (бит 62).

## Арифметика (`arith/`)

- Распаковка: `F80 → Unpacked` (знак + значащие биты + экспонента) — точный путь без потери точности.
- Операции: `add`, `sub`, `mul`, `div`, `sqrt`, `round_to_integer` (FRNDINT), `neg`, `abs`, `cmp`, `ftst`.
- Округление: `RoundingMode` из CW (NearestEven / Down / Up / Truncate), `round_single` → F80.
- Исключения: `ExceptionFlags` (invalid, denormal, zero-divide, overflow, underflow, precision) — маппятся в биты SW (IE/DE/ZE/OE/UE/PE) и при незамаскированном бите CW → unmasked-exception halt.

## Конверсия (`convert/`)

| Направление | Функции |
|-------------|---------|
| Целые | `from_i16/i32/i64`, `to_i16/i32/i64` (с округлением по CW и проверкой переполнения) |
| Плавающие | `from_f32/f64`, `to_f32/f64` (+ битовые варианты) |
| BCD | `from_bcd/to_bcd` (80-битный packed BCD, 18 цифр) — для FBLD/FBSTP |

## Состояние (`state/`)

`FpuState`:
- `control: u16` (CW): 4 бита округления, 6 бит масок исключений.
- `status: u16` (SW): биты исключений (IE/DE/ZE/OE/UE/PE), ES (error summary), C0–C3 (сравнения), TOP (указатель стека, 3 бита).
- `tags: u16` (TW): по 2 бита на регистр (empty/zero/normal/special).
- `st: [F80; 8]` — стек.

Доступ к ST(i) через `st(top)`, инкремент/декремент TOP, `tag_word()`. FPU-регистры адресуются относительно TOP (как в железе).

## Диспетчер ESC (`esc/`)

`execute_esc(cpu, machine, opcode)` для D8–DF:

1. Если `CR0.EM` или `CR0.TS` → лог + `halted = true` (**#NM**; TODO см. ERRORS.md #41).
2. Читает ModRM (`ModRm::from_byte` + `resolve_address` при памяти).
3. Вызывает `dispatch_d8..dispatch_df` по старшему опкоду.
4. Если после операции SW выставился ES (unmasked-исключение) — лог с полным статусом.
5. Необработанная кодировка → `stop::halt_modrm(StopKind::FpuEsc, ...)` — НЕ молчаливый no-op.

### ELI5: `D9 /0` (FLD m32fp) выглядит как…

- `fetch_u8` → 0xD9, decode ModRM (например `00 /0` mod=00 reg=000 rm=000 → [eax+disp]? в 16-bit DS:[BX+SI]).
- В `dispatch_d9` по `modrm.reg_field == 0` → `convert::from_f32(mem32)`, `state.st(top+1) = value`.

## Что реализовано (25.11.2026)

- **Загрузка/сохранение**: FLD/FST/FSTP для m32fp/m64fp/m80fp и целых (FILD/FIST/FISTP), FLD1/FLDZ.
- **Арифметика**: FADD/FSUB/FSUBR/FMUL/FDIV/FDIVR (+ pop-варианты), FSQRT, FABS, FCHS, FRNDINT.
- **Сравнения**: FCOM/FCOMP/FCOMPP, FUCOM/FUCOMP, FTST (C0–C3 в SW); FCOMI/FUCOMI → EFLAGS.
- **Контроль состояния**: FNINIT, FSTCW/FNSTCW/FNSTSW (в т.ч. FSTSW AX), FLDCW, FCLEX/FNCLEX, FFREE.
- **Константы**: FLD1, FLDZ (POP-имена по спецификации).

## План/не сделано

| Инструкции | Статус |
|------------|--------|
| FSIN/FCOS/FSINCOS/FPTAN/FPATAN/F2XM1/FYL2X/FYL2XP1, FXTRACT | ❌ не реализованы (`StopKind::FpuEsc`) |
| FCOMI/FUCOMI/FCOMIP/FUCOMIP с EFLAGS | ⚠ частично |
| #NM как IRQ-исключение (вместо halt) | ❌ ERRORS.md #41 |
| Синхронные исключения (WAIT-эмуляция) | ❌ WAIT — no-op |

## Тесты

- Юнит-тесты в каждом модуле: `arith/` 59, `convert/` 42, `f80.rs` 12, `state/` 19, `control.rs` 4, `esc/` 34 (итого 170).
- DOS-программа `test/test_fpu.asm` — интеграционная проверка из DOS.

## Подключение новых x87-инструкций

1. Работа с операндом — по месту (данные/арифметика/конверсия/состояние).
2. Обработать кодировку в соответствующем `dispatch_XX` в `esc/` (`d8.rs`/`d9.rs`/`dc.rs`/`dd.rs`/`misc.rs`).
3. Не оставлять «молчаливых» no-op: необработанные → `stop::halt_modrm(StopKind::FpuEsc)`.
4. Добавить юнит-тест в соответствующий модуль `fpu/` + при необходимости тест-программу.
5. Обновить `docs/x87-fpu.md` и `docs/x86.md`.

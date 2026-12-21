// Ver: 5 File: crate/bus/src/peripherals/pic/tests.rs

use crate::peripheral::Peripheral;

use super::*;

/// Q209=A: маски после POST; вектор = base + линия.
#[test]
fn post_state_and_vector() {
    let mut p = Pic::new();
    assert_eq!(p.master_mask(), 0xF8);
    assert_eq!(p.slave_mask(), 0xFF);
    p.trigger_irq(0);
    assert_eq!(p.acknowledge(), Some(0x08));
    p.port_write(0x20, 0x20);
    p.trigger_irq(1);
    assert_eq!(p.acknowledge(), Some(0x09));
}

#[test]
fn cascade_reasserts_when_slave_still_pending() {
    let mut p = Pic::new();
    p.port_write(0xA1, 0x00);
    p.trigger_irq(8);
    p.trigger_irq(9);          // оба защёлкнуты ДО признания
    assert_eq!(p.acknowledge(), Some(0x70));
    p.port_write(0xA0, 0x20);  // EOI slave
    p.port_write(0x20, 0x20);  // EOI мастера (cascade)
    assert_eq!(p.pending_vector(), Some(0x71), "IRQ9 не должен потеряться");
    assert_eq!(p.acknowledge(), Some(0x71));
}

#[test]
fn masked_line_not_acknowledged() {
    let mut p = Pic::new();
    p.trigger_irq(3); // запрещена маской F8h
    assert!(!p.has_pending());
    assert_eq!(p.acknowledge(), None);
}

/// ISR блокирует и младшие, и равный приоритет — до EOI.
#[test]
fn isr_blocks_same_and_lower_until_eoi() {
    let mut p = Pic::new();
    p.trigger_irq(0);
    p.trigger_irq(1);
    assert_eq!(p.acknowledge(), Some(0x08));
    assert_eq!(p.acknowledge(), None, "IRQ1 младше IRQ0 в обслуживании");
    p.port_write(0x20, 0x20); // nonspecific EOI
    assert_eq!(p.acknowledge(), Some(0x09));
}

#[test]
fn specific_eoi_clears_named_line() {
    let mut p = Pic::new();
    p.trigger_irq(1);
    assert_eq!(p.acknowledge(), Some(0x09));
    p.trigger_irq(0);
    assert_eq!(p.acknowledge(), Some(0x08), "IRQ0 старше ISR1 — вытесняет");
    assert_eq!(p.master_isr(), 0b11);
    p.port_write(0x20, 0x61); // specific EOI, линия 1
    assert_eq!(p.master_isr(), 0b01);
}

/// Б18c/Б18d: cascade — вектор от slave, ISR у обоих, EOI обоим.
#[test]
fn cascade_uses_slave_vector_and_both_isr() {
    let mut p = Pic::new();
    p.port_write(0xA1, 0x00);
    p.trigger_irq(8);
    assert_eq!(p.acknowledge(), Some(0x70));
    assert_ne!(p.master_isr() & (1 << CASCADE_IRQ), 0);
    assert_ne!(p.slave_isr() & 1, 0);
    p.port_write(0xA0, 0x20);
    p.port_write(0x20, 0x20);
    assert_eq!(p.master_isr(), 0);
    assert_eq!(p.slave_isr(), 0);
}

/// Б18a: полная последовательность ICW1–4 перепрограммирует базу.
#[test]
fn icw_sequence_reprograms_base() {
    let mut p = Pic::new();
    p.port_write(0x20, 0x11); // ICW1: cascade + ICW4
    p.port_write(0x21, 0x50); // ICW2: база
    p.port_write(0x21, 0x04); // ICW3: slave на IRQ2
    p.port_write(0x21, 0x01); // ICW4: 8086
    p.port_write(0x21, 0xFE); // OCW1: разрешить IRQ0
    p.trigger_irq(0);
    assert_eq!(p.acknowledge(), Some(0x50));
}

/// Б18e: OCW3 выбирает IRR/ISR для чтения порта команды.
#[test]
fn ocw3_selects_isr_readback() {
    let mut p = Pic::new();
    p.trigger_irq(0);
    assert_eq!(p.port_read(0x20), 0x01, "по умолчанию IRR");
    p.port_write(0x20, 0x0B); // OCW3: RR=1, RIS=1
    assert_eq!(p.port_read(0x20), 0x00, "ISR ещё пуст");
    assert_eq!(p.acknowledge(), Some(0x08));
    assert_eq!(p.port_read(0x20), 0x01, "теперь ISR");
}

/// Б18e: rotate on nonspecific EOI двигает приоритет.
#[test]
fn rotate_on_eoi_moves_priority() {
    let mut p = Pic::new();
    p.trigger_irq(0);
    p.trigger_irq(1);
    assert_eq!(p.acknowledge(), Some(0x08));
    p.port_write(0x20, 0xA0); // rotate + nonspecific EOI → IRQ0 стал младшим
    p.trigger_irq(0);
    assert_eq!(p.acknowledge(), Some(0x09), "IRQ1 теперь старше IRQ0");
}

#[test]
fn cascade_blocked_by_slave_isr_keeps_request() {
    let mut p = Pic::new();
    p.port_write(0xA1, 0x00); // разрешить линии slave
    p.trigger_irq(8);
    assert_eq!(p.acknowledge(), Some(0x70));
    p.trigger_irq(9); // новый запрос, пока IRQ8 в обслуживании
    p.port_write(0x20, 0x20); // EOI только мастеру
    assert_eq!(p.acknowledge(), None, "slave занят — признавать нечего");
    assert_ne!(
        p.master_irr() & (1 << CASCADE_IRQ),
        0,
        "запрос обязан остаться в IRR мастера"
    );
    p.port_write(0xA0, 0x20); // EOI slave
    assert_eq!(
        p.acknowledge(),
        Some(0x71),
        "IRQ9 доставится после EOI slave"
    );
}

/// pending_vector() обязан предсказывать ровно то, что выдаст acknowledge().
#[test]
fn pending_vector_matches_acknowledge() {
    let mut p = Pic::new();
    assert_eq!(p.pending_vector(), None);
    assert_eq!(p.acknowledge(), None);

    p.trigger_irq(0);
    assert_eq!(p.pending_vector(), Some(0x08));
    assert_eq!(p.acknowledge(), Some(0x08));

    p.trigger_irq(1); // младше ISR0 — заблокирован
    assert_eq!(p.pending_vector(), None);
    assert_eq!(p.acknowledge(), None);
    p.port_write(0x20, 0x20);
    assert_eq!(p.pending_vector(), Some(0x09));
    assert_eq!(p.acknowledge(), Some(0x09));

    // cascade: slave замаскирован → spurious IRQ7, ISR не ставится,
    // но запрос остаётся защёлкнутым в IRR slave.
    let mut p = Pic::new();
    p.trigger_irq(8);
    assert_eq!(p.pending_vector(), Some(0x0F));
    assert_eq!(p.acknowledge(), Some(0x0F));
    assert_eq!(p.master_isr(), 0, "spurious не ставит ISR");
    assert_ne!(p.slave_irr() & 1, 0, "замаскированный запрос защёлкнут");

    // cascade: slave разрешён → вектор slave, ISR у обоих.
    let mut p = Pic::new();
    p.port_write(0xA1, 0x00);
    p.trigger_irq(9);
    assert_eq!(p.pending_vector(), Some(0x71));
    assert_eq!(p.acknowledge(), Some(0x71));

    // cascade заблокирован ISR slave → None, запрос мастера сохранён.
    p.trigger_irq(10);
    p.port_write(0x20, 0x20);
    assert_eq!(p.pending_vector(), None);
    assert_eq!(p.acknowledge(), None);
    assert_ne!(p.master_irr() & (1 << CASCADE_IRQ), 0);
}

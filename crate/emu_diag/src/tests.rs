// Ver: 1 File: crate/emu_diag/src/tests.rs

use super::*;

#[test]
fn trace_format_aliases() {
    assert_eq!(TraceFormat::parse("FIX"), Some(TraceFormat::Fixed));
    assert_eq!(TraceFormat::parse("fix"), Some(TraceFormat::Fixed));
    assert_eq!(TraceFormat::parse(" DOSBox-X "), Some(TraceFormat::DosBox));
    assert_eq!(TraceFormat::parse("nope"), None);
    assert_eq!(TraceFormat::default(), TraceFormat::Default);
}

#[test]
fn stubs_fall_back_to_default() {
    assert!(TraceFormat::DosBox.is_stub());
    assert!(TraceFormat::Json.is_stub());
    assert_eq!(TraceFormat::DosBox.effective(), TraceFormat::Default);
    assert_eq!(TraceFormat::Fixed.effective(), TraceFormat::Fixed);
}

#[test]
fn stop_format_parse() {
    assert_eq!(StopFormat::parse("JSON"), Some(StopFormat::Json));
    assert_eq!(StopFormat::parse("text"), Some(StopFormat::Text));
    assert_eq!(StopFormat::parse("xml"), None);
}

#[test]
fn report_json_roundtrip() {
    let mut r = StopReport::new(StopKind::Opcode0F, "0F AFh", 0x1000, 0x0100);
    r.bytes = vec![0x0F, 0xAF, 0xC1];
    r.regs.eax = 0xDEAD_BEEF;
    r.modrm = Some(ModRmSnap {
        byte: 0xC1,
        mod_: 3,
        reg: 0,
        rm: 1,
    });
    let json = r.to_json();
    let back: StopReport = serde_json::from_str(&json).unwrap();
    assert_eq!(back.kind, StopKind::Opcode0F);
    assert_eq!(back.bytes, vec![0x0F, 0xAF, 0xC1]);
    assert_eq!(back.regs.eax, 0xDEAD_BEEF);
    assert_eq!(back.modrm.unwrap().mod_, 3);
    assert!(
        json.contains("\"mod\": 3"),
        "поле mod должно называться mod"
    );
}

#[test]
fn report_text_has_key_fields() {
    let mut r = StopReport::new(StopKind::FpuEsc, "x87 D9h /7", 0x072F, 0x0123);
    r.bytes = vec![0xD9, 0x3E, 0x00, 0x02];
    r.fpu = Some(FpuSnap {
        control: 0x037F,
        status: 0x3800,
        tags: 0xFFFF,
        top: 7,
        st: Default::default(),
    });
    r.dos = Some(DosSnap {
        ah: 0x4B,
        al: 0,
        psp: 0x072F,
        exit_code: 0,
    });
    let t = r.to_text();
    assert!(t.contains("x87 INSTRUCTION NOT IMPLEMENTED"));
    assert!(t.contains("072F:00000123"));
    assert!(t.contains("D9 3E 00 02"));
    assert!(t.contains("CW=037F"));
    assert!(t.contains("AH=4B"));
}

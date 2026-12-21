// Ver: 12 File: crate/emu_config/src/config/tests.rs

use std::collections::HashMap;

use super::*;

#[test]
fn environment_keys_are_case_insensitive() {
    let cfg: EnvironmentConfig = toml::from_str(r#"path = "C:\\TOOLS""#).unwrap();
    assert_eq!(cfg.get("PATH"), Some("C:\\TOOLS"));
    assert_eq!(cfg.get("path"), Some("C:\\TOOLS"));
    assert_eq!(cfg.get("PaTh"), Some("C:\\TOOLS"));
}

#[test]
fn environment_serializes_flat() {
    let mut variables = HashMap::new();
    variables.insert("PATH".to_string(), "C:\\".to_string());
    let text = toml::to_string(&EnvironmentConfig { variables }).unwrap();
    assert!(text.contains("PATH = "), "{text}");
    assert!(!text.contains("[variables]"), "{text}");
}

/// Б271 + Q144=A: 'p' (0x70) > 'P' (0x50) → побеждает строчный ключ.
#[test]
fn environment_duplicate_keys_are_deterministic() {
    let cfg: EnvironmentConfig = toml::from_str("path = \"A\"\nPATH = \"B\"\n").unwrap();
    assert_eq!(cfg.get("PATH"), Some("A"));
}

/// T0.7.7: пустая секция обязана совпадать с impl Default.
#[test]
fn empty_section_equals_default() {
    assert_eq!(
        toml::from_str::<CpuConfig>("").unwrap(),
        CpuConfig::default()
    );
    assert_eq!(
        toml::from_str::<MachineConfig>("").unwrap(),
        MachineConfig::default()
    );
    assert_eq!(
        toml::from_str::<VideoConfig>("").unwrap(),
        VideoConfig::default()
    );
    assert_eq!(
        toml::from_str::<SoundConfig>("").unwrap(),
        SoundConfig::default()
    );
    assert_eq!(
        toml::from_str::<FilesystemConfig>("").unwrap(),
        FilesystemConfig::default()
    );
    assert_eq!(
        toml::from_str::<ShellConfig>("").unwrap(),
        ShellConfig::default()
    );
    assert_eq!(
        toml::from_str::<TimeConfig>("").unwrap(),
        TimeConfig::default()
    );
    assert_eq!(
        toml::from_str::<ProvidersConfig>("").unwrap(),
        ProvidersConfig::default()
    );
    assert_eq!(
        toml::from_str::<InterruptsConfig>("").unwrap(),
        InterruptsConfig::default()
    );
    assert_eq!(
        toml::from_str::<PortsConfig>("").unwrap(),
        PortsConfig::default()
    );
    assert_eq!(
        toml::from_str::<RunConfig>("").unwrap(),
        RunConfig::default()
    );
    assert_eq!(
        toml::from_str::<ToolchainConfig>("").unwrap(),
        ToolchainConfig::default()
    );
    assert_eq!(
        toml::from_str::<LogConfig>("").unwrap(),
        LogConfig::default()
    );
    assert_eq!(
        toml::from_str::<GuiConfig>("").unwrap(),
        GuiConfig::default()
    );
}

#[test]
fn partial_override_keeps_other_defaults() {
    let v: VideoConfig = toml::from_str(r#"type = "svga""#).unwrap();
    assert_eq!(v.r#type, "svga");
    assert_eq!(v.available_types, VideoConfig::default().available_types);

    let m: MachineConfig = toml::from_str("ems = true").unwrap();
    assert!(m.ems);
    assert_eq!(m.a20_enable, MachineConfig::default().a20_enable);
}

#[test]
fn driver_requires_letter_and_path() {
    assert!(toml::from_str::<DriverConfig>("letter = \"C\"").is_err());
    assert!(toml::from_str::<DriverConfig>("path = \"./x\"").is_err());
    let d: DriverConfig = toml::from_str("letter = \"C\"\npath = \"./x\"").unwrap();
    assert_eq!(d.read_only, DriverConfig::default().read_only);
}

#[test]
fn driver_mount_system_defaults_false() {
    let d: DriverConfig = toml::from_str("letter = \"R\"\npath = \"./test\"").unwrap();
    assert!(!d.mount_system);
    let d: DriverConfig =
        toml::from_str("letter = \"R\"\npath = \"./test\"\nmount_system = true").unwrap();
    assert!(d.mount_system);
}

#[test]
fn cpu_empty_section_equals_default() {
    assert_eq!(
        toml::from_str::<CpuConfig>("").unwrap(),
        CpuConfig::default()
    );
}

#[test]
fn cpu_partial_override_keeps_other_defaults() {
    let c: CpuConfig = toml::from_str("fpu = false").unwrap();
    assert!(!c.fpu);
    assert_eq!(c.model, CpuConfig::default().model);
}

/// Q164: опечатка в ключе — фатальная ошибка, а не молчаливое игнорирование.
#[test]
fn unknown_field_is_rejected() {
    assert!(toml::from_str::<VideoConfig>("widht = 1024").is_err());
    assert!(toml::from_str::<MachineConfig>("memorykb = 1024").is_err());
    assert!(
        toml::from_str::<DriverConfig>("letter=\"C\"\npath=\"./\"\nreadonly=false").is_err()
    );
}

/// Q162=A: размер игрового окна принадлежит [video].
#[test]
fn video_owns_window_size() {
    let v: VideoConfig = toml::from_str("width = 1024\nheight = 768").unwrap();
    assert_eq!((v.width, v.height), (1024, 768));
    assert_eq!(v.r#type, VideoConfig::default().r#type);
    assert!(toml::from_str::<GuiConfig>("width = 1024").is_err());
}

/// Q166: опечатка в словаре — ошибка, а не молчаливое поведение по умолчанию.
#[test]
fn filesystem_dictionary_is_enforced() {
    let ok: FilesystemConfig = toml::from_str(
        "open_search = \"append\"\nattr_store = \"off\"\ntime_source = \"fixed\"",
    )
    .unwrap();
    assert!(ok.validate().is_ok());

    let bad: FilesystemConfig = toml::from_str("open_search = \"apend\"").unwrap();
    let e = bad.validate().unwrap_err();
    assert!(e.to_string().contains("open_search"), "{e}");

    let bad: FilesystemConfig = toml::from_str("attr_store = \"on\"").unwrap();
    assert!(bad.validate().is_err());
    let bad: FilesystemConfig = toml::from_str("time_source = \"local\"").unwrap();
    assert!(bad.validate().is_err());
}

#[test]
fn dictionary_is_case_and_space_insensitive() {
    let c: FilesystemConfig = toml::from_str("open_search = \" APPEND \"").unwrap();
    assert!(c.validate().is_ok());
}

#[test]
fn shell_rejects_program_dir() {
    let s: ShellConfig = toml::from_str("exe_search = [\"cwd\", \"path\"]").unwrap();
    assert!(s.validate().is_ok());
    let s: ShellConfig =
        toml::from_str("exe_search = [\"cwd\", \"program_dir\", \"path\"]").unwrap();
    let e = s.validate().unwrap_err();
    assert!(e.to_string().contains("program_dir"), "{e}");
}

#[test]
fn numeric_guards_reject_zero() {
    let v: VideoConfig = toml::from_str("width = 0").unwrap();
    assert!(v.validate().is_err());
    let v: VideoConfig = toml::from_str("height = 0").unwrap();
    assert!(v.validate().is_err());
    let v: VideoConfig = toml::from_str("scale = 0").unwrap();
    assert!(v.validate().is_err());
    let t: TimeConfig = toml::from_str("fps = 0").unwrap();
    assert!(t.validate().is_err());
}

#[test]
fn numeric_guards_accept_defaults() {
    assert!(VideoConfig::default().validate().is_ok());
    assert!(TimeConfig::default().validate().is_ok());
}

#[test]
fn run_depth_guard() {
    let ok: RunConfig = toml::from_str("max_call_depth = 20").unwrap();
    assert!(ok.validate().is_ok());
    let bad: RunConfig = toml::from_str("max_call_depth = 0").unwrap();
    assert!(bad.validate().is_err());
    let bad: RunConfig = toml::from_str("max_call_depth = 256").unwrap();
    assert!(bad.validate().is_err());
}

#[test]
fn log_level_dictionary() {
    let ok: LogConfig = toml::from_str("level = \"debug\"").unwrap();
    assert!(ok.validate().is_ok());
    let bad: LogConfig = toml::from_str("level = \"verbose\"").unwrap();
    assert!(bad.validate().is_err());
}

#[test]
fn tz_offset_guard() {
    for v in ["0", "180", "-720", "1440", "-1440"] {
        let c: FilesystemConfig = toml::from_str(&format!("tz_offset_minutes = {v}")).unwrap();
        assert!(c.validate().is_ok(), "{v} должно быть допустимо");
    }
    let bad: FilesystemConfig = toml::from_str("tz_offset_minutes = 1441").unwrap();
    let e = bad.validate().unwrap_err();
    assert!(e.to_string().contains("tz_offset_minutes"), "{e}");
    let bad: FilesystemConfig = toml::from_str("tz_offset_minutes = -99999").unwrap();
    assert!(bad.validate().is_err());
}

#[test]
fn interrupts_bases_are_fixed() {
    assert!(InterruptsConfig::default().validate().is_ok());
    let bad: InterruptsConfig = toml::from_str("pic_master_base = 16").unwrap();
    let e = bad.validate().unwrap_err();
    assert!(e.to_string().contains("pic_master_base"), "{e}");
    let bad: InterruptsConfig = toml::from_str("pic_slave_base = 8").unwrap();
    assert!(bad.validate().is_err());
}

// Ver: 23 File: crate/dos/src/system/types.rs

#[derive(Debug, Clone, Default)]
pub struct ConsoleInputState {
    pub active: bool,
    pub buffer_seg: u16,
    pub buffer_off: u16,
    pub max_chars: u8,
    pub current_count: u8,
}

#[derive(Debug, Clone)]
pub struct ExecRequest {
    pub path: String,
    pub env_seg: u16,
    pub cmdline_seg: u16,
    pub cmdline_off: u16,
    pub fcb1_seg: u16,
    pub fcb1_off: u16,
    pub fcb2_seg: u16,
    pub fcb2_off: u16,
}

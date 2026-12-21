// Ver: 23 File: crate/dos/src/system/ems.rs

#[derive(Debug, Clone)]
pub struct EmsState {
    pub page_frame_segment: u16,
    pub total_pages: u16,
    pub free_pages: u16,
    pub next_handle: u16,
    pub handles: Vec<(u16, u16)>,
}

impl Default for EmsState {
    fn default() -> Self {
        Self {
            page_frame_segment: 0xD000,
            total_pages: 256,
            free_pages: 256,
            next_handle: 1,
            handles: Vec::new(),
        }
    }
}

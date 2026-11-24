// Ver: 2 File: crate/x86/src/tracer.rs

use emu_diag::TraceFormat;
use std::fs::File;
use std::io::{self, BufWriter, Write};

pub trait Tracer {
    fn log_instruction(&mut self, cs: u16, ip: u32, bytes: &[u8]);
    fn flush(&mut self) -> io::Result<()>;
}

/// Чистая функция форматирования — тестируется без файловой системы.
/// Ни одной аллокации на инструкцию: всё пишется прямо в буфер.
fn write_line<W: Write>(
    w: &mut W,
    fmt: TraceFormat,
    cs: u16,
    ip: u32,
    bytes: &[u8],
) -> io::Result<()> {
    match fmt {
        TraceFormat::Fixed => {
            write!(w, "{:04X}:{:08X}  ", cs, ip)?;
            for (i, b) in bytes.iter().enumerate() {
                if i > 0 {
                    w.write_all(b" ")?;
                }
                write!(w, "{:02X}", b)?;
            }
            writeln!(w)
        }
        // Default (и fallback для заглушек) — исторический вид.
        _ => {
            write!(w, "{:#06x}:{:#06x}:", cs, ip)?;
            for b in bytes {
                write!(w, " {:02X}", b)?;
            }
            writeln!(w)
        }
    }
}

pub struct FileTracer {
    writer: BufWriter<File>,
    format: TraceFormat,
    warned_stub: bool,
}

impl FileTracer {
    pub fn new(file_path: &str) -> io::Result<Self> {
        Self::with_format(file_path, TraceFormat::Default)
    }

    pub fn with_format(file_path: &str, format: TraceFormat) -> io::Result<Self> {
        Ok(Self {
            writer: BufWriter::new(File::create(file_path)?),
            format,
            warned_stub: false,
        })
    }

    pub fn set_format(&mut self, format: TraceFormat) {
        self.format = format;
        self.warned_stub = false;
    }

    pub fn format(&self) -> TraceFormat {
        self.format
    }
}

impl Tracer for FileTracer {
    #[inline]
    fn log_instruction(&mut self, cs: u16, ip: u32, bytes: &[u8]) {
        if self.format.is_stub() && !self.warned_stub {
            log::warn!(
                "log-format={} пока заглушка (dosbox — T2.4, json — позже); пишу default",
                self.format
            );
            self.warned_stub = true;
        }
        let _ = write_line(&mut self.writer, self.format.effective(), cs, ip, bytes);
    }

    fn flush(&mut self) -> io::Result<()> {
        self.writer.flush()
    }
}

impl Drop for FileTracer {
    fn drop(&mut self) {
        let _ = self.flush();
    }
}

pub struct NullTracer;

impl Tracer for NullTracer {
    #[inline(always)]
    fn log_instruction(&mut self, _cs: u16, _ip: u32, _bytes: &[u8]) {}
    #[inline(always)]
    fn flush(&mut self) -> io::Result<()> { Ok(()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn render(fmt: TraceFormat, cs: u16, ip: u32, bytes: &[u8]) -> String {
        let mut buf = Vec::new();
        write_line(&mut buf, fmt, cs, ip, bytes).unwrap();
        String::from_utf8(buf).unwrap()
    }

    #[test]
    fn default_format_unchanged() {
        assert_eq!(
            render(TraceFormat::Default, 0x1000, 0x0100, &[0xCD, 0x21]),
            "0x1000:0x0100: CD 21\n"
        );
    }

    #[test]
    fn fixed_format() {
        assert_eq!(
            render(TraceFormat::Fixed, 0x1000, 0x0100, &[0xCD, 0x21]),
            "1000:00000100  CD 21\n"
        );
    }

    #[test]
    fn stub_formats_fall_back() {
        let want = render(TraceFormat::Default, 0x072F, 0x0100, &[0x0F, 0xAF, 0xC1]);
        assert_eq!(render(TraceFormat::DosBox.effective(), 0x072F, 0x0100, &[0x0F, 0xAF, 0xC1]), want);
        assert_eq!(render(TraceFormat::Json.effective(), 0x072F, 0x0100, &[0x0F, 0xAF, 0xC1]), want);
    }

    #[test]
    fn empty_bytes_no_trailing_space() {
        assert_eq!(render(TraceFormat::Fixed, 0, 0, &[]), "0000:00000000  \n");
        assert_eq!(render(TraceFormat::Default, 0, 0, &[]), "0x0000:0x0000:\n");
    }
}
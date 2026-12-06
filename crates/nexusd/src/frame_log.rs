//! `nexusd run --frame-log FILE`: one line per touch report and per frame
//! sent, on the daemon's monotonic clock, for measuring on the real strip
//! what tests cannot: frames dropped during a swipe, and the time from a
//! touch to the frame that answers it. `scripts/frame-log-report.py` reads
//! it.
//!
//! The lines, tab-separated, times in milliseconds since the daemon
//! started:
//!
//! ```text
//! touch  <read at>  <1 down | 0 up>  <panel x>
//! frame  <drawn from>  <draw µs>  <send µs>  <1 animating | 0 still>
//! ```
//!
//! A touch is stamped when its report was read from the device; a frame
//! when the engine began drawing it, with how long drawing and sending
//! took. A frame with no device to send to has a send time of 0.

use std::fs::File;
use std::io::{self, LineWriter, Write};
use std::path::Path;
use std::time::Duration;

pub struct FrameLog {
    out: LineWriter<File>,
}

impl FrameLog {
    /// Creates (or empties) the file and writes its header.
    pub fn create(path: &Path) -> io::Result<Self> {
        let mut out = LineWriter::new(File::create(path)?);
        writeln!(
            out,
            "# nexusd frame log {}: touch <ms> <down> <x> | frame <ms> <draw_us> <send_us> <animating>",
            env!("CARGO_PKG_VERSION")
        )?;
        Ok(Self { out })
    }

    pub fn touch(&mut self, at: Duration, down: bool, x: f32) {
        let _ = writeln!(self.out, "touch\t{:.3}\t{}\t{x:.1}", ms(at), u8::from(down));
    }

    pub fn frame(&mut self, at: Duration, draw: Duration, send: Duration, animating: bool) {
        let _ = writeln!(
            self.out,
            "frame\t{:.3}\t{}\t{}\t{}",
            ms(at),
            draw.as_micros(),
            send.as_micros(),
            u8::from(animating)
        );
    }
}

fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1000.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_one_tab_separated_line_per_event() {
        let dir = std::env::temp_dir().join(format!("nexusd-frame-log-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("frames.log");
        {
            let mut log = FrameLog::create(&path).unwrap();
            log.touch(Duration::from_micros(1_500), true, 320.0);
            log.frame(
                Duration::from_micros(2_250),
                Duration::from_micros(40),
                Duration::from_micros(15_100),
                true,
            );
        }
        let text = std::fs::read_to_string(&path).unwrap();
        let lines: Vec<&str> = text.lines().collect();
        assert!(lines[0].starts_with("# nexusd frame log"));
        assert_eq!(lines[1], "touch\t1.500\t1\t320.0");
        assert_eq!(lines[2], "frame\t2.250\t40\t15100\t1");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

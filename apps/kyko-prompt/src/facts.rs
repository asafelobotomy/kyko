//! What the prompt shows that has to be looked up: the time, who and where, and the Node and
//! Rust versions in their projects.

use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

#[repr(C)]
struct Tm {
    sec: i32,
    min: i32,
    hour: i32,
    mday: i32,
    mon: i32,
    year: i32,
    wday: i32,
    yday: i32,
    isdst: i32,
    gmtoff: i64,
    zone: *const u8,
}

#[repr(C)]
#[derive(Default)]
struct Winsize {
    rows: u16,
    cols: u16,
    xpixel: u16,
    ypixel: u16,
}

unsafe extern "C" {
    fn localtime_r(t: *const i64, out: *mut Tm) -> *mut Tm;
    fn getuid() -> u32;
    fn ioctl(fd: i32, request: u64, ...) -> i32;
}

/// Linux's request for a terminal's size.
const TIOCGWINSZ: u64 = 0x5413;

/// How wide the terminal is, asked of it directly: a shell's `$COLUMNS` can be stale (bash
/// sets it only after the first command).
pub fn tty_columns() -> Option<u16> {
    use std::os::fd::AsRawFd;
    let tty = std::fs::File::open("/dev/tty").ok()?;
    let mut ws = Winsize::default();
    // SAFETY: `ws` is a valid winsize for TIOCGWINSZ to fill; the fd is open for the call.
    let r = unsafe { ioctl(tty.as_raw_fd(), TIOCGWINSZ, &mut ws as *mut Winsize) };
    (r == 0 && ws.cols > 0).then_some(ws.cols)
}

/// Hour and minute, local time.
pub fn local_time() -> Option<(u8, u8)> {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?
        .as_secs() as i64;
    let mut tm = Tm {
        sec: 0,
        min: 0,
        hour: 0,
        mday: 0,
        mon: 0,
        year: 0,
        wday: 0,
        yday: 0,
        isdst: 0,
        gmtoff: 0,
        zone: std::ptr::null(),
    };
    // SAFETY: both pointers are valid for the call; localtime_r only writes `tm`.
    let r = unsafe { localtime_r(&now, &mut tm) };
    (!r.is_null()).then_some((tm.hour as u8, tm.min as u8))
}

pub fn is_root() -> bool {
    // SAFETY: getuid has no preconditions.
    unsafe { getuid() == 0 }
}

pub fn host_name() -> String {
    std::fs::read_to_string("/proc/sys/kernel/hostname")
        .map(|h| h.trim().to_string())
        .unwrap_or_default()
}

/// The folder or one above it holds `file`.
pub fn in_project(cwd: &Path, file: &str) -> bool {
    cwd.ancestors().take(12).any(|d| d.join(file).is_file())
}

/// The first line `program args` prints, given at most 300 ms.
pub fn first_line(program: &str, args: &[&str]) -> Option<String> {
    let mut child = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let start = Instant::now();
    loop {
        match child.try_wait().ok()? {
            Some(s) if s.success() => break,
            Some(_) => return None,
            None if start.elapsed() > Duration::from_millis(300) => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
            None => std::thread::sleep(Duration::from_millis(2)),
        }
    }
    let mut text = String::new();
    std::io::Read::read_to_string(&mut child.stdout.take()?, &mut text).ok()?;
    text.lines().next().map(str::to_string)
}

/// `v22.3.0` → `22.3.0`.
pub fn node_version(line: &str) -> String {
    line.trim().trim_start_matches('v').to_string()
}

/// `rustc 1.90.0 (abc 2025-09-14)` → `1.90.0`.
pub fn rust_version(line: &str) -> String {
    line.split_whitespace().nth(1).unwrap_or("").to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_are_cut_out() {
        assert_eq!(node_version("v22.3.0\n"), "22.3.0");
        assert_eq!(
            rust_version("rustc 1.90.0 (1159e78c4 2025-09-14)"),
            "1.90.0"
        );
    }

    #[test]
    fn the_time_is_a_real_time() {
        let (h, m) = local_time().unwrap();
        assert!(h < 24 && m < 60);
    }
}

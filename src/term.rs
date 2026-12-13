//! Raw terminal mode through minimal FFI to the system libc (already linked
//! by `std`). `termios` is an opaque buffer that only travels between
//! `tcgetattr`, `cfmakeraw` and `tcsetattr`, so its layout, which differs
//! between Linux and FreeBSD, never matters.

use crate::game::Input;
use std::io::{self, Write};
use std::sync::OnceLock;
use std::time::Duration;

#[repr(C, align(8))]
#[derive(Clone, Copy)]
struct Termios([u8; 256]);

#[repr(C)]
struct PollFd {
    fd: i32,
    events: i16,
    revents: i16,
}

#[cfg(target_os = "linux")]
type Nfds = u64;
#[cfg(not(target_os = "linux"))]
type Nfds = u32;

extern "C" {
    fn tcgetattr(fd: i32, t: *mut Termios) -> i32;
    fn tcsetattr(fd: i32, action: i32, t: *const Termios) -> i32;
    fn cfmakeraw(t: *mut Termios);
    fn isatty(fd: i32) -> i32;
    fn poll(fds: *mut PollFd, n: Nfds, timeout_ms: i32) -> i32;
    fn read(fd: i32, buf: *mut std::ffi::c_void, n: usize) -> isize;
    pub(crate) fn ioctl(fd: i32, request: std::ffi::c_ulong, ...) -> i32;
}

#[repr(C)]
#[derive(Default)]
struct WinSize {
    rows: u16,
    cols: u16,
    xpixel: u16,
    ypixel: u16,
}

#[cfg(target_os = "linux")]
const TIOCGWINSZ: std::ffi::c_ulong = 0x5413;
#[cfg(not(target_os = "linux"))]
const TIOCGWINSZ: std::ffi::c_ulong = 0x4008_7468; // FreeBSD: _IOR('t', 104, struct winsize)

/// Terminal size as (columns, rows), if the terminal reports it.
pub fn size() -> Option<(u16, u16)> {
    let mut ws = WinSize::default();
    (unsafe { ioctl(1, TIOCGWINSZ, &mut ws as *mut WinSize) } == 0).then_some((ws.cols, ws.rows))
}

const TCSANOW: i32 = 0;
const POLLIN: i16 = 1;
const ENTER: &[u8] = b"\x1b[?1049h\x1b[?25l\x1b[2J";
const LEAVE: &[u8] = b"\x1b[0m\x1b[?25h\x1b[?1049l";

static ORIGINAL: OnceLock<Termios> = OnceLock::new();

pub fn is_tty() -> bool {
    unsafe { isatty(0) == 1 && isatty(1) == 1 }
}

/// Restores the terminal. The panic hook calls it too, because
/// `panic = "abort"` skips `Drop`.
fn restore() {
    if let Some(t) = ORIGINAL.get() {
        unsafe { tcsetattr(0, TCSANOW, t) };
    }
    let _ = io::stdout().write_all(LEAVE);
    let _ = io::stdout().flush();
}

pub struct RawMode;

impl RawMode {
    pub fn enter() -> io::Result<RawMode> {
        let mut t = Termios([0; 256]);
        if unsafe { tcgetattr(0, &mut t) } != 0 {
            return Err(io::Error::last_os_error());
        }
        let _ = ORIGINAL.set(t);
        unsafe { cfmakeraw(&mut t) };
        if unsafe { tcsetattr(0, TCSANOW, &t) } != 0 {
            return Err(io::Error::last_os_error());
        }
        let hook = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            restore();
            hook(info);
        }));
        io::stdout().write_all(ENTER)?;
        Ok(RawMode)
    }
}

impl Drop for RawMode {
    fn drop(&mut self) {
        restore();
    }
}

/// Waits up to `timeout` for keys and returns the actions read.
pub fn keys(timeout: Duration) -> io::Result<Vec<Input>> {
    let mut fd = PollFd {
        fd: 0,
        events: POLLIN,
        revents: 0,
    };
    let ms = timeout.as_millis().min(1000) as i32;
    match unsafe { poll(&mut fd, 1, ms) } {
        0 => return Ok(Vec::new()),
        n if n < 0 => {
            let e = io::Error::last_os_error();
            // SIGWINCH and friends interrupt poll: not an error.
            return if e.kind() == io::ErrorKind::Interrupted {
                Ok(Vec::new())
            } else {
                Err(e)
            };
        }
        _ => {}
    }
    let mut buf = [0u8; 64];
    let n = unsafe { read(0, buf.as_mut_ptr().cast(), buf.len()) };
    if n <= 0 {
        return Ok(vec![Input::Quit]); // EOF: the terminal went away
    }
    Ok(parse(&buf[..n as usize]))
}

fn parse(b: &[u8]) -> Vec<Input> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        let k = match b[i] {
            0x1b if b.get(i + 1) == Some(&b'[') && i + 2 < b.len() => {
                i += 2;
                match b[i] {
                    b'A' => Some(Input::Jump),
                    b'C' => Some(Input::Right),
                    b'D' => Some(Input::Left),
                    _ => None,
                }
            }
            0x1b | 3 | b'q' | b'Q' => Some(Input::Quit), // Esc, Ctrl-C, q
            b'a' | b'A' => Some(Input::Left),
            b'd' | b'D' => Some(Input::Right),
            b'w' | b'W' | b' ' => Some(Input::Jump),
            b'j' | b'J' => Some(Input::Fire),
            b'k' | b'K' => Some(Input::Ward),
            b'x' | b'X' => Some(Input::Dash),
            b'p' | b'P' => Some(Input::Pause),
            b'r' | b'R' => Some(Input::Restart),
            b'\r' | b'\n' => Some(Input::Start),
            d @ b'1'..=b'6' => Some(Input::Domain((d - b'1') as usize)),
            _ => None,
        };
        out.extend(k);
        i += 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_arrows_letters_and_quit() {
        let k = parse(b"\x1b[D\x1b[Cw \x1b");
        assert_eq!(
            k,
            [
                Input::Left,
                Input::Right,
                Input::Jump,
                Input::Jump,
                Input::Quit
            ]
        );
        assert_eq!(parse(&[3]), [Input::Quit]);
        assert_eq!(parse(b"\x1b[B"), []); // down: no action
        assert_eq!(parse(b"kX6"), [Input::Ward, Input::Dash, Input::Domain(5)]);
        assert_eq!(parse(b"\r"), [Input::Start]);
        assert_eq!(
            parse(b"j1p5"),
            [
                Input::Fire,
                Input::Domain(0),
                Input::Pause,
                Input::Domain(4)
            ]
        );
    }
}

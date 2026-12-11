//! Capsicum on FreeBSD: once the terminal and the sound device are open,
//! the game gives up every other way of touching the system.
//!
//! Each descriptor it keeps is limited to the operations it needs (and,
//! for `ioctl`, to the exact requests), then `cap_enter` puts the process
//! in capability mode: no file can be opened, no socket created, nothing
//! outside those descriptors reached. A bug in the game can then do no
//! more than draw wrong pixels or play wrong notes.
//!
//! | Descriptor | Rights | `ioctl` requests |
//! |---|---|---|
//! | 0, the terminal (keys) | read, poll, ioctl | get and set the terminal mode, window size |
//! | 1, the terminal (screen) | write, ioctl | get the terminal mode, window size |
//! | 2, errors | write | none |
//! | `/dev/dsp` | write, ioctl | format, channels, speed, fragments |
//!
//! Other systems have no Capsicum: there `enter` reports that and the game
//! runs as before.

use std::ffi::c_ulong;

/// `CAPRIGHT(idx, bit)` from `<sys/capsicum.h>`.
const fn right(idx: u64, bit: u64) -> u64 {
    1 << (57 + idx) | bit
}
pub const CAP_READ: u64 = right(0, 0x1);
pub const CAP_WRITE: u64 = right(0, 0x2);
pub const CAP_EVENT: u64 = right(1, 0x20);
pub const CAP_IOCTL: u64 = right(1, 0x80);

/// FreeBSD `struct termios` is 44 bytes: `_IOR('t', 19, …)`, `_IOW('t', 20, …)`.
pub const TIOCGETA: c_ulong = 0x402c_7413;
pub const TIOCSETA: c_ulong = 0x802c_7414;
pub const TIOCGWINSZ: c_ulong = 0x4008_7468;

/// `ECAPMODE`: what a refused system call returns in capability mode.
pub const ECAPMODE: i32 = 94;
/// `ENOTCAPABLE`: what a descriptor returns for an operation it lost.
pub const ENOTCAPABLE: i32 = 93;

/// Rights and `ioctl` requests for one descriptor.
pub struct Limit {
    pub fd: i32,
    pub rights: &'static [u64],
    pub ioctls: &'static [c_ulong],
}

pub const TERMINAL: [Limit; 3] = [
    Limit {
        fd: 0,
        rights: &[CAP_READ, CAP_EVENT, CAP_IOCTL],
        ioctls: &[TIOCGETA, TIOCSETA, TIOCGWINSZ],
    },
    Limit {
        fd: 1,
        rights: &[CAP_WRITE, CAP_IOCTL],
        ioctls: &[TIOCGETA, TIOCGWINSZ],
    },
    Limit {
        fd: 2,
        rights: &[CAP_WRITE],
        ioctls: &[],
    },
];

#[cfg(target_os = "freebsd")]
mod sys {
    use std::ffi::c_ulong;

    /// `struct cap_rights` for `CAP_RIGHTS_VERSION_00`: two words.
    #[repr(C)]
    pub struct Rights([u64; 2]);

    extern "C" {
        pub fn cap_enter() -> i32;
        pub fn cap_getmode(mode: *mut u32) -> i32;
        pub fn __cap_rights_init(version: i32, rights: *mut Rights, ...) -> *mut Rights;
        pub fn cap_rights_limit(fd: i32, rights: *const Rights) -> i32;
        pub fn cap_ioctls_limit(fd: i32, cmds: *const c_ulong, n: usize) -> i32;
    }

    pub fn limit(l: &super::Limit) -> bool {
        let mut r = Rights([0; 2]);
        let set = |r: &mut Rights, v: u64| unsafe {
            __cap_rights_init(0, r, v, 0u64);
        };
        // Build the set one right at a time: `__cap_rights_init` takes a
        // zero-terminated list, and each call adds to what is there.
        let mut all = Rights([0; 2]);
        for &v in l.rights {
            set(&mut r, v);
            all.0[0] |= r.0[0];
            all.0[1] |= r.0[1];
        }
        unsafe {
            cap_rights_limit(l.fd, &all) == 0
                && (l.ioctls.is_empty()
                    || cap_ioctls_limit(l.fd, l.ioctls.as_ptr(), l.ioctls.len()) == 0)
        }
    }
}

/// Limit one descriptor. Nothing happens off FreeBSD.
pub fn limit(l: &Limit) -> bool {
    #[cfg(target_os = "freebsd")]
    return sys::limit(l);
    #[cfg(not(target_os = "freebsd"))]
    {
        let _ = (l.fd, l.rights, l.ioctls);
        false
    }
}

/// Limit the terminal descriptors and enter capability mode. Descriptors
/// opened before (the sound device) keep their own limits.
pub fn enter() -> Result<(), &'static str> {
    #[cfg(target_os = "freebsd")]
    {
        for l in &TERMINAL {
            limit(l); // a closed descriptor has nothing to limit
        }
        let mut mode = 0;
        if unsafe { sys::cap_enter() } != 0
            || unsafe { sys::cap_getmode(&mut mode) } != 0
            || mode != 1
        {
            return Err("this kernel has no capability mode");
        }
        Ok(())
    }
    #[cfg(not(target_os = "freebsd"))]
    {
        let _ = &TERMINAL; // the same table, unused off FreeBSD
        Err("Capsicum is FreeBSD only")
    }
}

/// `--sandbox-check`: enter capability mode and show that it holds.
pub fn check() -> Result<String, String> {
    if let Err(why) = enter() {
        return Ok(format!("capability mode: off ({why})"));
    }
    let open = std::fs::File::open("/etc/passwd");
    let refused = |r: &std::io::Result<std::fs::File>, code| {
        r.as_ref().err().and_then(|e| e.raw_os_error()) == Some(code)
    };
    if !refused(&open, ECAPMODE) {
        return Err(format!(
            "capability mode: on, but opening /etc/passwd gave {open:?}"
        ));
    }
    // FIONREAD (`_IOR('f', 127, int)`) is not in the list for descriptor 1.
    let mut n = 0i32;
    let r = unsafe { crate::term::ioctl(1, 0x4004_667f, &mut n as *mut i32) };
    let errno = std::io::Error::last_os_error().raw_os_error();
    if r == 0 || errno != Some(ENOTCAPABLE) {
        return Err(format!(
            "capability mode: on, but an ioctl outside the list gave {r} ({errno:?})"
        ));
    }
    Ok("capability mode: on\n\
        opening /etc/passwd: refused (ECAPMODE)\n\
        ioctl outside the list: refused (ENOTCAPABLE)"
        .to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The values of `<sys/capsicum.h>` and `<sys/ttycom.h>`, by hand.
    #[test]
    fn rights_and_requests_match_the_headers() {
        assert_eq!(CAP_READ, 0x0200_0000_0000_0001);
        assert_eq!(CAP_WRITE, 0x0200_0000_0000_0002);
        assert_eq!(CAP_EVENT, 0x0400_0000_0000_0020);
        assert_eq!(CAP_IOCTL, 0x0400_0000_0000_0080);
        let ior = |group: u8, n: c_ulong, size: c_ulong| {
            0x4000_0000 | size << 16 | (group as c_ulong) << 8 | n
        };
        assert_eq!(TIOCGETA, ior(b't', 19, 44));
        assert_eq!(
            TIOCSETA,
            0x8000_0000 | 44 << 16 | (b't' as c_ulong) << 8 | 20
        );
        assert_eq!(TIOCGWINSZ, ior(b't', 104, 8));
    }

    /// The terminal keeps exactly what the game uses: keys need read and
    /// poll, the screen only write; neither may set the window size.
    #[test]
    fn the_terminal_keeps_only_what_it_needs() {
        let [keys, screen, errors] = &TERMINAL;
        assert_eq!((keys.fd, screen.fd, errors.fd), (0, 1, 2));
        assert!(!screen.rights.contains(&CAP_READ) && !errors.rights.contains(&CAP_IOCTL));
        assert!(keys.rights.contains(&CAP_EVENT));
        assert!(TERMINAL.iter().all(|l| !l.ioctls.contains(&0x8008_7467))); // TIOCSWINSZ
    }
}

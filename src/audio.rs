//! Live sound through OSS, the sound interface of FreeBSD (`/dev/dsp`).
//!
//! The device is opened by the caller, so that it is open before the game
//! enters capability mode on FreeBSD (`sandbox`), and limited to writing
//! and its four `ioctl` requests. Everything else happens in its own
//! thread: configuring the device and writing to it. The game only stores the number
//! of the song it wants in an atomic, so it never waits for audio. If the
//! device is missing, busy or refuses 8-bit mono at 22 050 Hz, the thread
//! ends and the game goes on in silence.
//!
//! Systems without OSS (Linux) can still play the sound: with
//! `--sound-to=FIFO` the same samples go, raw, into a named pipe that a
//! player such as `aplay` reads (`Audio::start_raw`). The pipe is kept
//! small, so the sound stays at most a fifth of a second behind.

use crate::music::{Player, EFFECTS, RATE, SONGS};
use crate::term::ioctl;
use std::ffi::c_ulong;
use std::io::Write;
use std::os::fd::AsRawFd;
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;

pub const DEVICE: &str = "/dev/dsp";

/// `_IOWR('P', n, int)` from `<sys/soundcard.h>`. Linux encodes it the
/// same way for a 4-byte argument, so OSS emulation there works too.
const fn iowr(n: c_ulong) -> c_ulong {
    0xC000_0000 | 4 << 16 | (b'P' as c_ulong) << 8 | n
}
const SNDCTL_DSP_SPEED: c_ulong = iowr(2);
const SNDCTL_DSP_SETFMT: c_ulong = iowr(5);
const SNDCTL_DSP_CHANNELS: c_ulong = iowr(6);
const SNDCTL_DSP_SETFRAGMENT: c_ulong = iowr(10);
/// The only requests the device accepts once the game is sandboxed.
const IOCTLS: [c_ulong; 4] = [
    SNDCTL_DSP_SPEED,
    SNDCTL_DSP_SETFMT,
    SNDCTL_DSP_CHANNELS,
    SNDCTL_DSP_SETFRAGMENT,
];
const AFMT_U8: i32 = 0x08;
/// Four fragments of 2^10 bytes: at most 186 ms of sound waiting in the
/// device, so a new domain changes the song quickly.
const FRAGMENTS: i32 = 4 << 16 | 10;
/// Samples written per call: 23 ms.
const CHUNK: usize = 512;
const QUIET: usize = usize::MAX;
/// The music plays at half its volume under the effects (about -6 dB),
/// so that the effects stand out. The songs themselves, and what
/// `--render-music` writes, are not changed.
const MUSIC_LEVEL: i32 = 4;

/// Bring samples closer to silence (128): `MUSIC_LEVEL` eighths.
fn soften(buf: &mut [u8]) {
    for s in buf {
        *s = (128 + (*s as i32 - 128) * MUSIC_LEVEL / 8) as u8;
    }
}

/// Sound on unless told otherwise, except over SSH: the sound would come
/// out of the server, not out of the player's computer.
pub fn wanted(flag: Option<bool>, ssh: bool) -> bool {
    flag.unwrap_or(!ssh)
}

pub fn over_ssh() -> bool {
    std::env::var_os("SSH_CONNECTION").is_some() || std::env::var_os("SSH_TTY").is_some()
}

extern "C" {
    fn fcntl(fd: i32, cmd: i32, ...) -> i32;
}
const F_GETFL: i32 = 3;
const F_SETFL: i32 = 4;
#[cfg(target_os = "linux")]
const O_NONBLOCK: i32 = 0o4000;
#[cfg(not(target_os = "linux"))]
const O_NONBLOCK: i32 = 4; // FreeBSD and the other BSDs
/// Linux: shrink a pipe to one page, 4096 samples or 186 ms of sound.
#[cfg(target_os = "linux")]
const F_SETPIPE_SZ: i32 = 1031;

/// How long `start_raw` waits for a player: 20 tries, 50 ms apart (1 s).
const FIFO_TRIES: u32 = 20;
const FIFO_WAIT_MS: u64 = 50;

fn is_fifo(path: &str) -> bool {
    use std::os::unix::fs::FileTypeExt;
    std::fs::metadata(path).is_ok_and(|m| m.file_type().is_fifo())
}

/// Open the named pipe `path` for writing, if it is one and a player
/// already reads it. Never waits: with no reader it gives up at once.
fn open_fifo(path: &str) -> Option<std::fs::File> {
    use std::os::unix::fs::OpenOptionsExt;
    if !is_fifo(path) {
        return None; // never fill a regular file with endless sound
    }
    let f = std::fs::OpenOptions::new()
        .write(true)
        .custom_flags(O_NONBLOCK)
        .open(path)
        .ok()?;
    let fd = f.as_raw_fd();
    unsafe {
        // writes block from now on: the reader paces the sound thread
        let flags = fcntl(fd, F_GETFL);
        if flags == -1 || fcntl(fd, F_SETFL, flags & !O_NONBLOCK) == -1 {
            return None;
        }
        #[cfg(target_os = "linux")]
        fcntl(fd, F_SETPIPE_SZ, 4096); // a wish: the default is 64 KiB, 3 s
    }
    Some(f)
}

pub struct Audio {
    want: Arc<AtomicUsize>,
    effects: Arc<AtomicU32>,
    #[allow(dead_code)] // joined only by the tests
    thread: JoinHandle<()>,
}

impl Audio {
    pub fn start(device: &str) -> Audio {
        let dsp = std::fs::OpenOptions::new().write(true).open(device).ok();
        if let Some(d) = &dsp {
            crate::sandbox::limit(&crate::sandbox::Limit {
                fd: d.as_raw_fd(),
                rights: &[crate::sandbox::CAP_WRITE, crate::sandbox::CAP_IOCTL],
                ioctls: &IOCTLS,
            });
        }
        Self::spawn(dsp, true)
    }

    /// Raw samples (8-bit unsigned, mono, 22 050 Hz) into the named pipe
    /// `path`, for a player that reads it, such as
    /// `aplay -t raw -f U8 -r 22050 -c 1 PATH`.
    pub fn start_raw(path: &str) -> Audio {
        // The player is often started just before the game, in the same
        // command line, and may not be reading yet: wait for it a little.
        // This happens before the sandbox, which forbids opening anything.
        let mut pipe = open_fifo(path);
        for _ in 0..FIFO_TRIES {
            if pipe.is_some() || !is_fifo(path) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(FIFO_WAIT_MS));
            pipe = open_fifo(path);
        }
        if let Some(p) = &pipe {
            crate::sandbox::limit(&crate::sandbox::Limit {
                fd: p.as_raw_fd(),
                rights: &[crate::sandbox::CAP_WRITE],
                ioctls: &[],
            });
        }
        Self::spawn(pipe, false)
    }

    fn spawn(out: Option<std::fs::File>, oss: bool) -> Audio {
        let want = Arc::new(AtomicUsize::new(QUIET));
        let effects = Arc::new(AtomicU32::new(0));
        let (w, e) = (Arc::clone(&want), Arc::clone(&effects));
        let thread = std::thread::spawn(move || {
            if let Some(d) = out {
                run(d, oss, &w, &e)
            }
        });
        Audio {
            want,
            effects,
            thread,
        }
    }

    /// Start the effects whose bits are set (`EFFECTS[bit]`). Never blocks.
    pub fn effects(&self, bits: u32) {
        if bits != 0 {
            self.effects.fetch_or(bits, Ordering::Relaxed);
        }
    }

    /// Play `SONGS[i]`; a new song starts from the beginning. Never blocks.
    pub fn play(&self, i: usize) {
        self.want.store(i, Ordering::Relaxed);
    }
}

/// Ask the device for `want`; true if it agreed (the speed may be off by 1 %).
fn set(fd: i32, request: c_ulong, want: i32) -> bool {
    let mut v = want;
    let ok = unsafe { ioctl(fd, request, &mut v as *mut i32) } == 0;
    ok && if request == SNDCTL_DSP_SPEED {
        (v - want).abs() * 100 <= want
    } else {
        v == want
    }
}

/// The effect to start for these bits: the highest one wins.
fn newest(bits: u32) -> Option<usize> {
    (bits != 0).then(|| 31 - bits.leading_zeros() as usize)
}

/// `oss`: configure an OSS device first; a pipe takes the samples as they are.
fn run(mut dsp: std::fs::File, oss: bool, want: &AtomicUsize, effects: &AtomicU32) {
    let fd = dsp.as_raw_fd();
    if oss {
        set(fd, SNDCTL_DSP_SETFRAGMENT, FRAGMENTS); // a wish, not a requirement
        if !(set(fd, SNDCTL_DSP_SETFMT, AFMT_U8)
            && set(fd, SNDCTL_DSP_CHANNELS, 1)
            && set(fd, SNDCTL_DSP_SPEED, RATE as i32))
        {
            return; // not a sound device, or not one we can use
        }
    }
    let (mut now, mut player) = (QUIET, None);
    let mut effect: Option<Player> = None;
    let mut buf = [0u8; CHUNK];
    loop {
        let w = want.load(Ordering::Relaxed);
        if w != now {
            now = w;
            player = SONGS.get(w).map(|&s| Player::new(s));
        }
        match &mut player {
            Some(p) => {
                p.fill(&mut buf);
                soften(&mut buf);
            }
            None => buf.fill(128),
        }
        if let Some(i) = newest(effects.swap(0, Ordering::Relaxed)) {
            effect = EFFECTS.get(i).map(|&e| Player::new(e));
        }
        if let Some(e) = &mut effect {
            e.mix_into(&mut buf);
            if e.finished() {
                effect = None;
            }
        }
        // Blocks until the device has room: this is what paces the thread.
        if dsp.write_all(&buf).is_err() {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ioctl_numbers_match_soundcard_h() {
        assert_eq!(SNDCTL_DSP_SPEED, 0xC004_5002);
        assert_eq!(SNDCTL_DSP_SETFMT, 0xC004_5005);
        assert_eq!(SNDCTL_DSP_CHANNELS, 0xC004_5006);
        assert_eq!(SNDCTL_DSP_SETFRAGMENT, 0xC004_500A);
    }

    #[test]
    fn the_music_steps_back_for_the_effects() {
        let mut b = [128, 255, 0, 200, 56];
        soften(&mut b);
        assert_eq!(b, [128, 191, 64, 164, 92]);
    }

    #[test]
    fn the_newest_effect_wins() {
        assert_eq!(newest(0), None);
        assert_eq!(newest(0b1), Some(0));
        assert_eq!(newest(0b100_0101), Some(6));
    }

    #[test]
    fn muted_over_ssh_unless_asked() {
        assert!(wanted(None, false));
        assert!(!wanted(None, true));
        assert!(wanted(Some(true), true)); // --sound
        assert!(!wanted(Some(false), false)); // --mute
    }

    #[test]
    fn no_device_means_silence_not_a_hang() {
        let a = Audio::start("/nonexistent/dsp");
        a.play(0);
        a.thread.join().unwrap();
    }

    #[test]
    fn never_writes_to_something_that_is_not_a_sound_device() {
        let path = std::env::temp_dir().join(format!("wq-not-a-dsp-{}", std::process::id()));
        std::fs::write(&path, b"").unwrap();
        let a = Audio::start(path.to_str().unwrap());
        a.play(0);
        a.thread.join().unwrap(); // the ioctls fail: the thread gives up
        assert_eq!(std::fs::metadata(&path).unwrap().len(), 0);
        std::fs::remove_file(&path).unwrap();
    }

    fn mkfifo(name: &str) -> String {
        let path = std::env::temp_dir().join(format!("wq-{name}-{}", std::process::id()));
        let path = path.to_str().unwrap().to_owned();
        let _ = std::fs::remove_file(&path);
        let ok = std::process::Command::new("mkfifo")
            .arg(&path)
            .status()
            .unwrap()
            .success();
        assert!(ok, "mkfifo {path}");
        path
    }

    #[test]
    fn a_pipe_without_a_reader_means_silence_not_a_hang() {
        let path = mkfifo("noreader");
        let a = Audio::start_raw(&path);
        a.play(0);
        a.thread.join().unwrap(); // the open fails at once: no reader
        std::fs::remove_file(&path).unwrap();
    }

    #[test]
    fn never_streams_into_a_regular_file() {
        let path = std::env::temp_dir().join(format!("wq-plain-{}", std::process::id()));
        std::fs::write(&path, b"").unwrap();
        let a = Audio::start_raw(path.to_str().unwrap());
        a.play(0);
        a.thread.join().unwrap();
        assert_eq!(std::fs::metadata(&path).unwrap().len(), 0);
        std::fs::remove_file(&path).unwrap();
    }

    #[test]
    fn a_player_that_starts_late_is_waited_for() {
        use std::io::Read;
        use std::os::unix::fs::OpenOptionsExt;
        let path = mkfifo("late");
        let p = path.clone();
        // the player opens the pipe 300 ms after the game asks for it
        let reader = std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(300));
            let mut r = std::fs::OpenOptions::new()
                .read(true)
                .custom_flags(O_NONBLOCK)
                .open(&p)
                .unwrap();
            let (mut got, mut buf) = (0, [0u8; 4096]);
            let until = std::time::Instant::now() + std::time::Duration::from_secs(5);
            while got < 4000 && std::time::Instant::now() < until {
                match r.read(&mut buf) {
                    Ok(n) => got += n,
                    Err(_) => std::thread::sleep(std::time::Duration::from_millis(5)),
                }
            }
            got
        });
        let a = Audio::start_raw(&path);
        a.play(0);
        assert!(
            reader.join().unwrap() >= 4000,
            "the late player hears the theme"
        );
        a.thread.join().unwrap(); // the reader is gone: the thread ends
        std::fs::remove_file(&path).unwrap();
    }

    #[test]
    fn the_song_flows_into_a_pipe() {
        use std::io::Read;
        use std::os::unix::fs::OpenOptionsExt;
        let path = mkfifo("reader");
        // the reader comes first, as aplay does
        let mut r = std::fs::OpenOptions::new()
            .read(true)
            .custom_flags(O_NONBLOCK)
            .open(&path)
            .unwrap();
        let a = Audio::start_raw(&path);
        a.play(0);
        let (mut got, mut buf) = (Vec::new(), [0u8; 4096]);
        let until = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while got.len() < 8000 && std::time::Instant::now() < until {
            match r.read(&mut buf) {
                Ok(n) => got.extend_from_slice(&buf[..n]),
                Err(_) => std::thread::sleep(std::time::Duration::from_millis(5)),
            }
        }
        assert!(got.len() >= 8000, "only {} samples", got.len());
        assert!(got.iter().any(|&s| s != 128), "the theme, not silence");
        drop(r); // the player stops: the next write fails and the thread ends
        a.thread.join().unwrap();
        std::fs::remove_file(&path).unwrap();
    }
}

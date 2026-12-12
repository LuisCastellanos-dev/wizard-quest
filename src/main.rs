//! The Wizard of Tampico: five domains played in a text terminal.

// Sprite grids keep one row per line, the way they are drawn.
#[rustfmt::skip]
mod art;
mod assets;
mod audio;
mod boss;
mod game;
mod level;
mod music;
mod render;
mod sandbox;
mod sprites;
mod term;

// Beastie sprites stay outside the public tree until the copyright holder
// grants permission. They only build with `cargo build --features beastie`.
#[cfg(feature = "beastie")]
#[rustfmt::skip]
#[path = "../assets/beastie/beastie.rs"]
mod beastie;

use art::*;
use game::{wave, Input, Status, World, ASUB, DOOR, VIEW_H, VIEW_W};
use level::DOMAINS;
use render::{Frame, Mode};
use std::io::{self, Write};
use std::time::{Duration, Instant};

const TICK: Duration = Duration::from_millis(33); // ~30 ticks/s

/// Draw order: background, stars, domain extras, platforms, cauldrons and
/// door, enemies, fireballs, Wizard, companion.
fn scene(w: &World) -> Frame {
    if w.status == Status::Won {
        return epilogue(w);
    }
    if w.status == Status::Title {
        return title(w.t);
    }
    let dom = w.domain();
    let t = w.t;
    let mut f = Frame::new(VIEW_W as usize, VIEW_H as usize, 0);
    backdrop(&mut f, w, dom.art, &w.sky);
    if dom.screen == level::Screen::Vestibule {
        saucer(&mut f, t);
    }
    platforms(&mut f, dom, w.boss.as_ref());
    for (i, &(x, y)) in dom.cauldrons.iter().enumerate() {
        if !w.taken[i] {
            f.blit(&CAULDRON, x, y, false);
        }
    }
    if let Some(b) = &w.boss {
        proprietor(&mut f, b, t);
    } else {
        f.blit(&DOOR_ART, DOOR.0, DOOR.1, false);
    }
    for e in w.enemies.iter().filter(|e| e.hp > 0) {
        let flip = e.dir < 0;
        match e.kind {
            game::Kind::Goblin => f.blit(&GOBLIN, e.x(), e.y, flip),
            game::Kind::Orc => f.blit(&ORC, e.x(), e.y, flip),
        }
    }
    if dom.screen == level::Screen::Vestibule {
        // he blinks now and then
        let sprite = if t % 60 < 4 { &VISITOR_1 } else { &VISITOR_0 };
        // he turns to face the Wizard
        let (x, y) = VISITOR;
        f.blit(sprite, x, y, w.player.pos().0 > x);
    }
    for b in w.fireballs.iter().filter(|b| b.ttl > 0) {
        fireball(&mut f, b, t);
    }
    if let Some(b) = &w.boss {
        let bolt = if b.phase == 3 { &PANIC_BOLT } else { &HEX_BOLT };
        for s in b.shots.iter().filter(|s| s.ttl > 0) {
            f.blit(bolt, s.x, s.y, false);
        }
    }
    let (x, y) = w.player.pos();
    if w.player_visible() {
        let sprite = [&WIZARD_IDLE, &WIZARD_STRIDE][w.player.pose];
        f.blit(sprite, x, y, w.player.facing_left);
    }
    if w.ward > 0 {
        f.blit(&WARD, x + 2, y + 4, false);
        for j in (0..16).step_by(3) {
            f.rect(x, y + j, 1, 1, 3);
            f.rect(x + 11, y + j, 1, 1, 3);
        }
    }
    f
}

/// The arena: glitches, the warning lane, the locks, the shield and The
/// Proprietor in the form of his phase, with his health in the corner.
fn proprietor(f: &mut Frame, b: &boss::Boss, t: u32) {
    use boss::{AT, LOCKS, SIZE};
    if b.phase == 3 {
        // Kernel Panic: gray fragments of the screen drift across the sky.
        for i in 0..7 {
            let x = ((t / 3 + i * 19) % 78) as i32;
            f.rect(x, 3 + (i * 7 % 19) as i32, 2, 1, 14);
        }
    }
    if b.warning() {
        // Marks the lane of the coming shot; harmless.
        let c = if b.phase == 3 { 12 } else { 7 };
        for x in (0..AT.0).step_by(4) {
            f.rect(x, b.lane() + 1, 1, 1, c);
        }
    }
    for (i, &(x, y)) in LOCKS.iter().enumerate() {
        f.blit(if b.locks[i] { &LOCK } else { &LOCK_BROKEN }, x, y, false);
        if b.lock_fx[i] > 0 {
            f.blit(&SHATTER, x, y - 3, false);
        }
    }
    if b.shielded() {
        for y in (AT.1 + 1..40).step_by(3) {
            f.rect(AT.0 - 1, y, 1, 1, 10);
            f.rect(78, y, 1, 1, 10);
        }
        for x in (AT.0..78).step_by(2) {
            f.rect(x, AT.1 - 1, 1, 1, 7);
        }
    }
    let form = match (b.phase, b.warning()) {
        (1, false) => &PROPRIETOR,
        (1, true) => &PROPRIETOR_CAST,
        (2, false) => &LOCKIN,
        (2, true) => &LOCKIN_CAST,
        (_, false) => &PANIC,
        (_, true) => &PANIC_CAST,
    };
    f.blit(form, AT.0, AT.1, false);
    if b.shielded() && b.shield_fx > 0 {
        f.rect(AT.0 - 1, AT.1 - 1, SIZE.0 + 2, 1, 15);
        f.rect(AT.0 - 1, AT.1, 1, SIZE.1, 15);
        f.rect(AT.0 + SIZE.0, AT.1, 1, SIZE.1, 15);
    }
    for i in 0..boss::HP as i32 {
        let c = if i < b.hp as i32 { 11 } else { 14 };
        f.rect(1 + i * 3, 1, 2, 2, c);
    }
    if b.shielded() {
        f.rect(1, 4, 9, 1, 10);
    }
}

/// Everything that is scenery: background, stars and the domain's living
/// world. `d` is the background (`Domain::art`). Shared by play and the
/// epilogue.
fn backdrop(f: &mut Frame, w: &World, d: usize, sky: &[game::Star]) {
    let t = w.t;
    f.blit(&BACKGROUNDS[d], 0, 0, false);

    // Stars only on bare night sky (index 0). None in the cave; frozen gray
    // over Ring Zero until the daemon is free.
    if d != 2 {
        for s in sky {
            if f.get(s.x, s.y) == Some(0) {
                let phase = t.wrapping_add(s.phase) % s.period;
                let c = if (d == 4 || d == 5) && w.status != Status::Won {
                    14
                } else if phase < 2 {
                    15
                } else if phase < 6 {
                    9
                } else {
                    14
                };
                f.rect(s.x, s.y, 1, 1, c);
            }
        }
    }

    match d {
        0 => {
            for i in 0..8 {
                f.rect(
                    ((t / 3 + i * 11) % 80) as i32,
                    27 + (i % 5) as i32 * 3,
                    3,
                    1,
                    3,
                );
            }
            let bat = if (t / 4).is_multiple_of(2) {
                &BAT_0
            } else {
                &BAT_1
            };
            f.blit(bat, (t % 88) as i32 - 7, 5 + wave(t, 2, 0, 3), false);
            f.blit(&CROC, 29 + wave(t, 4, 0, 5), 39 + wave(t, 5, 0, 1), false);
        }
        1 => {
            let a = &w.ambient;
            let gull = if a.flap > 0 && (t / 3).is_multiple_of(2) {
                &GULL_0
            } else {
                &GULL_1
            };
            f.blit(
                gull,
                a.gull_x.div_euclid(ASUB),
                a.gull_y.div_euclid(ASUB),
                true,
            );
            let raccoon = match (a.rac_pause > 0, t / 6 % 2) {
                (true, _) => &RACCOON_SIT,
                (false, 0) => &RACCOON_0,
                _ => &RACCOON_1,
            };
            f.blit(raccoon, a.rac_x.div_euclid(ASUB), 32, a.rac_dir > 0);
            let crab = if a.crab_pause > 0 || (t / 4).is_multiple_of(2) {
                &CRAB_0
            } else {
                &CRAB_1
            };
            f.blit(crab, a.crab_x.div_euclid(ASUB), 36, false);
        }
        2 => {
            let bat = if (t / 4).is_multiple_of(2) {
                &BAT_0
            } else {
                &BAT_1
            };
            f.blit(bat, (t % 70) as i32, 10 + wave(t, 2, 0, 3), false);
        }
        5 => {
            // the lamps of the deck shine on the Pánuco; the ripples move
            for x in (3..VIEW_W).step_by(10) {
                for y in 31..VIEW_H {
                    if (y as u32 * 5 + x as u32 + t / 3).is_multiple_of(2) {
                        let c = if y < 36 { 12 } else { 7 };
                        f.rect(x + (y / 3 + (t / 6) as i32) % 2, y, 1, 1, c);
                    }
                }
            }
        }
        _ => {}
    }
}

/// Platforms: wood by the water and on the bridge, stone elsewhere, with a
/// one-pixel highlight on top. In the arena the highlight of the floating
/// ones turns orange before Vendor Lock-In switches them off, and while
/// they are off only a dotted outline is left.
fn platforms(f: &mut Frame, dom: &level::Domain, boss: Option<&boss::Boss>) {
    let (body, top) = if dom.art == 0 || dom.art == 3 {
        (6, 7)
    } else {
        (14, 9)
    };
    let off = boss.is_some_and(|b| b.platforms_off > 0);
    let warn = boss.is_some_and(|b| b.phase == 2 && b.warning());
    for (x, y) in dom.surfaces() {
        let floating = y < 40;
        if floating && off {
            for i in (0..8).step_by(2) {
                f.rect(x + i, y, 1, 1, 13);
            }
            continue;
        }
        f.rect(x, y, 8, 4, body);
        f.rect(x, y, 8, 1, if floating && warn { 12 } else { top });
    }
}

/// Epilogue: back at Laguna del Carpintero. The stars twinkle again, the
/// crocodile drifts, two bats cross, two raccoons race along the boardwalk
/// hopping the gaps, and the freed companion floats beside the Wizard.
fn epilogue(w: &World) -> Frame {
    let t = w.t;
    let mut f = Frame::new(VIEW_W as usize, VIEW_H as usize, 0);
    backdrop(&mut f, w, 0, &game::stars(0));
    platforms(&mut f, &DOMAINS[0], None);
    let bat = if (t / 3).is_multiple_of(2) {
        &BAT_1
    } else {
        &BAT_0
    };
    f.blit(bat, 87 - (t % 100) as i32, 12 + wave(t, 3, 9, 4), true);
    for (offset, speed) in RACCOON_RUNS {
        let (x, y) = raccoon_run(t, offset, speed);
        let legs = if (t / 2 + offset).is_multiple_of(2) {
            &RACCOON_0
        } else {
            &RACCOON_1
        };
        f.blit(legs, x, y, true);
    }
    let (x, y) = EPILOGUE_WIZARD;
    f.blit(&WIZARD_IDLE, x, y, false);
    companion(&mut f, x, y + wave(t, 3, 0, 2));
    f
}

/// Where the visitor of Ring Zero stands: on the floor, before the door.
const VISITOR: (i32, i32) = (56, 20);
/// How close the Wizard must come for the visitor to speak.
const VISITOR_REACH: i32 = 18;

/// The visitor's saucer flies across the sky of the vestibule, left to
/// right, bobbing, and comes around again.
fn saucer(f: &mut Frame, t: u32) {
    let x = (t % 130) as i32 - 22;
    let y = 4 + wave(t, 5, 0, 3);
    let sprite = if (t / 3).is_multiple_of(2) {
        &SAUCER_0
    } else {
        &SAUCER_1
    };
    f.blit(sprite, x, y, false);
}

/// Is the Wizard close enough to the visitor to hear him?
fn near_visitor(w: &World) -> bool {
    w.domain().screen == level::Screen::Vestibule
        && (w.player.pos().0 - VISITOR.0).abs() <= VISITOR_REACH
}

/// The title screen: the name on a band of night sky over the Laguna, the
/// Wizard at his starting place, raccoons running along the boardwalk and
/// one sitting on a platform.
fn title(t: u32) -> Frame {
    let w = World::new(0);
    let mut f = Frame::new(VIEW_W as usize, VIEW_H as usize, 0);
    backdrop(&mut f, &w, 0, &game::stars(0));
    platforms(&mut f, &DOMAINS[0], None);
    f.rect(0, 0, VIEW_W, TITLE_BAND, 0);
    f.rect(0, TITLE_BAND, VIEW_W, 1, 2);
    for s in game::stars(0).iter().filter(|s| s.y < TITLE_BAND) {
        let c = if (t.wrapping_add(s.phase) % s.period) < 2 {
            9
        } else {
            14
        };
        f.rect(s.x, s.y, 1, 1, c);
    }
    lettering(&mut f, "THE WIZARD", 2, 10);
    lettering(&mut f, "OF TAMPICO", 11, 12);
    f.blit(&RACCOON_SIT, 52, 20, false);
    for (offset, speed) in TITLE_RACCOONS {
        let (x, y) = raccoon_run(t, offset, speed);
        let legs = if (t / 2 + offset).is_multiple_of(2) {
            &RACCOON_0
        } else {
            &RACCOON_1
        };
        f.blit(legs, x, y, true);
    }
    f.blit(&WIZARD_IDLE, 34, 24, false);
    f
}

/// Height of the night band behind the name.
const TITLE_BAND: i32 = 21;
/// Raccoons of the title screen: (start offset, speed in half pixels per tick).
const TITLE_RACCOONS: [(u32, u32); 2] = [(10, 2), (60, 3)];

/// The letters of the title, 5×7 pixels, one byte per row (bit 4 = left).
const GLYPHS: [(u8, [u8; 7]); 14] = [
    (b'T', [0x1F, 0x04, 0x04, 0x04, 0x04, 0x04, 0x04]),
    (b'H', [0x11, 0x11, 0x11, 0x1F, 0x11, 0x11, 0x11]),
    (b'E', [0x1F, 0x10, 0x10, 0x1E, 0x10, 0x10, 0x1F]),
    (b'W', [0x11, 0x11, 0x11, 0x15, 0x15, 0x1B, 0x11]),
    (b'I', [0x1F, 0x04, 0x04, 0x04, 0x04, 0x04, 0x1F]),
    (b'Z', [0x1F, 0x01, 0x02, 0x04, 0x08, 0x10, 0x1F]),
    (b'A', [0x0E, 0x11, 0x11, 0x1F, 0x11, 0x11, 0x11]),
    (b'R', [0x1E, 0x11, 0x11, 0x1E, 0x14, 0x12, 0x11]),
    (b'D', [0x1E, 0x11, 0x11, 0x11, 0x11, 0x11, 0x1E]),
    (b'O', [0x0E, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0E]),
    (b'F', [0x1F, 0x10, 0x10, 0x1E, 0x10, 0x10, 0x10]),
    (b'M', [0x11, 0x1B, 0x15, 0x15, 0x11, 0x11, 0x11]),
    (b'P', [0x1E, 0x11, 0x11, 0x1E, 0x10, 0x10, 0x10]),
    (b'C', [0x0E, 0x11, 0x10, 0x10, 0x10, 0x11, 0x0E]),
];

/// A line of the title, centered, in color `c` with a navy shadow one
/// pixel down and right. Letters without a glyph are left blank.
fn lettering(f: &mut Frame, text: &str, y: i32, c: u8) {
    let x0 = (VIEW_W - text.len() as i32 * 6 + 1) / 2;
    for (shift, color) in [(1, 1), (0, c)] {
        for (k, ch) in text.bytes().enumerate() {
            let Some((_, rows)) = GLYPHS.iter().find(|(g, _)| *g == ch) else {
                continue;
            };
            for (gy, row) in rows.iter().enumerate() {
                for gx in 0..5 {
                    if row >> (4 - gx) & 1 == 1 {
                        let x = x0 + k as i32 * 6 + gx + shift;
                        f.rect(x, y + gy as i32 + shift, 1, 1, color);
                    }
                }
            }
        }
    }
}

/// Raccoons of the epilogue: (start offset, speed in half pixels per tick).
const RACCOON_RUNS: [(u32, u32); 2] = [(0, 2), (37, 3)];
/// Where the Wizard stands in the epilogue: the middle boardwalk.
const EPILOGUE_WIZARD: (i32, i32) = (36, 24);

/// A raccoon runs left to right across the Laguna and wraps around. Over a
/// gap in the boardwalk it hops: up to 5 px at the middle of the gap.
fn raccoon_run(t: u32, offset: u32, speed: u32) -> (i32, i32) {
    let x = ((t * speed / 2 + offset) % 110) as i32 - 14;
    let center = x + 6;
    let gap = (0..VIEW_W / 8)
        .filter(|&c| !DOMAINS[0].is_surface(c, 10))
        .map(|c| (center - (c * 8 + 4)).abs())
        .min()
        .unwrap_or(i32::MAX);
    let hop = if gap < 10 {
        (100 - gap * gap) * 5 / 100
    } else {
        0
    };
    (x, 32 - hop)
}

/// Trail behind a fireball: (pixels behind the ball, row 0-2, color) for
/// two flicker frames. Orange next to the ball, cream further back, then
/// gray smoke; no red. The loose pixels alternate rows so it flickers.
const TRAIL: [[(i32, i32, u8); 8]; 2] = [
    [
        (1, 1, 12),
        (1, 0, 12),
        (2, 1, 12),
        (3, 1, 10),
        (3, 2, 10),
        (4, 1, 10),
        (5, 0, 14),
        (6, 1, 14),
    ],
    [
        (1, 1, 12),
        (1, 2, 12),
        (2, 1, 12),
        (3, 1, 10),
        (3, 0, 10),
        (4, 1, 10),
        (5, 2, 14),
        (7, 1, 14),
    ],
];

fn fireball(f: &mut Frame, b: &game::Fireball, t: u32) {
    let travelled = (b.x - b.origin).abs();
    for &(back, row, c) in &TRAIL[(t / 2 % 2) as usize] {
        if back <= travelled {
            let x = if b.dir > 0 {
                b.x - back
            } else {
                b.x + 2 + back
            };
            f.rect(x, b.y + row, 1, 1, c);
        }
    }
    let ball = [&FIREBALL_0, &FIREBALL_1, &FIREBALL_2][(t / 3 % 3) as usize];
    f.blit(ball, b.x, b.y, b.dir < 0);
}

#[cfg(not(feature = "beastie"))]
fn companion(f: &mut Frame, x: i32, y: i32) {
    f.blit(&COMPANION, (x - 8).max(0), y + 2, false);
}

#[cfg(feature = "beastie")]
fn companion(f: &mut Frame, x: i32, y: i32) {
    f.blit(&beastie::BEASTIE_GAME, (x - 14).max(0), y, false);
}

fn hud(w: &World) -> String {
    let dom = w.domain();
    let keys = if w.spells() {
        "\u{2190}\u{2192} \u{2191} J K X  Q quit"
    } else {
        "\u{2190}\u{2192} \u{2191} J fire  Q quit"
    };
    let state = match w.status {
        Status::Title => {
            return "The Wizard of Tampico | J or Enter start | 1-6 domain | Q quit\x1b[K"
                .to_owned()
        }
        Status::Playing => keys,
        Status::Paused => "PAUSED  P resume",
        Status::Won => return "Laguna del Carpintero | The stars are alive again. | R play again  Q quit\x1b[K".to_owned(),
        Status::GameOver if w.boss.is_some() => "GAME OVER  R retry the fight",
        Status::GameOver => "GAME OVER  R restart",
    };
    let middle = match (&w.boss, dom.screen) {
        (Some(b), _) => {
            let ready = |t: u8| match t {
                0 => "ok".to_owned(),
                t => format!("{}s", t.div_ceil(30)),
            };
            let alarm = if b.warning() { "WARNING! " } else { "" };
            format!(
                "{alarm}Ward {} Dash {}",
                ready(w.ward_cd),
                ready(w.player.dash_cd)
            )
        }
        (None, level::Screen::Vestibule) if near_visitor(w) => {
            "Visitor: K wards, X dashes".to_owned()
        }
        (None, level::Screen::Vestibule) => "Learned: K ward, X dash".to_owned(),
        _ => format!(
            "Cauldrons {}/{}",
            w.taken.iter().filter(|&&t| t).count(),
            dom.cauldrons.len()
        ),
    };
    let name = match &w.boss {
        Some(b) => ["ACCESS DENIED", "VENDOR LOCK-IN", "KERNEL PANIC"][b.phase as usize - 1],
        None => dom.name,
    };
    format!("{name} | HP {} | {middle} | {state}\x1b[K", w.lives)
}

const USAGE: &str =
    "usage: wizard-quest [--domain=1..6 | --skip-title] [--frame] [--colors=24|256|16 | --ascii]\n\
       wizard-quest --render-music=FILE.wav [--song=theme|caverns|visitor|boss|epilogue]\n\
needs a terminal of at least 80x23\n\
music: FreeBSD /dev/dsp, off over SSH; --mute to silence it, --sound to force it\n\
       --sound-to=FIFO   raw sound into a named pipe for a player (Linux: aplay)\n\
wizard-quest --sandbox-check   (FreeBSD: show that capability mode holds)";

struct Options {
    mode: Mode,
    domain: usize,
    frame: bool,
    /// Write the main theme to a WAV file and exit.
    render_music: Option<String>,
    song: String,
    sandbox_check: bool,
    /// Start on the title screen: not with --skip-title or --domain.
    title: bool,
    /// `--sound` or `--mute`; otherwise on, except over SSH.
    sound: Option<bool>,
    /// `--sound-to=FIFO`: raw samples into a named pipe instead of /dev/dsp.
    sound_to: Option<String>,
}

/// Color mode comes from an explicit argument, otherwise from `COLORTERM`
/// (an environment variable; the terminal itself is never queried).
fn options(args: &[String]) -> Result<Options, String> {
    let mut o = Options {
        mode: Mode::Ansi256,
        domain: 0,
        frame: false,
        render_music: None,
        song: "theme".to_owned(),
        sound: None,
        sound_to: None,
        sandbox_check: false,
        title: true,
    };
    let mut mode = None;
    for a in args {
        match a.as_str() {
            "--colors=24" => mode = Some(Mode::TrueColor),
            "--colors=256" => mode = Some(Mode::Ansi256),
            "--colors=16" => mode = Some(Mode::Ansi16),
            "--ascii" => mode = Some(Mode::Ascii),
            "--frame" => o.frame = true,
            "--sound" => o.sound = Some(true),
            "--mute" => o.sound = Some(false),
            _ if a.starts_with("--sound-to=") => {
                o.sound_to = Some(a["--sound-to=".len()..].to_owned())
            }
            "--sandbox-check" => o.sandbox_check = true,
            "--skip-title" => o.title = false,
            _ if a.starts_with("--song=") => o.song = a["--song=".len()..].to_owned(),
            _ if a.starts_with("--render-music=") => {
                o.render_music = Some(a["--render-music=".len()..].to_owned())
            }
            _ => match a
                .strip_prefix("--domain=")
                .and_then(|n| n.parse::<usize>().ok())
            {
                Some(n @ 1..=6) => (o.domain, o.title) = (n - 1, false),
                _ => return Err(format!("unknown argument: {a}")),
            },
        }
    }
    o.mode = mode.unwrap_or_else(|| match std::env::var("COLORTERM").as_deref() {
        Ok("truecolor") | Ok("24bit") => Mode::TrueColor,
        _ => Mode::Ansi256,
    });
    Ok(o)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--help" || a == "-h") {
        println!("{USAGE}");
        return;
    }
    let o = match options(&args) {
        Ok(o) => o,
        Err(e) => {
            eprintln!("{e}\n{USAGE}");
            std::process::exit(2);
        }
    };
    if o.sandbox_check {
        match sandbox::check() {
            Ok(report) => println!("{report}"),
            Err(report) => {
                println!("{report}");
                std::process::exit(1);
            }
        }
        return;
    }
    if let Some(path) = &o.render_music {
        let Some(song) = music::by_id(&o.song) else {
            let ids: Vec<_> = music::SONGS
                .iter()
                .chain(music::EFFECTS.iter())
                .map(|s| s.id)
                .collect();
            eprintln!(
                "wizard-quest: no song {:?}; songs: {}",
                o.song,
                ids.join(", ")
            );
            std::process::exit(2);
        };
        // Songs loop twice (the theme: 26.7 s, the length of the original
        // demo); effects play once.
        let loops = if music::EFFECTS.iter().any(|e| e.id == song.id) {
            1
        } else {
            2
        };
        let mut samples = vec![0; loops * song.len_samples() as usize];
        music::Player::new(song).fill(&mut samples);
        if let Err(e) = std::fs::write(path, music::wav(&samples)) {
            eprintln!("wizard-quest: {path}: {e}");
            std::process::exit(1);
        }
        println!("{path}: {} ({} bytes of song)", song.name, song.bytes());
        return;
    }
    let tty = !o.frame && term::is_tty();
    let world = if tty && o.title {
        World::title()
    } else {
        World::new(o.domain)
    };
    // --sound-to asks for sound by itself, even over SSH; --mute still wins
    let audio = match (&o.sound_to, o.sound) {
        _ if !tty => None,
        (_, Some(false)) => None,
        (Some(fifo), _) => Some(audio::Audio::start_raw(fifo)),
        (None, flag) => {
            audio::wanted(flag, audio::over_ssh()).then(|| audio::Audio::start(audio::DEVICE))
        }
    };
    // From here on, nothing new is opened: on FreeBSD the game runs in
    // capability mode. Elsewhere this changes nothing.
    let _ = sandbox::enter();
    let result = if tty {
        play(world, o.mode, audio)
    } else {
        print_once(&world, o.mode) // screenshots, reviews, pipes
    };
    if let Err(e) = result {
        eprintln!("wizard-quest: {e}");
        std::process::exit(1);
    }
}

fn print_once(w: &World, mode: Mode) -> io::Result<()> {
    let mut out = io::stdout().lock();
    out.write_all(scene(w).to_ansi(mode).as_bytes())?;
    writeln!(out, "{}", hud(w).trim_end_matches("\x1b[K"))
}

/// The epilogue has its own song; otherwise the screen's.
fn song_of(w: &World) -> &'static str {
    if w.status == Status::Won {
        "epilogue"
    } else if w.status == Status::Title {
        "theme"
    } else {
        w.domain().song
    }
}

fn play(mut world: World, mode: Mode, audio: Option<audio::Audio>) -> io::Result<()> {
    if let Some((cols, rows)) = term::size() {
        if cols < 80 || rows < 23 {
            let msg = format!("needs a terminal of at least 80x23 (this one is {cols}x{rows})");
            return Err(io::Error::other(msg));
        }
    }
    let _raw = term::RawMode::enter()?;
    let mut out = io::stdout().lock();
    let mut next = Instant::now();
    loop {
        for k in term::keys(next.saturating_duration_since(Instant::now()))? {
            if k == Input::Quit {
                return Ok(());
            }
            world.press(k);
        }
        let now = Instant::now();
        if now < next {
            continue;
        }
        // After a long stall (Ctrl-Z, slow link) do not replay missed ticks.
        next = if now - next > TICK * 4 {
            now + TICK
        } else {
            next + TICK
        };
        world.tick();
        if let Some(a) = &audio {
            a.play(
                music::SONGS
                    .iter()
                    .position(|s| s.id == song_of(&world))
                    .unwrap_or(0),
            );
            a.effects(world.sounds);
        }
        world.sounds = 0;
        let mut buf = String::from("\x1b[H");
        buf.push_str(&scene(&world).to_ansi(mode));
        buf.push_str(&hud(&world));
        out.write_all(buf.as_bytes())?;
        out.flush()?;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sprites::Sprite;

    fn valid<const W: usize, const H: usize>(s: &Sprite<W, H>) -> bool {
        s.pixels
            .iter()
            .flatten()
            .all(|&c| c < 16 || c == crate::sprites::TRANSPARENT)
            && s.pixels.iter().flatten().any(|&c| c < 16)
    }

    #[test]
    fn art_is_valid() {
        assert!(valid(&WIZARD_IDLE) && valid(&WIZARD_STRIDE) && valid(&GOBLIN) && valid(&ORC));
        assert!(valid(&CAULDRON) && valid(&DOOR_ART) && valid(&COMPANION));
        assert!(valid(&FIREBALL_0) && valid(&FIREBALL_1) && valid(&FIREBALL_2));
        assert!(valid(&PROPRIETOR) && valid(&PROPRIETOR_CAST) && valid(&LOCKIN));
        assert!(valid(&LOCKIN_CAST) && valid(&PANIC) && valid(&PANIC_CAST));
        assert!(valid(&LOCK) && valid(&LOCK_BROKEN) && valid(&HEX_BOLT) && valid(&PANIC_BOLT));
        assert!(valid(&WARD) && valid(&SHATTER));
        assert!(BACKGROUNDS
            .iter()
            .all(|b| b.pixels.iter().flatten().all(|&c| c < 16)));
    }

    /// Red belongs to the enemy: no red (index 11) in the fireball or its
    /// trail, and the boss's shots differ from the fireball in shape.
    #[test]
    fn fireball_has_no_red_and_its_own_silhouette() {
        for ball in [&FIREBALL_0, &FIREBALL_1, &FIREBALL_2] {
            assert!(ball.pixels.iter().flatten().all(|&c| c != 11));
        }
        assert!(TRAIL.iter().flatten().all(|&(_, _, c)| c != 11));
        let shape = |s: &crate::sprites::Sprite<3, 3>| s.pixels.map(|r| r.map(|c| c < 16));
        assert_ne!(shape(&FIREBALL_0), shape(&HEX_BOLT));
        assert_ne!(shape(&FIREBALL_0), shape(&PANIC_BOLT));
        assert_ne!(shape(&HEX_BOLT), shape(&PANIC_BOLT));
    }

    #[test]
    fn every_domain_draws_valid_indices() {
        for d in 0..DOMAINS.len() {
            let mut w = World::new(d);
            (0..40).for_each(|_| w.tick());
            let f = scene(&w);
            for y in 0..VIEW_H {
                for x in 0..VIEW_W {
                    assert!(f.get(x, y).unwrap() < 16);
                }
            }
        }
    }

    #[test]
    fn fireball_is_drawn_with_fire_colors() {
        let mut w = World::new(0);
        w.press(Input::Fire);
        w.tick();
        let b = *w
            .fireballs
            .iter()
            .find(|b| b.ttl > 0)
            .expect("a fireball should be flying");
        let center = scene(&w).get(b.x + 1, b.y + 1).unwrap();
        assert!([10, 12, 15].contains(&center), "center pixel was {center}");
    }

    #[test]
    fn fireball_leaves_a_trail_behind_it_only() {
        let mut w = World::new(0); // Laguna: open water ahead of the start
        w.press(Input::Fire);
        (0..4).for_each(|_| w.tick());
        let b = *w
            .fireballs
            .iter()
            .find(|b| b.ttl > 0)
            .expect("a fireball should be flying");
        let f = scene(&w);
        let fire = |x: i32| (0..3).any(|r| matches!(f.get(x, b.y + r), Some(10 | 12)));
        assert!(
            fire(b.x - 1) && fire(b.x - 3),
            "trail right behind the ball"
        );
        assert!(!fire(b.origin - 1), "nothing behind the hand");
    }

    #[test]
    fn ring_zero_stars_are_frozen_until_victory() {
        let mut w = World::new(4);
        // the sky alone: the visitor's saucer has white lights of its own
        let lit = |w: &World| {
            let mut f = Frame::new(VIEW_W as usize, VIEW_H as usize, 0);
            backdrop(&mut f, w, w.domain().art, &w.sky);
            w.sky.iter().filter(|s| f.get(s.x, s.y) == Some(15)).count()
        };
        let mut seen = 0;
        for _ in 0..100 {
            w.tick();
            seen += lit(&w);
        }
        assert_eq!(seen, 0, "no star twinkles while Ring Zero holds");
        w.status = Status::Won;
        let laguna = game::stars(0);
        for _ in 0..100 {
            w.tick();
            let f = scene(&w);
            seen += laguna
                .iter()
                .filter(|s| f.get(s.x, s.y) == Some(15))
                .count();
        }
        assert!(
            seen > 0,
            "the stars over the Laguna twinkle in the epilogue"
        );
    }

    #[test]
    fn epilogue_is_the_laguna_without_door_or_cauldrons() {
        let mut w = World::new(4);
        w.status = Status::Won;
        for _ in 0..200 {
            w.tick();
            let f = scene(&w);
            // The door would put tan and brown at its frame and panel.
            assert!(
                !matches!(f.get(DOOR.0, DOOR.1 + 4), Some(6 | 7)),
                "no door in the epilogue"
            );
            let (cx, cy) = DOMAINS[0].cauldrons[0];
            assert_ne!(
                f.get(cx + 2, cy + 2),
                CAULDRON.pixel(2, 2, false),
                "no cauldrons"
            );
        }
    }

    #[test]
    fn raccoons_hop_the_gaps_and_run_on_the_boardwalk() {
        for t in 0..600 {
            for (offset, speed) in RACCOON_RUNS {
                let (x, y) = raccoon_run(t, offset, speed);
                let feet = (x + 4..x + 8).collect::<Vec<_>>();
                let over_gap = feet
                    .iter()
                    .all(|&px| !DOMAINS[0].is_surface(px.div_euclid(8), 10));
                if over_gap && (0..VIEW_W).contains(&(x + 6)) {
                    assert!(y < 32, "t={t}: a raccoon over the water must be hopping");
                }
                assert!(y <= 32 && y >= 27);
            }
        }
    }

    fn arena(phase: u8) -> World {
        let mut w = World::new(5);
        w.boss = Some(match phase {
            1 => boss::Boss::new(),
            p => {
                let mut b = boss::Boss::new();
                b.locks = [false; 3];
                b.phase = p;
                b.hp = if p == 2 {
                    boss::PHASE_2_HP
                } else {
                    boss::PHASE_3_HP
                };
                b
            }
        });
        w
    }

    #[test]
    fn every_phase_draws_valid_indices_and_warns() {
        for p in 1..=3 {
            let mut w = arena(p);
            let mut warned = false;
            for _ in 0..boss::period(p) * 2 {
                w.lives = 3;
                w.press(Input::Ward);
                w.tick();
                let f = scene(&w);
                assert!((0..VIEW_H).all(|y| (0..VIEW_W).all(|x| f.get(x, y).unwrap() < 16)));
                let b = w.boss.as_ref().unwrap();
                warned |=
                    b.warning() && f.get(0, b.lane() + 1) != scene(&arena(p)).get(0, b.lane() + 1);
            }
            assert!(warned, "phase {p}: the lane is marked before the shot");
        }
    }

    #[test]
    fn the_shield_flashes_white_when_hit() {
        let mut w = arena(1);
        let corner = |w: &World| scene(w).get(boss::AT.0 - 1, boss::AT.1 - 1);
        assert_ne!(corner(&w), Some(15));
        w.boss.as_mut().unwrap().shield_fx = boss::SHIELD_FLASH;
        assert_eq!(corner(&w), Some(15));
        w.boss.as_mut().unwrap().locks = [false; 3];
        assert_ne!(corner(&w), Some(15), "no shield, no flash");
    }

    #[test]
    fn hud_fits_eighty_columns() {
        let mut states = vec![World::new(0), World::new(4), arena(1), arena(2), arena(3)];
        let mut over = arena(2);
        over.status = Status::GameOver;
        states.push(over);
        for w in &mut states {
            w.press(Input::Ward);
            w.press(Input::Dash);
            let line = hud(w);
            let width = line.trim_end_matches("\x1b[K").chars().count();
            assert!(width <= 80, "{width}: {line}");
        }
    }

    #[test]
    fn the_title_has_its_name_raccoons_and_the_wizard() {
        for text in ["THE WIZARD", "OF TAMPICO"] {
            for ch in text.bytes().filter(|&c| c != b' ') {
                assert!(
                    GLYPHS.iter().any(|(g, _)| *g == ch),
                    "no glyph for {}",
                    ch as char
                );
            }
        }
        let f = title(0);
        assert!((0..VIEW_H).all(|y| (0..VIEW_W).all(|x| f.get(x, y).unwrap() < 16)));
        let count = |c: u8, y0: i32, y1: i32| {
            (y0..y1)
                .flat_map(|y| (0..VIEW_W).map(move |x| (x, y)))
                .filter(|&(x, y)| f.get(x, y) == Some(c))
                .count()
        };
        assert!(count(10, 2, 9) > 60, "THE WIZARD in cream");
        assert!(count(12, 11, 18) > 60, "OF TAMPICO in orange");
        assert_eq!(f.get(40, TITLE_BAND), Some(2), "the band ends in a line");
        assert_eq!(
            f.get(52 + 2, 20 + 2),
            Some(9),
            "the raccoon on the platform"
        );
        let w = World::title();
        assert_eq!(song_of(&w), "theme");
        assert!(hud(&w).trim_end_matches("\x1b[K").chars().count() <= 80);
        // the raccoons run: two frames apart, the picture changes below the band
        let g = title(7);
        assert!((TITLE_BAND + 1..VIEW_H).any(|y| (0..VIEW_W).any(|x| f.get(x, y) != g.get(x, y))));
    }

    #[test]
    fn the_visitor_waits_in_the_vestibule_and_speaks_up_close() {
        let mut w = World::new(4);
        w.t = 10; // eyes open
        let (vx, vy) = VISITOR;
        // gray head with a black eye, clear of the door
        let f = scene(&w);
        assert_eq!(
            (f.get(vx + 2, vy + 3), f.get(vx + 4, vy + 3)),
            (Some(0), Some(9))
        );
        assert!(vx + 10 <= DOOR.0, "the visitor does not hide the door");
        assert!(hud(&w).contains("Learned"), "too far to hear him");
        w.player = game::Player::new(vx - 10, 24);
        let line = hud(&w);
        assert!(line.contains("Visitor: K wards, X dashes"), "{line}");
        assert!(line.trim_end_matches("\x1b[K").chars().count() <= 80);
        // nowhere else
        for d in [0, 5] {
            let mut o = World::new(d);
            o.player = game::Player::new(vx - 10, 24);
            assert!(!hud(&o).contains("Visitor"));
            let g = scene(&o);
            assert_ne!(
                (g.get(vx + 2, vy + 3), g.get(vx + 4, vy + 3)),
                (Some(0), Some(9)),
                "screen {d}"
            );
        }
    }

    #[test]
    fn the_saucer_flies_above_everything() {
        for t in 0..400 {
            let mut f = Frame::new(VIEW_W as usize, VIEW_H as usize, 0);
            saucer(&mut f, t);
            for y in 0..VIEW_H {
                for x in 0..VIEW_W {
                    if f.get(x, y) != Some(0) {
                        assert!(y < 16, "t={t}: the saucer dips to y={y}");
                    }
                }
            }
        }
        // it moves: two ticks apart the sky is not the same
        let (mut a, mut b) = (Frame::new(80, 44, 0), Frame::new(80, 44, 0));
        saucer(&mut a, 30);
        saucer(&mut b, 32);
        assert!((0..16).any(|y| (0..80).any(|x| a.get(x, y) != b.get(x, y))));
    }
}

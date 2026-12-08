//! The Wizard of Tampico — domain 1 playable in a terminal.

mod assets;
mod game;
mod level;
mod render;
mod sprites;
mod term;

// Beastie sprites stay outside the public tree until the copyright holder
// grants permission. They only build with `cargo build --features beastie`.
#[cfg(feature = "beastie")]
#[path = "../assets/beastie/beastie.rs"]
mod beastie;

use game::{Input, Status, World, MAX_HP, MAX_MANA, VIEW_H, VIEW_W};
use level::{Level, DOMAIN_1};
use render::{Frame, Mode};
use sprites::{
    Sprite, BOLT, CAULDRON, DOOR, GROUND, MOON, SPECTRE, WIZARD_ART, WIZARD_GAME, WIZARD_STRIDE,
};
use std::io::{self, Write};
use std::time::{Duration, Instant};

const TICK: Duration = Duration::from_millis(33); // ~30 frames/s

#[cfg(feature = "beastie")]
#[allow(dead_code)] // domain 5
fn companion() -> &'static Sprite<12, 16> {
    &beastie::BEASTIE_GAME
}

#[cfg(not(feature = "beastie"))]
#[allow(dead_code)] // domain 5
fn companion() -> &'static Sprite<12, 16> {
    &sprites::COMPANION_GAME
}

fn scene(w: &World) -> Frame {
    let cam = w.camera();
    let mut f = Frame::new(VIEW_W as usize, VIEW_H as usize, 1);
    f.blit(&MOON, 66 - cam / 8, 4, false); // slow parallax
    for (row, line) in w.level.rows().iter().enumerate() {
        for (col, _) in line.bytes().enumerate().filter(|&(_, b)| b == b'#' || b == b'=') {
            f.blit(&GROUND, col as i32 * 8 - cam, row as i32 * 4, false);
        }
    }
    f.blit(&DOOR, w.exit.0 - cam, w.exit.1, false);
    for &(x, y) in &w.cauldrons {
        f.blit(&CAULDRON, x - cam, y, false);
    }
    for s in &w.spectres {
        f.blit(&SPECTRE, s.x - cam, s.y, false);
    }
    if let Some(b) = &w.bolt {
        f.blit(&BOLT, b.x - cam, b.y, false);
    }
    if w.player_visible() {
        let (x, y) = w.player.pos();
        let sprite = [&WIZARD_GAME, &WIZARD_STRIDE][w.player.pose];
        f.blit(sprite, x - cam, y, w.player.facing_left);
    }
    f
}

fn hud(w: &World) -> String {
    let state = match w.status {
        Status::Playing => "\u{2190}\u{2192} move  \u{2191} jump  J cast  P pause  Q quit",
        Status::Paused => "PAUSED  P resume  Q quit",
        Status::Won => "DOMAIN CLEARED  R replay  Q quit",
        Status::GameOver => "GAME OVER  R restart  Q quit",
    };
    format!(
        "HP {}/{MAX_HP}  MANA {}/{MAX_MANA}  ARCANE BOLT  DOMAIN 1/5  {state}\x1b[K",
        w.hp, w.mana
    )
}

fn title() -> Frame {
    let mut f = Frame::new(VIEW_W as usize, VIEW_H as usize, 1);
    f.blit(&WIZARD_ART, 24, 6, false);
    f
}

const USAGE: &str = "usage: wizard-quest [--title] [--colors=24|256|16 | --ascii]\n\
needs a terminal of at least 80x23";

/// Color mode: explicit argument, otherwise `COLORTERM` (an environment
/// variable; the terminal itself is never queried).
fn color_mode(args: &[String]) -> Result<Mode, String> {
    let mut mode = None;
    for a in args {
        let m = match a.as_str() {
            "--colors=24" => Mode::TrueColor,
            "--colors=256" => Mode::Ansi256,
            "--colors=16" => Mode::Ansi16,
            "--ascii" => Mode::Ascii,
            "--title" => continue,
            other => return Err(format!("unknown argument: {other}")),
        };
        mode = Some(m);
    }
    Ok(mode.unwrap_or_else(|| match std::env::var("COLORTERM").as_deref() {
        Ok("truecolor") | Ok("24bit") => Mode::TrueColor,
        _ => Mode::Ansi256,
    }))
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--help" || a == "-h") {
        println!("{USAGE}");
        return;
    }
    let mode = match color_mode(&args) {
        Ok(m) => m,
        Err(e) => {
            eprintln!("{e}\n{USAGE}");
            std::process::exit(2);
        }
    };
    let world = World::new(Level::new(&DOMAIN_1));
    let result = if args.iter().any(|a| a == "--title") {
        print_once(&title(), "", mode)
    } else if term::is_tty() {
        play(world, mode)
    } else {
        print_once(&scene(&world), &hud(&world), mode) // no terminal: one frame
    };
    if let Err(e) = result {
        eprintln!("wizard-quest: {e}");
        std::process::exit(1);
    }
}

fn print_once(f: &Frame, hud: &str, mode: Mode) -> io::Result<()> {
    let mut out = io::stdout().lock();
    out.write_all(f.to_ansi(mode).as_bytes())?;
    writeln!(out, "{}", hud.trim_end_matches("\x1b[K"))
}

fn play(mut world: World, mode: Mode) -> io::Result<()> {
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
        // After a long stall (Ctrl-Z, slow link) do not replay missed frames.
        next = if now - next > TICK * 4 { now + TICK } else { next + TICK };
        world.tick();
        let mut buf = String::from("\x1b[H");
        buf.push_str(&scene(&world).to_ansi(mode));
        buf.push_str(&hud(&world));
        out.write_all(buf.as_bytes())?;
        out.flush()?;
    }
}

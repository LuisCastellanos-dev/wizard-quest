//! The Wizard of Tampico — P1: el Wizard camina y salta en una escena.

mod assets;
mod game;
mod render;
mod sprites;
mod term;

// Sprites de Beastie: fuera del árbol público hasta obtener autorización
// de su titular. Solo se compilan con `cargo build --features beastie`.
#[cfg(feature = "beastie")]
#[path = "../assets/beastie/beastie.rs"]
mod beastie;

use game::{Input, Player, CAGE_X, SURFACES, VIEW_H, VIEW_W};
use render::{Frame, Mode};
use sprites::{Sprite, BARS, GROUND, MOON, WIZARD_ART, WIZARD_GAME};
use std::io::{self, Write};
use std::time::{Duration, Instant};

const TICK: Duration = Duration::from_millis(33); // ~30 cuadros/s
const HUD: &str = "HP 3/3  MANA 10/10  ARCANE BOLT  |  \u{2190}\u{2192}/A D mover  \u{2191}/W/espacio saltar  Q salir";

#[cfg(feature = "beastie")]
fn companion() -> &'static Sprite<12, 16> {
    &beastie::BEASTIE_GAME
}

#[cfg(not(feature = "beastie"))]
fn companion() -> &'static Sprite<12, 16> {
    &sprites::COMPANION_GAME
}

fn scene(p: &Player) -> Frame {
    let mut f = Frame::new(VIEW_W as usize, VIEW_H as usize, 1);
    f.blit(&MOON, 66, 4, false);
    for s in &SURFACES {
        for x in (s.x0..s.x1).step_by(8) {
            f.blit(&GROUND, x, s.top, false);
        }
    }
    f.blit(companion(), CAGE_X, 24, false);
    f.blit(&BARS, CAGE_X, 24, false);
    let (x, y) = p.pos();
    f.blit(&WIZARD_GAME, x, y, p.facing_left);
    f
}

fn title() -> Frame {
    let mut f = Frame::new(VIEW_W as usize, VIEW_H as usize, 1);
    f.blit(&WIZARD_ART, 24, 6, false);
    f
}

const USAGE: &str = "uso: wizard-quest [--title] [--colors=24|256|16 | --ascii]\n\
requiere una terminal de al menos 80x23";

/// Modo de color: argumento explícito o, si no hay, `COLORTERM`
/// (variable de entorno; no se consulta a la terminal).
fn color_mode(args: &[String]) -> Result<Mode, String> {
    let mut mode = None;
    for a in args {
        let m = match a.as_str() {
            "--colors=24" => Mode::TrueColor,
            "--colors=256" => Mode::Ansi256,
            "--colors=16" => Mode::Ansi16,
            "--ascii" => Mode::Ascii,
            "--title" => continue,
            other => return Err(format!("argumento desconocido: {other}")),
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
    let player = Player::new(8, 24);
    let result = if args.iter().any(|a| a == "--title") {
        print_once(&title(), mode)
    } else if term::is_tty() {
        play(player, mode)
    } else {
        print_once(&scene(&player), mode) // sin terminal: un cuadro y salir
    };
    if let Err(e) = result {
        eprintln!("wizard-quest: {e}");
        std::process::exit(1);
    }
}

fn print_once(f: &Frame, mode: Mode) -> io::Result<()> {
    let mut out = io::stdout().lock();
    out.write_all(f.to_ansi(mode).as_bytes())?;
    writeln!(out, "{HUD}")
}

fn play(mut player: Player, mode: Mode) -> io::Result<()> {
    let _raw = term::RawMode::enter()?;
    let mut out = io::stdout().lock();
    let mut next = Instant::now();
    loop {
        for k in term::keys(next.saturating_duration_since(Instant::now()))? {
            if k == Input::Quit {
                return Ok(());
            }
            player.press(k);
        }
        let now = Instant::now();
        if now < next {
            continue;
        }
        // Tras una pausa larga (Ctrl-Z, terminal lenta) no recuperar cuadros.
        next = if now - next > TICK * 4 { now + TICK } else { next + TICK };
        player.tick();
        let mut buf = String::from("\x1b[H");
        buf.push_str(&scene(&player).to_ansi(mode));
        buf.push_str(HUD);
        out.write_all(buf.as_bytes())?;
        out.flush()?;
    }
}

//! The Wizard of Tampico — P0: escenas de prueba estáticas en terminal.

mod assets;
mod render;
mod sprites;

// Sprites de Beastie: fuera del árbol público hasta obtener autorización
// de su titular. Solo se compilan con `cargo build --features beastie`.
#[cfg(feature = "beastie")]
#[path = "../assets/beastie/beastie.rs"]
mod beastie;

use render::{Frame, Mode};
use sprites::{Sprite, BARS, GROUND, MOON, WIZARD_ART, WIZARD_GAME};
use std::io::Write;

const VIEW_W: usize = 80;
const VIEW_H: usize = 44; // 22 filas de terminal

#[cfg(feature = "beastie")]
fn companion() -> &'static Sprite<12, 16> {
    &beastie::BEASTIE_GAME
}

#[cfg(not(feature = "beastie"))]
fn companion() -> &'static Sprite<12, 16> {
    &sprites::COMPANION_GAME
}

fn scene() -> Frame {
    let mut f = Frame::new(VIEW_W, VIEW_H, 1);
    f.blit(&MOON, 66, 4, false);
    for x in (0..VIEW_W as i32).step_by(8) {
        f.blit(&GROUND, x, 40, false);
    }
    for x in (24..48).step_by(8) {
        f.blit(&GROUND, x, 28, false);
    }
    f.blit(&WIZARD_GAME, 8, 24, false);
    f.blit(&WIZARD_GAME, 30, 12, true);
    f.blit(companion(), 62, 24, false);
    f.blit(&BARS, 62, 24, false);
    f
}

fn title() -> Frame {
    let mut f = Frame::new(VIEW_W, VIEW_H, 1);
    f.blit(&WIZARD_ART, 24, 6, false);
    f
}

const USAGE: &str = "uso: wizard-quest [--title] [--colors=24|256|16 | --ascii]";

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
    let frame = if args.iter().any(|a| a == "--title") { title() } else { scene() };
    let mut stdout = std::io::stdout().lock();
    let _ = stdout.write_all(frame.to_ansi(mode).as_bytes());
    let _ = writeln!(stdout, "HP: 3/3   MANA: 10/10   SPELL: ARCANE BOLT   DOMAIN: 1/5");
}

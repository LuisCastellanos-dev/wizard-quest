//! Framebuffer lógico y salida ANSI con medios bloques (`▀`): cada celda
//! de terminal representa dos píxeles verticales.

use crate::assets::{ANSI16, ANSI256, PALETTE};
use crate::sprites::{Sprite, TRANSPARENT};
use std::fmt::Write;

#[derive(Clone, Copy, PartialEq)]
pub enum Mode {
    TrueColor,
    Ansi256,
    Ansi16,
    Ascii,
}

pub struct Frame {
    pub w: usize,
    pub h: usize,
    px: Vec<u8>,
}

impl Frame {
    pub fn new(w: usize, h: usize, fill: u8) -> Self {
        Frame { w, h, px: vec![fill; w * h] }
    }

    /// Dibuja un sprite con recorte en los bordes; `flip` lo invierte.
    pub fn blit<const W: usize, const H: usize>(
        &mut self, s: &Sprite<W, H>, x: i32, y: i32, flip: bool,
    ) {
        for sy in 0..H {
            for sx in 0..W {
                let Some(c) = s.pixel(sx, sy, flip) else { continue };
                let (fx, fy) = (x + sx as i32, y + sy as i32);
                if c != TRANSPARENT && fx >= 0 && fy >= 0
                    && (fx as usize) < self.w && (fy as usize) < self.h
                {
                    self.px[fy as usize * self.w + fx as usize] = c;
                }
            }
        }
    }

    fn at(&self, x: usize, y: usize) -> u8 {
        self.px[y * self.w + x]
    }

    /// Texto ANSI completo del cuadro (sin borrar pantalla).
    pub fn to_ansi(&self, mode: Mode) -> String {
        let mut out = String::with_capacity(self.w * self.h * 12);
        for row in (0..self.h).step_by(2) {
            let mut last = (u8::MAX, u8::MAX);
            for x in 0..self.w {
                let top = self.at(x, row);
                let bot = if row + 1 < self.h { self.at(x, row + 1) } else { 0 };
                match mode {
                    Mode::Ascii => out.push(ascii_cell(top, bot)),
                    _ => {
                        if (top, bot) != last {
                            push_colors(&mut out, mode, top, bot);
                            last = (top, bot);
                        }
                        out.push('▀');
                    }
                }
            }
            if mode != Mode::Ascii {
                out.push_str("\x1b[0m");
            }
            out.push_str("\r\n"); // \r: en modo crudo no hay traducción de \n
        }
        out
    }
}

fn ansi256(i: u8) -> u8 {
    ANSI256[i as usize]
}

fn push_colors(out: &mut String, mode: Mode, fg: u8, bg: u8) {
    match mode {
        Mode::TrueColor => {
            let (a, b) = (PALETTE[fg as usize], PALETTE[bg as usize]);
            let _ = write!(out, "\x1b[38;2;{};{};{};48;2;{};{};{}m", a.0, a.1, a.2, b.0, b.1, b.2);
        }
        Mode::Ansi256 => {
            let _ = write!(out, "\x1b[38;5;{};48;5;{}m", ansi256(fg), ansi256(bg));
        }
        Mode::Ansi16 => {
            let code = |c: u8, base: u8| {
                let a = ANSI16[c as usize];
                if a < 8 { base + a } else { base + 60 + a - 8 }
            };
            let _ = write!(out, "\x1b[{};{}m", code(fg, 30), code(bg, 40));
        }
        Mode::Ascii => {}
    }
}

/// Modo `--ascii`: un carácter por celda según el color dominante.
fn ascii_cell(top: u8, bot: u8) -> char {
    let c = if top != 0 && top != 1 { top } else { bot };
    match c {
        0 | 1 => ' ',
        2 | 3 => 'w',
        4 | 5 => 'm',
        6..=8 => 'r',
        9 | 10 => '=',
        11 => '*',
        12 => 'o',
        13 => '#',
        14 => '|',
        _ => '.',
    }
}

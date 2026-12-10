//! Logical framebuffer and ANSI output with half blocks (`▀`): each
//! terminal cell holds two vertical pixels.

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
        Frame {
            w,
            h,
            px: vec![fill; w * h],
        }
    }

    /// Draws a sprite clipped to the frame; `flip` mirrors it.
    pub fn blit<const W: usize, const H: usize>(
        &mut self,
        s: &Sprite<W, H>,
        x: i32,
        y: i32,
        flip: bool,
    ) {
        for sy in 0..H {
            for sx in 0..W {
                let Some(c) = s.pixel(sx, sy, flip) else {
                    continue;
                };
                let (fx, fy) = (x + sx as i32, y + sy as i32);
                if c != TRANSPARENT
                    && fx >= 0
                    && fy >= 0
                    && (fx as usize) < self.w
                    && (fy as usize) < self.h
                {
                    self.px[fy as usize * self.w + fx as usize] = c;
                }
            }
        }
    }

    /// Fills a rectangle with one palette index, clipped to the frame.
    pub fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: u8) {
        for fy in y.max(0)..(y + h).min(self.h as i32) {
            for fx in x.max(0)..(x + w).min(self.w as i32) {
                self.px[fy as usize * self.w + fx as usize] = c;
            }
        }
    }

    pub fn get(&self, x: i32, y: i32) -> Option<u8> {
        (x >= 0 && y >= 0 && (x as usize) < self.w && (y as usize) < self.h)
            .then(|| self.at(x as usize, y as usize))
    }

    fn at(&self, x: usize, y: usize) -> u8 {
        self.px[y * self.w + x]
    }

    /// Full ANSI text of the frame (does not clear the screen).
    pub fn to_ansi(&self, mode: Mode) -> String {
        let mut out = String::with_capacity(self.w * self.h * 12);
        for row in (0..self.h).step_by(2) {
            let mut last = (u8::MAX, u8::MAX);
            for x in 0..self.w {
                let top = self.at(x, row);
                let bot = if row + 1 < self.h {
                    self.at(x, row + 1)
                } else {
                    0
                };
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
            out.push_str("\r\n"); // \r: raw mode does not translate \n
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
            let _ = write!(
                out,
                "\x1b[38;2;{};{};{};48;2;{};{};{}m",
                a.0, a.1, a.2, b.0, b.1, b.2
            );
        }
        Mode::Ansi256 => {
            let _ = write!(out, "\x1b[38;5;{};48;5;{}m", ansi256(fg), ansi256(bg));
        }
        Mode::Ansi16 => {
            let code = |c: u8, base: u8| {
                let a = ANSI16[c as usize];
                if a < 8 {
                    base + a
                } else {
                    base + 60 + a - 8
                }
            };
            let _ = write!(out, "\x1b[{};{}m", code(fg, 30), code(bg, 40));
        }
        Mode::Ascii => {}
    }
}

/// `--ascii` mode: one character per cell from the brighter pixel, so
/// shapes stay readable without color.
fn ascii_cell(top: u8, bot: u8) -> char {
    const RAMP: &[u8; 16] = b" .:-=+*#%@o~^\"&$";
    let lum = |c: u8| {
        let (r, g, b) = PALETTE[c as usize];
        r as u32 * 3 + g as u32 * 6 + b as u32
    };
    let c = if lum(top) >= lum(bot) { top } else { bot };
    RAMP[c as usize] as char
}

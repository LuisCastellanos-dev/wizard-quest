//! Sprites del juego: matrices de índices de paleta decodificadas al
//! compilar. `.` es transparente, `0`-`9` y `A`-`F` son índices de la
//! paleta de `assets.rs`; un símbolo inválido detiene la compilación.
//!
//! Este archivo es arte original del proyecto (BSD-2-Clause). Los sprites
//! de Beastie viven aparte, en `assets/beastie/beastie.rs`, y solo se
//! compilan con la opción `beastie` (pendiente de autorización).

pub const TRANSPARENT: u8 = 255;

#[derive(Clone, Copy, Debug)]
pub struct Sprite<const W: usize, const H: usize> {
    pub pixels: [[u8; W]; H],
}

impl<const W: usize, const H: usize> Sprite<W, H> {
    /// `None` fuera del sprite; `Some(TRANSPARENT)` en píxel transparente.
    pub fn pixel(&self, x: usize, y: usize, flip_x: bool) -> Option<u8> {
        if x >= W || y >= H {
            return None;
        }
        Some(self.pixels[y][if flip_x { W - 1 - x } else { x }])
    }
}

pub const fn decode<const W: usize, const H: usize>(rows: [&[u8; W]; H]) -> Sprite<W, H> {
    let mut pixels = [[TRANSPARENT; W]; H];
    let mut y = 0;
    while y < H {
        let mut x = 0;
        while x < W {
            pixels[y][x] = match rows[y][x] {
                b'.' => TRANSPARENT,
                b'0'..=b'9' => rows[y][x] - b'0',
                b'A'..=b'F' => rows[y][x] - b'A' + 10,
                _ => panic!("símbolo de sprite inválido"),
            };
            x += 1;
        }
        y += 1;
    }
    Sprite { pixels }
}

// ---------------------------------------------------------------- Wizard

pub static WIZARD_GAME: Sprite<12, 16> = decode([
    b".....2232...",
    b"....22322...",
    b"...2222.....",
    b"...25522....",
    b"..2222222...",
    b".522222222..",
    b"...0F0F0....",
    b".5.0FBF0....",
    b"5F5.EFF.5...",
    b".D.5FFF52...",
    b".D052F5250..",
    b".B0522252B..",
    b".D.522252...",
    b".D.522252...",
    b"...022220...",
    b"...FF0FF....",
]);

pub static WIZARD_ART: Sprite<32, 32> = decode([
    b"..................0000..........",
    b"...............000223200........",
    b".............002333333320.......",
    b"............0223322200020.......",
    b"...........023332220...020......",
    b"...........033322220....0.......",
    b"..........0233322220............",
    b"..........00000000000...........",
    b".........02055555555000.........",
    b"........020033333300002000......",
    b"...0000023332222223333332200....",
    b"..055540022222222222222233320...",
    b".04FFC54000000000022222222200...",
    b".05FF5550EEEFFF0FF000000000.....",
    b".04555540EEEFF00FFFF00EE0.......",
    b".04555540EEEFF0000FF00EE0.......",
    b"..0444400EEE0000BB0000EE0.......",
    b"...0000.0EEEFF0BBB0FFEEE0.......",
    b"...0BD0..EEEFFEE0EEEFEEE0.......",
    b"...0BD0..EEEEEFFEFFFEEE0........",
    b"...0000000EEEFFFFFFFFE000.......",
    b"...00BBB022EEEFFFFFFF00200......",
    b"...0BBB022202EEEFFFF002220......",
    b"...000002200223EEFF03022000.....",
    b"...0BD0.005023330E0332000BB0....",
    b"...0BD0.05500DDDB0DDD020BB0.....",
    b"...0BD0045023332BB233320000.....",
    b"...0BD005502333222233320550.....",
    b"...0BD00550000002200000055500...",
    b"...000.0550FFFFF000FFFFF055500..",
    b".....0.000000000000000000000....",
    b"..........000000..0000000.......",
]);

// ---------------------------------------------------------------- Escenario

/// Compañero cautivo provisional (original): se usa cuando el binario se
/// compila sin la opción `beastie`.
#[cfg_attr(feature = "beastie", allow(dead_code))]
pub static COMPANION_GAME: Sprite<12, 16> = decode([
    b"............",
    b"............",
    b"............",
    b"............",
    b"....CCCC....",
    b"...CFFFFC...",
    b"..CF1FF1FC..",
    b"..CFFFFFFC..",
    b"..CFF11FFC..",
    b"...CFFFFC...",
    b"....C..C....",
    b"...C....C...",
    b"............",
    b"....C..C....",
    b"............",
    b"............",
]);

pub static GROUND: Sprite<8, 4> = decode([
    b"AAAAAAAA",
    b"99A99A99",
    b"DDDDDDDD",
    b"D0DDD0DD",
]);

pub static BARS: Sprite<12, 16> = decode([
    b"EEEEEEEEEEEE",
    b"E...E...E..E",
    b"E...E...E..E",
    b"E...E...E..E",
    b"E...E...E..E",
    b"E...E...E..E",
    b"E...E...E..E",
    b"E...E...E..E",
    b"E...E...E..E",
    b"E...E...E..E",
    b"E...E...E..E",
    b"E...E...E..E",
    b"E...E...E..E",
    b"E...E...E..E",
    b"E...E...E..E",
    b"EEEEEEEEEEEE",
]);

pub static MOON: Sprite<4, 4> = decode([
    b".FF.",
    b"FFFF",
    b"FFFF",
    b".FF.",
]);

#[cfg(test)]
mod tests {
    use super::*;

    fn check<const W: usize, const H: usize>(s: &Sprite<W, H>) {
        assert!(s.pixels.iter().flatten().all(|&p| p < 16 || p == TRANSPARENT));
        assert!(s.pixels.iter().flatten().any(|&p| p != TRANSPARENT));
        assert_eq!(s.pixel(W, 0, false), None);
        assert_eq!(s.pixel(0, H, true), None);
        for y in 0..H {
            for x in 0..W {
                assert_eq!(s.pixel(x, y, true), s.pixel(W - 1 - x, y, false));
            }
        }
    }

    #[test]
    fn sprites_are_valid() {
        check(&WIZARD_GAME);
        check(&WIZARD_ART);
        check(&COMPANION_GAME);
        check(&GROUND);
        check(&BARS);
        check(&MOON);
    }

    #[test]
    fn data_sizes() {
        assert_eq!(core::mem::size_of_val(&WIZARD_GAME), 12 * 16);
        assert_eq!(core::mem::size_of_val(&WIZARD_ART), 32 * 32);
    }
}

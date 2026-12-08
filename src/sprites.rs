//! Sprite type and its compile-time decoder. A sprite is written as rows of
//! symbols: `.` is transparent, `0`-`9` and `A`-`F` index the palette in
//! `assets.rs`. An invalid symbol stops the build.

pub const TRANSPARENT: u8 = 255;

#[derive(Clone, Copy, Debug)]
pub struct Sprite<const W: usize, const H: usize> {
    pub pixels: [[u8; W]; H],
}

impl<const W: usize, const H: usize> Sprite<W, H> {
    /// `None` outside the sprite; `Some(TRANSPARENT)` on a transparent pixel.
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
                _ => panic!("invalid sprite symbol"),
            };
            x += 1;
        }
        y += 1;
    }
    Sprite { pixels }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_symbols() {
        let s = decode([b".0F", b"9A."]);
        assert_eq!(s.pixels, [[TRANSPARENT, 0, 15], [9, 10, TRANSPARENT]]);
        assert_eq!(s.pixel(0, 0, true), Some(15));
        assert_eq!(s.pixel(3, 0, false), None);
    }
}

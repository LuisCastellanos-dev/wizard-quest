//! Domain maps. Each character is an 8×4 px cell: `#` ground, `=`
//! platform, `W` Wizard start, `S` spectre, `C` cauldron, `E` exit.
//! Objects rest on the bottom edge of their cell. Every surface is
//! one-way: you land on top and pass through from below.

pub const CELL_W: i32 = 8;
pub const CELL_H: i32 = 4;
pub const ROWS: usize = 11; // 44 px: the height of the view

pub const DOMAIN_1: [&str; ROWS] = [
    "                                        ",
    "                                        ",
    "                                        ",
    "                                        ",
    "                                        ",
    "                                        ",
    "             C                          ",
    "            ====        ====            ",
    "                                        ",
    " W           S        C    S      S   E ",
    "########  ########  ####################",
];

pub struct Level {
    rows: &'static [&'static str; ROWS],
}

impl Level {
    pub const fn new(rows: &'static [&'static str; ROWS]) -> Self {
        Level { rows }
    }

    pub fn rows(&self) -> &'static [&'static str; ROWS] {
        self.rows
    }

    pub fn width(&self) -> i32 {
        self.rows[0].len() as i32 * CELL_W
    }

    fn cell(&self, col: i32, row: i32) -> u8 {
        if col < 0 || row < 0 || row >= ROWS as i32 {
            return b' ';
        }
        *self.rows[row as usize].as_bytes().get(col as usize).unwrap_or(&b' ')
    }

    pub fn is_surface(&self, col: i32, row: i32) -> bool {
        matches!(self.cell(col, row), b'#' | b'=')
    }

    /// Is there a surface right below `feet` anywhere in pixel columns `x0..x1`?
    pub fn supported(&self, x0: i32, x1: i32, feet: i32) -> bool {
        feet.rem_euclid(CELL_H) == 0
            && (x0.div_euclid(CELL_W)..=(x1 - 1).div_euclid(CELL_W))
                .any(|c| self.is_surface(c, feet / CELL_H))
    }

    /// Like `supported`, but every cell under `x0..x1` must be a surface.
    pub fn solid(&self, x0: i32, x1: i32, feet: i32) -> bool {
        feet.rem_euclid(CELL_H) == 0
            && (x0.div_euclid(CELL_W)..=(x1 - 1).div_euclid(CELL_W))
                .all(|c| self.is_surface(c, feet / CELL_H))
    }

    /// Map objects as (symbol, x, bottom y), in pixels.
    pub fn objects(&self) -> impl Iterator<Item = (u8, i32, i32)> + '_ {
        self.rows.iter().enumerate().flat_map(|(r, row)| {
            row.bytes().enumerate().filter(|(_, b)| b"WSCE".contains(b)).map(move |(c, b)| {
                (b, c as i32 * CELL_W, (r as i32 + 1) * CELL_H)
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn domain_1_is_well_formed() {
        assert!(DOMAIN_1.iter().all(|r| r.len() == DOMAIN_1[0].len()));
        let l = Level::new(&DOMAIN_1);
        let count = |s| l.objects().filter(|o| o.0 == s).count();
        assert_eq!((count(b'W'), count(b'E')), (1, 1));
        assert!(DOMAIN_1.iter().flat_map(|r| r.bytes()).all(|b| b" #=WSCE".contains(&b)));
    }
}

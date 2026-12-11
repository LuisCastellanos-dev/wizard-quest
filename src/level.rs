//! The five domains, on six screens: the fifth domain, the Fortress of
//! Ring Zero, has a vestibule and the arena of The Proprietor. Each map
//! character is an 8×4 px cell: `#` floor, `=` floating platform. Row 10
//! is the floor line (y = 40 px). Enemies and cauldrons are placed in
//! pixels; every screen shares the start position and the door.

use crate::game::Kind;

pub const CELL_W: i32 = 8;
pub const CELL_H: i32 = 4;
pub const ROWS: usize = 11; // 44 px: the height of the screen; row 10 is the floor
pub const FLOOR_ROW: i32 = 10;

/// What a screen asks of the Wizard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    /// Take the cauldrons, clear the enemies, leave by the door.
    Quest,
    /// No enemies; the door is open. Ward (K) and Dash (X) are learned here.
    Vestibule,
    /// The Proprietor. No door: the fight ends the game.
    Arena,
}

pub struct Domain {
    pub name: &'static str,
    /// Id of the song that plays here (`music::by_id`).
    pub song: &'static str,
    /// Index of the background in `art::BACKGROUNDS`.
    pub art: usize,
    pub screen: Screen,
    pub map: [&'static str; ROWS],
    /// Enemy kind and top-left corner in pixels; feet rest on a surface.
    pub enemies: &'static [(Kind, i32, i32)],
    /// Top-left corner of each 5×5 cauldron, in pixels.
    pub cauldrons: &'static [(i32, i32)],
}

pub const DOMAINS: [Domain; 6] = [
    Domain {
        name: "Laguna del Carpintero",
        song: "theme",
        art: 0,
        screen: Screen::Quest,
        map: [
            "          ",
            "          ",
            "          ",
            "          ",
            "          ",
            "          ",
            "          ",
            "  ==  ==  ",
            "          ",
            "          ",
            "### ### ##",
        ],
        enemies: &[(Kind::Goblin, 50, 32)],
        cauldrons: &[(17, 22), (49, 22)],
    },
    Domain {
        name: "Playa Miramar",
        song: "theme",
        art: 1,
        screen: Screen::Quest,
        map: [
            "          ",
            "          ",
            "          ",
            "          ",
            "          ",
            "          ",
            "          ",
            "  ==      ",
            "      ==  ",
            "          ",
            "#### #####",
        ],
        enemies: &[(Kind::Goblin, 24, 32), (Kind::Orc, 63, 30)],
        cauldrons: &[(19, 22), (52, 26)],
    },
    Domain {
        name: "Forgotten Caverns",
        song: "caverns",
        art: 2,
        screen: Screen::Quest,
        map: [
            "          ",
            "          ",
            "          ",
            "          ",
            "          ",
            "          ",
            "     ==   ",
            "  ==      ",
            "       == ",
            "          ",
            "##########",
        ],
        enemies: &[(Kind::Orc, 26, 30), (Kind::Goblin, 60, 32)],
        cauldrons: &[(19, 22), (43, 18)],
    },
    Domain {
        name: "Hanging Pass",
        song: "theme",
        art: 3,
        screen: Screen::Quest,
        map: [
            "          ",
            "          ",
            "          ",
            "          ",
            "          ",
            "          ",
            "          ",
            "  == ==   ",
            "       == ",
            "          ",
            "### ### ##",
        ],
        enemies: &[(Kind::Goblin, 39, 32), (Kind::Orc, 67, 30)],
        cauldrons: &[(18, 22), (45, 22)],
    },
    Domain {
        name: "Fortress of Ring Zero",
        song: "theme",
        art: 4,
        screen: Screen::Vestibule,
        map: [
            "          ",
            "          ",
            "          ",
            "          ",
            "          ",
            "          ",
            "          ",
            "  == ==   ",
            "          ",
            "          ",
            "##########",
        ],
        enemies: &[],
        cauldrons: &[],
    },
    // The arena: the platforms leave an 8 px gap (x 32-39) to drop through.
    Domain {
        name: "Ring Zero: The Proprietor",
        song: "theme",
        art: 4,
        screen: Screen::Arena,
        map: [
            "          ",
            "          ",
            "          ",
            "          ",
            "          ",
            "          ",
            "          ",
            "  == ==   ",
            "          ",
            "          ",
            "##########",
        ],
        enemies: &[],
        cauldrons: &[],
    },
];

impl Domain {
    fn cell(&self, col: i32, row: i32) -> u8 {
        if col < 0 || row < 0 || row >= ROWS as i32 {
            return b' ';
        }
        *self.map[row as usize]
            .as_bytes()
            .get(col as usize)
            .unwrap_or(&b' ')
    }

    pub fn is_surface(&self, col: i32, row: i32) -> bool {
        matches!(self.cell(col, row), b'#' | b'=')
    }

    /// Is there a surface right below `feet` anywhere in pixel columns `x0..x1`?
    pub fn supported(&self, x0: i32, x1: i32, feet: i32) -> bool {
        self.supported_on(x0, x1, feet, true)
    }

    /// Same, but floating platforms count only if `platforms` is true: in
    /// the arena The Proprietor switches them off for a while.
    pub fn supported_on(&self, x0: i32, x1: i32, feet: i32, platforms: bool) -> bool {
        feet.rem_euclid(CELL_H) == 0
            && (platforms || feet / CELL_H == FLOOR_ROW)
            && (x0.div_euclid(CELL_W)..=(x1 - 1).div_euclid(CELL_W))
                .any(|c| self.is_surface(c, feet / CELL_H))
    }

    /// Does the pixel rectangle touch a surface cell or leave the screen
    /// sideways or upward? Only tests use it: in the game every surface is
    /// one-way, so nothing collides with platforms sideways.
    #[cfg(test)]
    pub fn blocks(&self, x: i32, y: i32, w: i32, h: i32) -> bool {
        if x < 0 || x + w > self.width() || y < 0 {
            return true;
        }
        (y.div_euclid(CELL_H)..=(y + h - 1).div_euclid(CELL_H)).any(|r| {
            (x.div_euclid(CELL_W)..=(x + w - 1).div_euclid(CELL_W)).any(|c| self.is_surface(c, r))
        })
    }

    pub fn width(&self) -> i32 {
        self.map[0].len() as i32 * CELL_W
    }

    /// Top-left corner of every surface cell in pixels, for drawing.
    pub fn surfaces(&self) -> impl Iterator<Item = (i32, i32)> + '_ {
        self.map.iter().enumerate().flat_map(|(r, row)| {
            row.bytes()
                .enumerate()
                .filter(|&(_, b)| b == b'#' || b == b'=')
                .map(move |(c, _)| (c as i32 * CELL_W, r as i32 * CELL_H))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_are_well_formed() {
        for d in &DOMAINS {
            assert!(d.map.iter().all(|r| r.len() == 10), "{}", d.name);
            assert!(d
                .map
                .iter()
                .flat_map(|r| r.bytes())
                .all(|b| b" #=".contains(&b)));
            assert!(
                d.map[FLOOR_ROW as usize].bytes().all(|b| b != b'='),
                "{}",
                d.name
            );
            assert!(
                d.map[..FLOOR_ROW as usize].iter().all(|r| !r.contains('#')),
                "{}",
                d.name
            );
        }
    }
}

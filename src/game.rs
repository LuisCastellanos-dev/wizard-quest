//! Game state and rules, with no I/O. Positions are in sixteenths of a
//! pixel so movement stays in integers.

use crate::level::Level;

pub const VIEW_W: i32 = 80;
pub const VIEW_H: i32 = 44; // 22 terminal rows

const SUB: i32 = 16;
const GRAVITY: i32 = 4;
const JUMP: i32 = 52; // ≈21 px high
const MAX_FALL: i32 = 64;
const WALK: i32 = 16; // 1 px per frame
const H: i32 = 16;
const HIT: (i32, i32) = (2, 10); // solid columns of the sprite

// Terminals do not report key releases: each press moves for a few
// frames, and keyboard auto-repeat keeps renewing them.
const HOLD_FIRST: u8 = 8;
const HOLD_REPEAT: u8 = 5;
const STRIDE_FRAMES: usize = 4; // walk pose changes every 4 px

pub const MAX_HP: u8 = 3;
pub const MAX_MANA: u8 = 10;
const CAULDRON_MANA: u8 = 3;
const INVULNERABLE: u16 = 45; // 1.5 s after taking damage
const BOLT_COOLDOWN: u16 = 12;
const BOLT_SPEED: i32 = 3;
const BOLT_RANGE: u16 = 11; // lifetime in frames: ~33 px, ends near the screen edge
const SPECTRE_STEP: u32 = 2; // one pixel every 2 frames: slow spectres
const SPECTRE_RANGE: i32 = 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Input {
    Left,
    Right,
    Jump,
    Fire,
    Pause,
    Restart,
    Quit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Playing,
    Paused,
    Won,
    GameOver,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    fn hits(&self, o: &Rect) -> bool {
        self.x < o.x + o.w && o.x < self.x + self.w && self.y < o.y + o.h && o.y < self.y + self.h
    }
}

pub struct Player {
    x: i32,
    y: i32,
    vy: i32,
    dir: i32,
    hold: u8,
    jump: bool,
    air: i32,
    stride: u32,
    /// 0 standing, 1 stride: alternates while walking, stride in the air.
    pub pose: usize,
    pub facing_left: bool,
}

impl Player {
    fn new(px: i32, py: i32) -> Self {
        Player { x: px * SUB, y: py * SUB, vy: 0, dir: 0, hold: 0, jump: false, air: 0, stride: 0, pose: 0, facing_left: false }
    }

    /// Top-left corner of the sprite, in pixels.
    pub fn pos(&self) -> (i32, i32) {
        (self.x.div_euclid(SUB), self.y.div_euclid(SUB))
    }

    fn hitbox(&self) -> Rect {
        let (x, y) = self.pos();
        Rect { x: x + HIT.0, y: y + 2, w: HIT.1 - HIT.0, h: H - 2 }
    }

    fn supported_at(&self, lvl: &Level, px: i32, feet: i32) -> bool {
        lvl.supported(px + HIT.0, px + HIT.1, feet)
    }

    pub fn grounded(&self, lvl: &Level) -> bool {
        let (px, py) = self.pos();
        self.vy >= 0 && self.y.rem_euclid(SUB) == 0 && self.supported_at(lvl, px, py + H)
    }

    fn press(&mut self, k: Input) {
        let d = match k {
            Input::Left => -1,
            Input::Right => 1,
            Input::Jump => return self.jump = true,
            _ => return,
        };
        self.hold = if self.dir == d && self.hold > 0 { self.hold.max(HOLD_REPEAT) } else { HOLD_FIRST };
        self.dir = d;
        self.facing_left = d < 0;
    }

    fn tick(&mut self, lvl: &Level) {
        let grounded = self.grounded(lvl);
        // Momentum: once airborne the Wizard keeps drifting the way he was
        // walking until he lands, even if key repeat stops (pressing Jump
        // interrupts the repeat of the arrow key). A press in the air steers.
        let step = if self.hold > 0 {
            self.hold -= 1;
            self.dir
        } else if grounded {
            0
        } else {
            self.air
        };
        self.air = if grounded && !self.jump { 0 } else { step };
        self.stride = if grounded && step != 0 { self.stride + 1 } else { 0 };
        self.pose = if !grounded { 1 } else { (self.stride as usize / STRIDE_FRAMES) % 2 };
        self.x = (self.x + step * WALK).clamp(0, (lvl.width() - HIT.1) * SUB);
        if self.jump && grounded {
            self.vy = -JUMP;
        }
        self.jump = false;
        if grounded && self.vy >= 0 {
            self.vy = 0;
            return;
        }
        self.vy = (self.vy + GRAVITY).min(MAX_FALL);
        let target = self.y + self.vy;
        if self.vy > 0 {
            // Falling: check every pixel crossed so surfaces are never skipped.
            let px = self.pos().0;
            for py in (self.y + SUB - 1).div_euclid(SUB)..=target.div_euclid(SUB) {
                if self.supported_at(lvl, px, py + H) {
                    self.y = py * SUB;
                    self.vy = 0;
                    return;
                }
            }
        }
        self.y = target;
    }
}

pub struct Spectre {
    pub x: i32,
    pub y: i32,
    home: i32,
    dir: i32,
}

impl Spectre {
    fn rect(&self) -> Rect {
        Rect { x: self.x, y: self.y, w: 8, h: 8 }
    }
}

pub struct Bolt {
    pub x: i32,
    pub y: i32,
    dir: i32,
    life: u16,
}

pub struct World {
    pub level: Level,
    pub player: Player,
    pub spectres: Vec<Spectre>,
    pub cauldrons: Vec<(i32, i32)>,
    pub bolt: Option<Bolt>,
    pub exit: (i32, i32),
    pub hp: u8,
    pub mana: u8,
    pub status: Status,
    invulnerable: u16,
    cooldown: u16,
    safe: (i32, i32),
    frame: u32,
}

impl World {
    pub fn new(level: Level) -> Self {
        let mut w = World {
            player: Player::new(0, 0),
            spectres: Vec::new(),
            cauldrons: Vec::new(),
            bolt: None,
            exit: (0, 0),
            hp: MAX_HP,
            mana: MAX_MANA,
            status: Status::Playing,
            invulnerable: 0,
            cooldown: 0,
            safe: (0, 0),
            frame: 0,
            level,
        };
        let objects: Vec<_> = w.level.objects().collect();
        for (kind, x, bottom) in objects {
            match kind {
                b'W' => w.safe = (x, bottom - H),
                b'S' => w.spectres.push(Spectre { x, y: bottom - 8, home: x, dir: -1 }),
                b'C' => w.cauldrons.push((x, bottom - 8)),
                _ => w.exit = (x, bottom - 12),
            }
        }
        w.player = Player::new(w.safe.0, w.safe.1);
        w
    }

    /// Horizontal camera offset: follows the Wizard, clamped to the level.
    pub fn camera(&self) -> i32 {
        (self.player.pos().0 + 6 - VIEW_W / 2).clamp(0, (self.level.width() - VIEW_W).max(0))
    }

    /// Blink while invulnerable.
    pub fn player_visible(&self) -> bool {
        self.invulnerable == 0 || (self.invulnerable / 3) % 2 == 0
    }

    pub fn press(&mut self, k: Input) {
        match (k, self.status) {
            (Input::Restart, Status::Won | Status::GameOver) => *self = World::new(Level::new(self.level.rows())),
            (Input::Pause, Status::Playing) => self.status = Status::Paused,
            (Input::Pause, Status::Paused) => self.status = Status::Playing,
            (Input::Fire, Status::Playing) => self.fire(),
            (_, Status::Playing) => self.player.press(k),
            _ => {}
        }
    }

    /// Arcane Bolt: free, with a cooldown, so the player is never stuck.
    fn fire(&mut self) {
        if self.cooldown > 0 || self.bolt.is_some() {
            return;
        }
        let (x, y) = self.player.pos();
        let dir = if self.player.facing_left { -1 } else { 1 };
        self.bolt = Some(Bolt { x: if dir > 0 { x + 12 } else { x - 4 }, y: y + 7, dir, life: BOLT_RANGE });
        self.cooldown = BOLT_COOLDOWN;
    }

    pub fn tick(&mut self) {
        if self.status != Status::Playing {
            return;
        }
        self.frame = self.frame.wrapping_add(1);
        self.cooldown = self.cooldown.saturating_sub(1);
        self.invulnerable = self.invulnerable.saturating_sub(1);
        self.player.tick(&self.level);
        // Safe point: standing with solid ground a full step on each side,
        // so a respawn never drops the Wizard straight back into a pit.
        let (px, py) = self.player.pos();
        if self.player.grounded(&self.level) && self.level.solid(px - 8, px + 20, py + H) {
            self.safe = (px, py);
        }

        if self.frame % SPECTRE_STEP == 0 {
            for s in &mut self.spectres {
                let next = s.x + s.dir;
                let edge = if s.dir > 0 { next + 7 } else { next };
                if (next - s.home).abs() > SPECTRE_RANGE || !self.level.supported(edge, edge + 1, s.y + 8) {
                    s.dir = -s.dir;
                } else {
                    s.x = next;
                }
            }
        }

        if let Some(b) = &mut self.bolt {
            b.x += b.dir * BOLT_SPEED;
            b.life -= 1;
            let r = Rect { x: b.x, y: b.y, w: 4, h: 2 };
            let before = self.spectres.len();
            self.spectres.retain(|s| !s.rect().hits(&r));
            if b.life == 0 || self.spectres.len() < before {
                self.bolt = None;
            }
        }

        let hit = self.player.hitbox();
        let mana = &mut self.mana;
        self.cauldrons.retain(|&(x, y)| {
            let taken = Rect { x, y, w: 8, h: 8 }.hits(&hit);
            if taken {
                *mana = (*mana + CAULDRON_MANA).min(MAX_MANA);
            }
            !taken
        });

        if self.player.pos().1 > VIEW_H {
            self.damage(); // fell off the map
            self.player = Player::new(self.safe.0, self.safe.1);
        } else if self.invulnerable == 0 && self.spectres.iter().any(|s| s.rect().hits(&hit)) {
            self.damage();
        }

        let (ex, ey) = self.exit;
        if self.status == Status::Playing && (Rect { x: ex, y: ey, w: 8, h: 12 }).hits(&hit) {
            self.status = Status::Won;
        }
    }

    fn damage(&mut self) {
        self.hp = self.hp.saturating_sub(1);
        self.invulnerable = INVULNERABLE;
        if self.hp == 0 {
            self.status = Status::GameOver;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::level::{DOMAIN_1, ROWS};

    const FLAT: [&str; ROWS] = [
        "                    ",
        "                    ",
        "                    ",
        "                    ",
        "                    ",
        "                    ",
        "                    ",
        "      ===           ",
        "                    ",
        " W                 E",
        "####################",
    ];

    fn world(map: &'static [&'static str; ROWS]) -> World {
        World::new(Level::new(map))
    }

    #[test]
    fn falls_and_lands_on_ground() {
        let mut w = world(&FLAT);
        w.player = Player::new(30, 0);
        (0..60).for_each(|_| w.tick());
        assert_eq!(w.player.pos(), (30, 24));
    }

    #[test]
    fn jumps_onto_platform_and_walks_off() {
        let mut w = world(&FLAT);
        w.player = Player::new(50, 24);
        w.press(Input::Jump);
        let mut top = i32::MAX;
        for _ in 0..60 {
            w.tick();
            top = top.min(w.player.pos().1);
        }
        assert!(top + 16 < 28, "the jump does not clear the platform");
        assert_eq!(w.player.pos(), (50, 12), "should end up on the platform");
        for _ in 0..30 {
            w.press(Input::Right);
            w.tick();
        }
        (0..60).for_each(|_| w.tick());
        assert_eq!(w.player.pos().1, 24, "walking off the edge drops to the ground");
    }

    #[test]
    fn jump_keeps_momentum_until_landing() {
        let mut w = world(&FLAT);
        w.press(Input::Right); // a single press, then Jump stops key repeat
        w.press(Input::Jump);
        let x0 = w.player.pos().0;
        (0..60).for_each(|_| w.tick());
        let drift = w.player.pos().0 - x0;
        assert!(drift >= 24, "drift {drift} px: the jump should arc forward");
        assert!(w.player.grounded(&w.level));
        let x1 = w.player.pos().0;
        (0..10).for_each(|_| w.tick());
        assert_eq!(w.player.pos().0, x1, "no sliding after landing");
    }

    #[test]
    fn walking_alternates_poses() {
        let mut w = world(&FLAT);
        let mut poses = Vec::new();
        for _ in 0..16 {
            w.press(Input::Right);
            w.tick();
            poses.push(w.player.pose);
        }
        assert!(poses.contains(&0) && poses.contains(&1), "{poses:?}");
        (0..10).for_each(|_| w.tick());
        assert_eq!(w.player.pose, 0, "standing still");
        w.press(Input::Jump);
        (0..3).for_each(|_| w.tick());
        assert_eq!(w.player.pose, 1, "stride pose in the air");
    }

    #[test]
    fn bolt_removes_spectre_and_cauldron_restores_mana() {
        let mut w = world(&DOMAIN_1);
        w.player = Player::new(80, 24);
        w.spectres = vec![Spectre { x: 110, y: 32, home: 110, dir: -1 }];
        w.press(Input::Fire);
        (0..10).for_each(|_| w.tick());
        assert!(w.spectres.is_empty() && w.bolt.is_none());
        w.mana = 5;
        let (cx, cy) = w.cauldrons[0];
        w.player = Player::new(cx, cy - 8);
        w.tick();
        assert_eq!(w.mana, 8);
    }

    #[test]
    fn pits_and_spectres_cost_hp_until_game_over() {
        let mut w = world(&DOMAIN_1);
        w.player = Player::new(64, 0); // above the first pit
        (0..80).for_each(|_| w.tick());
        assert_eq!((w.hp, w.player.pos().1), (2, w.safe.1));
        w.invulnerable = 0;
        w.hp = 1;
        let s = &w.spectres[0];
        w.player = Player::new(s.x - 2, s.y - 8);
        w.tick();
        assert_eq!(w.status, Status::GameOver);
        w.press(Input::Restart);
        assert_eq!((w.status, w.hp), (Status::Playing, MAX_HP));
    }

    /// GDD P1 exit criterion: domain 1 can be finished without getting stuck
    /// by a simple autopilot (walk right, cast, jump before a pit).
    #[test]
    fn domain_1_is_completable() {
        let mut w = world(&DOMAIN_1);
        for _ in 0..3000 {
            if w.status != Status::Playing {
                break;
            }
            let (x, feet) = (w.player.pos().0, w.player.pos().1 + 16);
            w.press(Input::Right);
            w.press(Input::Fire);
            if !w.level.supported(x + HIT.1 + 4, x + HIT.1 + 6, feet) {
                w.press(Input::Jump);
            }
            w.tick();
        }
        assert_eq!(w.status, Status::Won, "hp={} pos={:?}", w.hp, w.player.pos());
        assert_eq!(w.hp, MAX_HP, "the autopilot should take no damage");
    }
}

//! Game state and rules, with no I/O. The Wizard and enemies move in
//! sixteenths of a pixel so movement stays in integers; everything is
//! deterministic except decorative ambient creatures.

use crate::boss::{Boss, Struck};
use crate::level::{Domain, Screen, DOMAINS};

pub const VIEW_W: i32 = 80;
pub const VIEW_H: i32 = 44; // 22 terminal rows

pub const SUB: i32 = 16;
const GRAVITY: i32 = 4; // sub/tick²
pub const JUMP: i32 = 52; // sub/tick
const MAX_FALL: i32 = 64; // 4 px/tick
const WALK: i32 = 16; // 1 px/tick
pub const H: i32 = 16;
pub const HIT: (i32, i32) = (2, 10); // solid columns of the 12 px sprite
/// Columns that must be over a surface to stand: the middle of the feet.
/// The whole hitbox would let the Wizard stand on one pixel of a ledge,
/// looking suspended in the air, and walk across one-cell pits.
pub const FEET: (i32, i32) = (4, 6);

// Terminals do not report key releases: each press moves for a few
// frames, and keyboard auto-repeat keeps renewing them.
const HOLD_FIRST: u8 = 8;
const HOLD_REPEAT: u8 = 5;
const STRIDE_FRAMES: usize = 4; // walk pose changes every 4 px

pub const START: (i32, i32) = (2, 24);
pub const DOOR: (i32, i32) = (72, 32);
pub const START_LIVES: u8 = 3;
const INVULNERABLE: u8 = 30; // 1 s of blinking after losing a life
const FIRE_POOL: usize = 2;
const FIRE_COOLDOWN: u8 = 7;
const FIRE_TTL: u8 = 25; // 25 ticks × 3 px = 75 px of range
const FIRE_STEPS: i32 = 3; // px per tick, one at a time
pub const STAR_COUNT: usize = 20;
// Learned in the vestibule of Ring Zero.
pub const WARD_TICKS: u8 = 12; // 0.4 s shielded from shots and contact
pub const WARD_COOLDOWN: u8 = 100;
pub const DASH_TICKS: u8 = 4;
pub const DASH_COOLDOWN: u8 = 45;
pub const DASH_SPEED: i32 = 40; // 2.5 px/tick, no protection

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Input {
    Left,
    Right,
    Jump,
    Fire,
    Ward,
    Dash,
    Pause,
    Restart,
    /// Enter: leaves the title screen.
    Start,
    Domain(usize),
    Quit,
}

/// Sound effects the game asks for, one bit each, in the order of
/// `music::EFFECTS`. The world only sets them; `main` hands them to the
/// sound thread and clears them.
pub mod sfx {
    pub const FIRE: u32 = 1 << 0;
    pub const HIT: u32 = 1 << 1;
    pub const SHIELD: u32 = 1 << 2;
    pub const LOCK: u32 = 1 << 3;
    pub const CAULDRON: u32 = 1 << 4;
    pub const BOSS_HURT: u32 = 1 << 5;
    pub const OUCH: u32 = 1 << 6;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    /// The title screen: the world waits, its clock runs for the animation.
    Title,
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
    pub fn hits(&self, o: &Rect) -> bool {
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
    /// False while The Proprietor has the floating platforms switched off.
    pub solid: bool,
    pub dash: u8,
    pub dash_cd: u8,
    dash_dir: i32,
}

impl Player {
    pub fn new(px: i32, py: i32) -> Self {
        Player {
            x: px * SUB,
            y: py * SUB,
            vy: 0,
            dir: 0,
            hold: 0,
            jump: false,
            air: 0,
            stride: 0,
            pose: 0,
            facing_left: false,
            solid: true,
            dash: 0,
            dash_cd: 0,
            dash_dir: 1,
        }
    }

    /// Top-left corner of the sprite, in pixels.
    pub fn pos(&self) -> (i32, i32) {
        (self.x.div_euclid(SUB), self.y.div_euclid(SUB))
    }

    fn hitbox(&self) -> Rect {
        let (x, y) = self.pos();
        Rect {
            x: x + HIT.0,
            y,
            w: HIT.1 - HIT.0,
            h: H,
        }
    }

    fn supported_at(&self, lvl: &Domain, px: i32, feet: i32) -> bool {
        lvl.supported_on(px + FEET.0, px + FEET.1, feet, self.solid)
    }

    /// Free Passage: a short burst the way he faces. It moves him, it does
    /// not protect him.
    fn dash(&mut self) {
        if self.dash_cd == 0 {
            self.dash = DASH_TICKS;
            self.dash_cd = DASH_COOLDOWN;
            self.dash_dir = if self.facing_left { -1 } else { 1 };
        }
    }

    pub fn grounded(&self, lvl: &Domain) -> bool {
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
        self.hold = if self.dir == d && self.hold > 0 {
            self.hold.max(HOLD_REPEAT)
        } else {
            HOLD_FIRST
        };
        self.dir = d;
        self.facing_left = d < 0;
    }

    fn tick(&mut self, lvl: &Domain) {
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
        self.stride = if grounded && step != 0 {
            self.stride + 1
        } else {
            0
        };
        self.pose = if !grounded {
            1
        } else {
            (self.stride as usize / STRIDE_FRAMES) % 2
        };
        self.dash_cd = self.dash_cd.saturating_sub(1);
        let dx = if self.dash > 0 {
            self.dash -= 1;
            self.dash_dir * DASH_SPEED
        } else {
            step * WALK
        };
        self.x = (self.x + dx).clamp(0, (lvl.width() - HIT.1) * SUB);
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Goblin,
    Orc,
}

impl Kind {
    pub fn size(self) -> (i32, i32) {
        match self {
            Kind::Goblin => (8, 8),
            Kind::Orc => (8, 10),
        }
    }
    fn hp(self) -> u8 {
        match self {
            Kind::Goblin => 1,
            Kind::Orc => 2,
        }
    }
    fn speed(self) -> i32 {
        match self {
            Kind::Goblin => 8, // 0.5 px/tick
            Kind::Orc => 4,    // 0.25 px/tick
        }
    }
}

pub struct Enemy {
    pub kind: Kind,
    x: i32,
    pub y: i32,
    pub dir: i32,
    pub hp: u8,
    /// Right edge of its patrol, in pixels.
    limit: i32,
}

impl Enemy {
    pub fn new(kind: Kind, x: i32, y: i32, dir: i32, limit: i32) -> Self {
        Enemy {
            kind,
            x: x * SUB,
            y,
            dir,
            hp: kind.hp(),
            limit,
        }
    }
    pub fn x(&self) -> i32 {
        self.x.div_euclid(SUB)
    }
    fn rect(&self) -> Rect {
        let (w, h) = self.kind.size();
        Rect {
            x: self.x(),
            y: self.y,
            w,
            h,
        }
    }
    /// Patrol: turn at the screen edge and where the front foot would leave
    /// the ground (ledge detection). Floating platforms do not block
    /// enemies: they walk in front of the low ones.
    fn patrol(&mut self, dom: &Domain) {
        let (w, h) = self.kind.size();
        let nx = self.x + self.dir * self.kind.speed();
        let x = nx.div_euclid(SUB);
        let front = if self.dir > 0 { x + w - 1 } else { x };
        let edge = x < 0 || x + w > self.limit;
        if edge || !dom.supported(front, front + 1, self.y + h) {
            self.dir = -self.dir;
        } else {
            self.x = nx;
        }
    }
}

#[derive(Clone, Copy, Default)]
pub struct Fireball {
    pub x: i32,
    pub y: i32,
    pub dir: i32,
    pub ttl: u8,
    /// Where it was cast: the trail never reaches behind the hand.
    pub origin: i32,
}

/// xorshift32: same seed, same sequence on every machine.
pub fn rng(s: &mut u32) -> u32 {
    if *s == 0 {
        *s = 0x9e37_79b9; // 0 would only ever produce 0
    }
    *s ^= *s << 13;
    *s ^= *s >> 17;
    *s ^= *s << 5;
    *s
}

const SINE32: [i32; 32] = [
    0, 12, 24, 36, 45, 53, 59, 63, 64, 63, 59, 53, 45, 36, 24, 12, 0, -12, -24, -36, -45, -53, -59,
    -63, -64, -63, -59, -53, -45, -36, -24, -12,
];

/// Smooth back-and-forth offset from -amp to amp pixels; one full cycle
/// lasts 32 × div ticks, and phase (0-31) shifts where it starts.
pub fn wave(t: u32, div: u32, phase: u32, amp: i32) -> i32 {
    SINE32[((t / div + phase) % 32) as usize] * amp / 64
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct Star {
    pub x: i32,
    pub y: i32,
    pub period: u32,
    pub phase: u32,
}

/// The same domain always gets the same sky; nothing is stored.
pub fn stars(d: usize) -> [Star; STAR_COUNT] {
    let mut r = 0x51ca + d as u32 * 7919;
    let mut sky = [Star::default(); STAR_COUNT];
    for s in &mut sky {
        let period = 24 + rng(&mut r) % 48;
        let x = (rng(&mut r) % 80) as i32;
        let y = (rng(&mut r) % 14) as i32;
        *s = Star {
            x,
            y,
            period,
            phase: rng(&mut r) % period,
        };
    }
    sky
}

/// Decorative creatures of Playa Miramar. They use their own random
/// generator and finer fixed point (1/256 px), so they can never change
/// how the game plays.
pub struct Ambient {
    rng: u32,
    pub gull_x: i32,
    pub gull_y: i32,
    pub flap: u8,
    pub crab_x: i32,
    crab_dir: i32,
    pub crab_pause: u8,
    pub rac_x: i32,
    pub rac_dir: i32,
    pub rac_pause: u8,
}

pub const ASUB: i32 = 256;

impl Ambient {
    fn new(d: usize) -> Self {
        Ambient {
            rng: 0xa31c + d as u32,
            gull_x: 78 * ASUB,
            gull_y: 8 * ASUB,
            flap: 0,
            crab_x: 12 * ASUB,
            crab_dir: 1,
            crab_pause: 0,
            rac_x: 20 * ASUB,
            rac_dir: 1,
            rac_pause: 0,
        }
    }

    /// Walk inside `lo..hi` px, turn at the ends, and now and then rest.
    fn walk(x: &mut i32, dir: &mut i32, pause: &mut u8, lo: i32, hi: i32, speed: i32, r: &mut u32) {
        if *pause > 0 {
            *pause -= 1;
            return;
        }
        let n = *x + *dir * speed;
        if n < lo * ASUB || n > hi * ASUB {
            *dir = -*dir;
        } else {
            *x = n;
        }
        if rng(r).is_multiple_of(90) {
            *pause = 20 + (rng(r) % 30) as u8;
        }
    }

    fn step(&mut self) {
        self.gull_x -= ASUB;
        if self.gull_x < -7 * ASUB {
            self.gull_x = 80 * ASUB;
        }
        if self.flap > 0 {
            self.flap -= 1;
            self.gull_y -= ASUB / 6;
        } else {
            self.gull_y += ASUB / 12;
            if rng(&mut self.rng).is_multiple_of(60) {
                self.flap = 18;
            }
        }
        self.gull_y = self.gull_y.clamp(5 * ASUB, 15 * ASUB);
        let r = &mut self.rng;
        Self::walk(
            &mut self.crab_x,
            &mut self.crab_dir,
            &mut self.crab_pause,
            4,
            16,
            ASUB / 2,
            r,
        );
        Self::walk(
            &mut self.rac_x,
            &mut self.rac_dir,
            &mut self.rac_pause,
            18,
            24,
            ASUB / 4,
            r,
        );
    }
}

pub struct World {
    pub d: usize,
    pub t: u32,
    pub player: Player,
    pub enemies: Vec<Enemy>,
    pub fireballs: [Fireball; FIRE_POOL],
    pub taken: [bool; 2],
    pub lives: u8,
    /// Lives on entering the screen: a retry in the arena starts with these.
    pub entry_lives: u8,
    pub status: Status,
    pub sky: [Star; STAR_COUNT],
    pub ambient: Ambient,
    /// Only in the arena.
    pub boss: Option<Boss>,
    pub ward: u8,
    pub ward_cd: u8,
    /// `sfx` bits raised since `main` last took them.
    pub sounds: u32,
    invulnerable: u8,
    cooldown: u8,
}

impl World {
    pub fn new(d: usize) -> Self {
        World {
            d,
            t: 0,
            player: Player::new(START.0, START.1),
            enemies: DOMAINS[d]
                .enemies
                .iter()
                .map(|&(kind, x, y)| Enemy::new(kind, x, y, -1, DOMAINS[d].width()))
                .collect(),
            fireballs: [Fireball::default(); FIRE_POOL],
            taken: [false; 2],
            lives: START_LIVES,
            entry_lives: START_LIVES,
            status: Status::Playing,
            sky: stars(d),
            ambient: Ambient::new(d),
            boss: (DOMAINS[d].screen == Screen::Arena).then(Boss::new),
            ward: 0,
            ward_cd: 0,
            sounds: 0,
            invulnerable: 0,
            cooldown: 0,
        }
    }

    pub fn domain(&self) -> &'static Domain {
        &DOMAINS[self.d]
    }

    /// Blink while invulnerable: visible 2 of every 4 ticks.
    pub fn player_visible(&self) -> bool {
        self.invulnerable == 0 || self.t % 4 < 2
    }

    /// The title screen, in front of the first domain.
    pub fn title() -> Self {
        let mut w = World::new(0);
        w.status = Status::Title;
        w
    }

    /// Enter screen `d` carrying `lives`.
    fn enter(&mut self, d: usize, lives: u8) {
        *self = World::new(d);
        (self.lives, self.entry_lives) = (lives, lives);
    }

    pub fn spells(&self) -> bool {
        self.domain().screen != Screen::Quest
    }

    pub fn press(&mut self, k: Input) {
        match (k, self.status) {
            (Input::Restart, Status::Won) => *self = World::title(), // play again from the start
            (Input::Fire | Input::Start, Status::Title) => self.status = Status::Playing,
            (Input::Restart, Status::Title) => {}
            // The checkpoint: a retry in the arena keeps domains I-IV and
            // the lives the Wizard came in with.
            (Input::Restart, _) if self.boss.is_some() => self.enter(self.d, self.entry_lives),
            (Input::Restart, _) => *self = World::new(self.d),
            (Input::Domain(d), _) if d < DOMAINS.len() => *self = World::new(d),
            (Input::Pause, Status::Playing) => self.status = Status::Paused,
            (Input::Pause, Status::Paused) => self.status = Status::Playing,
            (Input::Fire, Status::Playing) => self.fire(),
            (Input::Ward, Status::Playing) if self.spells() && self.ward_cd == 0 => {
                (self.ward, self.ward_cd) = (WARD_TICKS, WARD_COOLDOWN)
            }
            (Input::Dash, Status::Playing) if self.spells() => self.player.dash(),
            (Input::Ward | Input::Dash | Input::Start, _) => {}
            (_, Status::Playing) => self.player.press(k),
            _ => {}
        }
    }

    /// Cast from the hand: free, limited by a cooldown and a pool of two.
    fn fire(&mut self) {
        if self.cooldown > 0 {
            return;
        }
        let (x, y) = self.player.pos();
        let dir = if self.player.facing_left { -1 } else { 1 };
        if let Some(f) = self.fireballs.iter_mut().find(|f| f.ttl == 0) {
            let fx = if dir > 0 { x + 12 } else { x - 3 };
            *f = Fireball {
                x: fx,
                y: y + 8,
                dir,
                ttl: FIRE_TTL,
                origin: fx,
            };
            self.cooldown = FIRE_COOLDOWN;
            self.sounds |= sfx::FIRE;
        }
    }

    /// A hit from an enemy or a shot; nothing while blinking or warded.
    fn hurt(&mut self) {
        if self.invulnerable == 0 && self.ward == 0 {
            self.lose_life();
        }
    }

    fn lose_life(&mut self) {
        self.sounds |= sfx::OUCH;
        self.lives = self.lives.saturating_sub(1);
        self.invulnerable = INVULNERABLE;
        if self.lives == 0 {
            self.status = Status::GameOver;
        }
    }

    pub fn tick(&mut self) {
        if matches!(self.status, Status::Won | Status::Title) {
            self.t = self.t.wrapping_add(1); // the world keeps breathing: stars twinkle
            return;
        }
        if self.status != Status::Playing {
            return;
        }
        let dom = self.domain();
        self.t = self.t.wrapping_add(1);
        if self.d == 1 {
            self.ambient.step();
        }
        self.invulnerable = self.invulnerable.saturating_sub(1);
        self.cooldown = self.cooldown.saturating_sub(1);
        self.ward = self.ward.saturating_sub(1);
        self.ward_cd = self.ward_cd.saturating_sub(1);
        self.player.solid = self.boss.as_ref().is_none_or(|b| b.platforms_off == 0);
        self.player.tick(dom);

        if self.player.pos().1 >= VIEW_H {
            self.lose_life(); // fell below the screen
            self.player = Player::new(START.0, START.1);
        }

        let body = self.player.hitbox();
        let mut touched = false;
        for e in self.enemies.iter_mut().filter(|e| e.hp > 0) {
            e.patrol(dom);
            touched |= e.rect().hits(&body);
        }
        if touched {
            self.hurt();
        }

        for f in self.fireballs.iter_mut().filter(|f| f.ttl > 0) {
            f.ttl -= 1;
            for _ in 0..FIRE_STEPS {
                f.x += f.dir;
                // Platforms are one-way for fireballs too: only the screen
                // edge stops them. Low platforms used to swallow every cast
                // aimed under them (the Hanging Pass bridge).
                if f.x < 0 || f.x + 3 > dom.width() {
                    f.ttl = 0;
                    break;
                }
                let r = Rect {
                    x: f.x,
                    y: f.y,
                    w: 3,
                    h: 3,
                };
                // Locks first, then minions, then the boss himself.
                if self.boss.as_mut().is_some_and(|b| b.strike_lock(&r)) {
                    self.sounds |= sfx::LOCK;
                    f.ttl = 0;
                    break;
                }
                if let Some(e) = self
                    .enemies
                    .iter_mut()
                    .find(|e| e.hp > 0 && e.rect().hits(&r))
                {
                    e.hp -= 1;
                    self.sounds |= sfx::HIT;
                    f.ttl = 0;
                    break;
                }
                if let Some(s) = self.boss.as_mut().and_then(|b| b.strike_body(&r)) {
                    self.sounds |= match s {
                        Struck::Shield => sfx::SHIELD,
                        _ => sfx::BOSS_HURT,
                    };
                    f.ttl = 0;
                    if matches!(s, Struck::NextPhase | Struck::Defeated) {
                        self.enemies.clear();
                    }
                    break;
                }
            }
        }

        if let Some(b) = &mut self.boss {
            if b.defeated() {
                self.fireballs = [Fireball::default(); FIRE_POOL];
                self.status = Status::Won;
                return;
            }
            let shot = b.tick(body, self.player.pos().0, &mut self.enemies);
            if shot || Boss::body().hits(&body) {
                self.hurt();
            }
            return; // no cauldrons and no door in the arena
        }

        for (i, &(x, y)) in dom.cauldrons.iter().enumerate() {
            if !self.taken[i] && (Rect { x, y, w: 5, h: 5 }).hits(&body) {
                self.taken[i] = true;
                self.sounds |= sfx::CAULDRON;
            }
        }

        // The door opens only when its domain is free.
        let free = self.taken[..dom.cauldrons.len()].iter().all(|&t| t)
            && self.enemies.iter().all(|e| e.hp == 0);
        if free
            && (Rect {
                x: DOOR.0,
                y: DOOR.1,
                w: 8,
                h: 8,
            })
            .hits(&body)
        {
            self.enter(self.d + 1, self.lives);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::boss;

    /// Highest point reached by a standing jump, in px above the feet.
    fn jump_height() -> i32 {
        let mut w = World::new(2);
        let y0 = w.player.pos().1;
        w.press(Input::Jump);
        let mut top = y0;
        for _ in 0..60 {
            w.tick();
            top = top.min(w.player.pos().1);
        }
        assert_eq!(w.player.pos().1, y0, "lands where it started");
        y0 - top
    }

    #[test]
    fn jump_height_matches_the_design_manual() {
        assert_eq!(jump_height(), 20);
    }

    #[test]
    fn start_is_clear_and_on_the_floor() {
        for d in &DOMAINS {
            assert!(
                !d.blocks(START.0 + HIT.0, START.1, HIT.1 - HIT.0, H),
                "{}",
                d.name
            );
            assert!(
                d.supported(START.0 + FEET.0, START.0 + FEET.1, START.1 + H),
                "{}",
                d.name
            );
        }
    }

    #[test]
    fn platforms_and_cauldrons_are_within_reach() {
        let reach = jump_height();
        for d in &DOMAINS {
            for (_, y) in d.surfaces() {
                assert!(40 - y <= reach, "{}: platform at y={y}", d.name);
            }
            for &(_, y) in d.cauldrons {
                // The Wizard's head must reach the cauldron from the floor.
                assert!(40 - H - reach < y + 5, "{}: cauldron at y={y}", d.name);
            }
        }
    }

    #[test]
    fn enemies_never_leave_their_ground() {
        for d in 0..DOMAINS.len() {
            let mut w = World::new(d);
            w.player = Player::new(START.0, -200); // out of the way
            let start: Vec<i32> = w.enemies.iter().map(|e| e.y).collect();
            for _ in 0..1000 {
                for e in &mut w.enemies {
                    e.patrol(&DOMAINS[d]);
                    let (wd, h) = e.kind.size();
                    assert!(
                        DOMAINS[d].supported(e.x(), e.x() + wd, e.y + h),
                        "{} {:?}",
                        DOMAINS[d].name,
                        e.kind
                    );
                }
            }
            assert_eq!(w.enemies.iter().map(|e| e.y).collect::<Vec<_>>(), start);
        }
    }

    #[test]
    fn jump_keeps_momentum_until_landing() {
        let mut w = World::new(2);
        w.press(Input::Right); // a single press, then Jump stops key repeat
        w.press(Input::Jump);
        let x0 = w.player.pos().0;
        (0..60).for_each(|_| w.tick());
        let drift = w.player.pos().0 - x0;
        assert!(drift >= 16, "drift {drift} px: the jump should arc forward");
        let x1 = w.player.pos().0;
        (0..10).for_each(|_| w.tick());
        assert_eq!(w.player.pos().0, x1, "no sliding after landing");
    }

    #[test]
    fn walking_alternates_poses() {
        let mut w = World::new(2);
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
    fn fireballs_are_bounded_and_hit_points_count() {
        let mut w = World::new(2); // Forgotten Caverns: orc first, then goblin
        w.player = Player::new(14, 24);
        let mut most = 0;
        for _ in 0..200 {
            w.press(Input::Fire);
            w.tick();
            most = most.max(w.fireballs.iter().filter(|f| f.ttl > 0).count());
        }
        assert!(most <= FIRE_POOL);
        assert!(
            w.enemies.iter().all(|e| e.hp == 0),
            "both enemies fall to fireballs"
        );
    }

    #[test]
    fn pit_costs_a_life_and_returns_to_start() {
        let mut w = World::new(0); // Laguna: pit at x 24..31, under a platform
        w.player = Player::new(22, 26); // already below the platform top
        (0..60).for_each(|_| w.tick());
        assert_eq!(w.lives, START_LIVES - 1);
        assert_eq!(w.player.pos(), START);
    }

    #[test]
    fn walking_into_a_pit_falls_and_ledges_need_the_feet() {
        let mut w = World::new(1); // Playa Miramar: one-cell pit at x 32..39
        w.enemies.clear();
        w.player = Player::new(20, 24);
        for _ in 0..30 {
            w.press(Input::Right);
            w.tick();
        }
        assert_eq!(
            w.lives,
            START_LIVES - 1,
            "a one-cell pit swallows the Wizard"
        );
        // Hanging Pass: the platform at x 16..31 cannot hold him by its last pixel.
        let mut w = World::new(3);
        w.player = Player::new(28, 12);
        w.tick();
        assert!(!w.player.grounded(&DOMAINS[3]));
        w.player = Player::new(26, 12);
        assert!(
            w.player.grounded(&DOMAINS[3]),
            "feet over the platform: standing"
        );
    }

    #[test]
    fn fireballs_fly_under_the_bridge() {
        let mut w = World::new(3); // Hanging Pass: orc behind the low bridge end
        w.enemies.retain(|e| e.kind == Kind::Orc);
        w.player = Player::new(52, 24);
        w.press(Input::Fire);
        (0..10).for_each(|_| w.tick());
        assert_eq!(
            w.enemies[0].hp, 1,
            "the fireball crosses the platform and hits"
        );
    }

    #[test]
    fn door_opens_only_when_the_domain_is_free() {
        let mut w = World::new(1);
        w.player = Player::new(DOOR.0 - 2, 24);
        w.tick();
        assert_eq!(w.d, 1, "sealed while enemies and cauldrons remain");
        w.lives = 2;
        w.taken = [true; 2];
        w.enemies.iter_mut().for_each(|e| e.hp = 0);
        w.player = Player::new(DOOR.0 - 2, 24);
        w.tick();
        assert_eq!((w.d, w.lives), (2, 2), "next domain keeps the lives left");
        let mut hall = World::new(4);
        hall.lives = 1;
        hall.player = Player::new(DOOR.0 - 2, 24);
        hall.tick();
        assert_eq!((hall.d, hall.lives), (5, 1), "the vestibule door is open");
        assert_eq!(hall.entry_lives, 1);
    }

    #[test]
    fn sky_is_deterministic() {
        assert_eq!(stars(1), stars(1));
        assert_ne!(stars(1), stars(2));
    }

    /// Every enemy can be hit by a fireball cast while standing on the
    /// floor somewhere. With `platforms_and_cauldrons_are_within_reach` and
    /// `door_opens_only_when_the_domain_is_free`, no domain is unwinnable.
    #[test]
    fn every_enemy_can_be_hit_from_the_floor() {
        for (d, dom) in DOMAINS.iter().enumerate() {
            for target in 0..dom.enemies.len() {
                let hit = (0..=VIEW_W - HIT.1)
                    .filter(|&x| dom.supported(x + FEET.0, x + FEET.1, 40))
                    .any(|x| {
                        let mut w = World::new(d);
                        w.enemies[target].hp = 99;
                        for _ in 0..300 {
                            w.lives = START_LIVES;
                            w.player = Player::new(x, 24);
                            w.player.facing_left = w.enemies[target].x() < x;
                            w.press(Input::Fire);
                            w.tick();
                            if w.enemies[target].hp < 99 {
                                return true;
                            }
                        }
                        false
                    });
                assert!(
                    hit,
                    "{}: {:?} cannot be hit",
                    dom.name, dom.enemies[target].0
                );
            }
        }
    }

    // ------------------------------------------------- Ring Zero and the arena

    const ARENA: usize = 5;

    /// Everything that decides how the fight goes on.
    fn snapshot(w: &World) -> impl PartialEq + std::fmt::Debug {
        (
            (w.t, w.lives, w.ward, w.ward_cd, w.status),
            (w.player.pos(), w.player.dash, w.player.dash_cd),
            w.boss.clone(),
            w.enemies
                .iter()
                .map(|e| (e.x, e.y, e.hp))
                .collect::<Vec<_>>(),
            w.fireballs.map(|f| (f.x, f.y, f.ttl)),
        )
    }

    #[test]
    fn ward_and_dash_are_learned_in_ring_zero() {
        let mut w = World::new(0);
        w.press(Input::Ward);
        w.press(Input::Dash);
        assert_eq!((w.ward, w.player.dash), (0, 0), "not before Ring Zero");
        for d in [4, ARENA] {
            let mut w = World::new(d);
            w.press(Input::Ward);
            w.press(Input::Dash);
            assert_eq!((w.ward, w.player.dash), (WARD_TICKS, DASH_TICKS));
        }
    }

    #[test]
    fn ward_blocks_hits_until_it_fades() {
        let mut w = World::new(ARENA);
        w.press(Input::Ward);
        w.hurt();
        assert_eq!(w.lives, START_LIVES);
        for _ in 0..WARD_TICKS {
            w.tick();
        }
        w.press(Input::Ward); // still cooling down
        assert_eq!(w.ward, 0);
        w.hurt();
        w.hurt(); // blinking
        assert_eq!(w.lives, START_LIVES - 1);
    }

    #[test]
    fn dash_moves_fast_but_does_not_protect() {
        let mut w = World::new(ARENA);
        let x = w.player.x;
        w.press(Input::Dash);
        w.tick();
        assert_eq!(w.player.x - x, DASH_SPEED);
        let cd = w.player.dash_cd;
        w.press(Input::Dash);
        w.tick();
        assert_eq!(w.player.dash_cd, cd - 1, "the cooldown is not reset");
        w.hurt();
        assert_eq!(w.lives, START_LIVES - 1);
    }

    #[test]
    fn switched_off_platforms_drop_the_wizard() {
        let mut w = World::new(ARENA);
        w.player = Player::new(20, 12); // on the left platform
        w.tick();
        assert!(w.player.grounded(w.domain()));
        w.boss.as_mut().unwrap().platforms_off = 10;
        for _ in 0..30 {
            w.tick();
        }
        assert_eq!(w.player.pos().1, 24, "down on the floor");
    }

    #[test]
    fn the_wizard_drops_through_the_gap_between_the_platforms() {
        let mut w = World::new(ARENA);
        w.player = Player::new(26, 12); // feet at x 30-31, edge of the left platform
        w.tick();
        assert!(w.player.grounded(w.domain()));
        w.press(Input::Right);
        for _ in 0..40 {
            w.tick();
        }
        assert_eq!(w.player.pos().1, 24, "fell through the 8 px gap");
    }

    #[test]
    fn touching_the_proprietor_hurts() {
        let mut w = World::new(ARENA);
        w.player = Player::new(boss::AT.0 - 6, 24);
        w.tick();
        assert_eq!(w.lives, START_LIVES - 1);
    }

    /// A whole fight on the real world, twice with the same keys: the same
    /// fight both times, and fireballs from the start win it.
    #[test]
    fn the_fight_is_deterministic_and_winnable() {
        let mut a = World::new(ARENA);
        let mut b = World::new(ARENA);
        let mut won = false;
        for t in 0..20_000u32 {
            for w in [&mut a, &mut b] {
                w.lives = START_LIVES; // only the outcome of the boss matters here
                w.press(Input::Fire);
                if t % 97 == 0 {
                    w.press(Input::Ward);
                }
                if t % 50 == 0 {
                    w.press(Input::Jump);
                }
                w.tick();
                assert!(w.fireballs.iter().filter(|f| f.ttl > 0).count() <= FIRE_POOL);
                assert!(w.enemies.iter().filter(|e| e.hp > 0).count() <= boss::MAX_MINIONS);
            }
            assert_eq!(snapshot(&a), snapshot(&b), "tick {t}");
            if a.status == Status::Won {
                won = true;
                break;
            }
        }
        assert!(won, "the boss can be beaten");
        assert!(a.boss.as_ref().unwrap().defeated());
    }

    #[test]
    fn a_retry_resets_the_boss_and_keeps_the_entry_lives() {
        let mut w = World::new(4);
        w.lives = 2;
        w.player = Player::new(DOOR.0 - 2, 24);
        w.tick();
        assert_eq!((w.d, w.lives), (ARENA, 2));
        w.boss = Some(Boss::at_phase(3));
        while w.status != Status::GameOver {
            w.invulnerable = 0;
            w.hurt();
        }
        let t = w.t;
        w.tick();
        assert_eq!(w.t, t, "nothing moves after the defeat");
        w.press(Input::Restart);
        assert_eq!((w.d, w.lives, w.status), (ARENA, 2, Status::Playing));
        assert_eq!(w.boss, Some(Boss::new()));
    }

    #[test]
    fn the_world_asks_for_its_sounds() {
        let mut w = World::new(0);
        w.press(Input::Fire);
        assert_eq!(w.sounds, sfx::FIRE);
        w.sounds = 0;
        let (cx, cy) = DOMAINS[0].cauldrons[0];
        w.player = Player::new(cx - 4, cy - 2);
        w.tick();
        assert_ne!(w.sounds & sfx::CAULDRON, 0, "a cauldron taken");
        w.sounds = 0;
        w.tick();
        assert_eq!(w.sounds & sfx::CAULDRON, 0, "only once per cauldron");
        w.hurt();
        assert_ne!(w.sounds & sfx::OUCH, 0);

        let mut a = World::new(5);
        let (x, y) = boss::LOCKS[0];
        a.fireballs[0] = Fireball {
            x: x - 3,
            y: y + 1,
            dir: 1,
            ttl: 5,
            origin: x - 3,
        };
        a.tick();
        assert_ne!(a.sounds & sfx::LOCK, 0);
    }

    #[test]
    fn the_title_waits_for_a_key() {
        let mut w = World::title();
        let start = w.player.pos();
        for k in [
            Input::Right,
            Input::Jump,
            Input::Pause,
            Input::Restart,
            Input::Ward,
        ] {
            w.press(k);
            w.tick();
        }
        assert_eq!((w.status, w.player.pos(), w.t), (Status::Title, start, 5));
        w.press(Input::Start);
        assert_eq!((w.status, w.d), (Status::Playing, 0));
        let mut j = World::title();
        j.press(Input::Fire);
        assert_eq!(j.status, Status::Playing);
        assert!(
            j.fireballs.iter().all(|f| f.ttl == 0),
            "J starts, it does not cast"
        );
        let mut d = World::title();
        d.press(Input::Domain(2));
        assert_eq!((d.status, d.d), (Status::Playing, 2));
    }

    #[test]
    fn playing_again_goes_back_to_the_title() {
        let mut w = World::new(5);
        w.status = Status::Won;
        w.press(Input::Restart);
        assert_eq!((w.status, w.d, w.lives), (Status::Title, 0, START_LIVES));
    }
}

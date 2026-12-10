//! Game state and rules, with no I/O. The Wizard and enemies move in
//! sixteenths of a pixel so movement stays in integers; everything is
//! deterministic except decorative ambient creatures.

use crate::level::{Domain, DOMAINS};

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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Input {
    Left,
    Right,
    Jump,
    Fire,
    Pause,
    Restart,
    Domain(usize),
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
        lvl.supported(px + FEET.0, px + FEET.1, feet)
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Goblin,
    Orc,
    Boss,
}

impl Kind {
    pub fn size(self) -> (i32, i32) {
        match self {
            Kind::Goblin => (8, 8),
            Kind::Orc => (8, 10),
            Kind::Boss => (12, 12),
        }
    }
    fn hp(self) -> u8 {
        match self {
            Kind::Goblin => 1,
            Kind::Orc => 2,
            Kind::Boss => 5,
        }
    }
    fn speed(self) -> i32 {
        match self {
            Kind::Goblin => 8, // 0.5 px/tick
            _ => 4,            // 0.25 px/tick
        }
    }
}

pub struct Enemy {
    pub kind: Kind,
    x: i32,
    pub y: i32,
    pub dir: i32,
    pub hp: u8,
}

impl Enemy {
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
        let edge = x < 0 || x + w > dom.width();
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
    pub status: Status,
    pub sky: [Star; STAR_COUNT],
    pub ambient: Ambient,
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
                .map(|&(kind, x, y)| Enemy {
                    kind,
                    x: x * SUB,
                    y,
                    dir: -1,
                    hp: kind.hp(),
                })
                .collect(),
            fireballs: [Fireball::default(); FIRE_POOL],
            taken: [false; 2],
            lives: START_LIVES,
            status: Status::Playing,
            sky: stars(d),
            ambient: Ambient::new(d),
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

    pub fn press(&mut self, k: Input) {
        match (k, self.status) {
            (Input::Restart, Status::Won) => *self = World::new(0), // play again from the start
            (Input::Restart, _) => *self = World::new(self.d),
            (Input::Domain(d), _) if d < DOMAINS.len() => *self = World::new(d),
            (Input::Pause, Status::Playing) => self.status = Status::Paused,
            (Input::Pause, Status::Paused) => self.status = Status::Playing,
            (Input::Fire, Status::Playing) => self.fire(),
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
        }
    }

    fn lose_life(&mut self) {
        self.lives = self.lives.saturating_sub(1);
        self.invulnerable = INVULNERABLE;
        if self.lives == 0 {
            self.status = Status::GameOver;
        }
    }

    pub fn tick(&mut self) {
        if self.status == Status::Won {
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
        self.player.tick(dom);

        if self.player.pos().1 >= VIEW_H {
            self.lose_life(); // fell below the screen
            self.player = Player::new(START.0, START.1);
        }

        let body = self.player.hitbox();
        for e in self.enemies.iter_mut().filter(|e| e.hp > 0) {
            e.patrol(dom);
            if self.invulnerable == 0 && e.rect().hits(&body) {
                self.lives = self.lives.saturating_sub(1);
                self.invulnerable = INVULNERABLE;
            }
        }
        if self.lives == 0 {
            self.status = Status::GameOver;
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
                if let Some(e) = self
                    .enemies
                    .iter_mut()
                    .find(|e| e.hp > 0 && e.rect().hits(&r))
                {
                    e.hp -= 1;
                    f.ttl = 0;
                    break;
                }
            }
        }

        for (i, &(x, y)) in dom.cauldrons.iter().enumerate() {
            if (Rect { x, y, w: 5, h: 5 }).hits(&body) {
                self.taken[i] = true;
            }
        }

        // The door opens only when its domain is free.
        let free = self.taken.iter().all(|&t| t) && self.enemies.iter().all(|e| e.hp == 0);
        if free
            && (Rect {
                x: DOOR.0,
                y: DOOR.1,
                w: 8,
                h: 8,
            })
            .hits(&body)
        {
            if self.d + 1 == DOMAINS.len() {
                self.status = Status::Won;
            } else {
                let lives = self.lives;
                *self = World::new(self.d + 1);
                self.lives = lives;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
            for &(_, y) in &d.cauldrons {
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
        let mut last = World::new(4);
        last.taken = [true; 2];
        last.enemies.iter_mut().for_each(|e| e.hp = 0);
        last.player = Player::new(DOOR.0 - 2, 24);
        last.tick();
        assert_eq!(last.status, Status::Won);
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
}

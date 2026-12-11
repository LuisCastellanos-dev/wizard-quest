//! The Proprietor, Lord of the Closed Source: the fight in the arena of
//! Ring Zero. Three phases, by the boss's health:
//!
//! | Phase | Health | Attack every / warning | What changes |
//! |---|---|---|---|
//! | Access Denied | 8–6 | 76 / 18 ticks | Three locks keep a shield up; one shot, low then high |
//! | Vendor Lock-In | 5–3 | 60 / 16 ticks | Shot, platforms off for 24 ticks, a goblin or an orc |
//! | Kernel Panic | 2–1 | 42 / 12 ticks | Two faster shots in the same lane |
//!
//! Positions are whole pixels: the boss never moves and its shots travel
//! whole pixels per tick. Nothing here is random. The Wizard, his
//! fireballs and the minions (ordinary goblins and orcs) belong to
//! `World`; this module only decides what the boss does.

use crate::game::{Enemy, Kind, Rect};

pub const HP: u8 = 8;
pub const PHASE_2_HP: u8 = 5;
pub const PHASE_3_HP: u8 = 2;
/// Top-left corner; the body is 16×24 and stands on the floor.
pub const AT: (i32, i32) = (62, 16);
pub const SIZE: (i32, i32) = (16, 24);
/// Top-left corner of each 7×9 lock.
pub const LOCKS: [(i32, i32); 3] = [(22, 31), (37, 31), (51, 31)];
pub const LOCK_SIZE: (i32, i32) = (7, 9);
/// Top of a shot in the low lane (jump it) and the high one (stay down).
pub const LANES: [i32; 2] = [34, 18];
pub const SHIELD_FLASH: u8 = 6;
pub const LOCK_FLASH: u8 = 8;
pub const PLATFORMS_OFF: u8 = 24;
pub const SHOT_TTL: u8 = 55;
pub const MAX_SHOTS: usize = 6;
pub const MAX_MINIONS: usize = 2;
const FLOOR: i32 = 40;

pub const fn period(phase: u8) -> u16 {
    match phase {
        1 => 76,
        2 => 60,
        _ => 42,
    }
}

pub const fn warning(phase: u8) -> u16 {
    match phase {
        1 => 18,
        2 => 16,
        _ => 12,
    }
}

/// A hostile 3×3 shot; `ttl == 0` is a free slot.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Shot {
    pub x: i32,
    pub y: i32,
    pub dx: i32,
    pub ttl: u8,
}

/// What a fireball did to the body.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Struck {
    Shield,
    Hurt,
    /// The boss changed phase: the old minions must go.
    NextPhase,
    Defeated,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Boss {
    pub phase: u8,
    pub hp: u8,
    pub locks: [bool; 3],
    pub lock_fx: [u8; 3],
    pub shield_fx: u8,
    clock: u16,
    attacks: u32,
    /// Ticks left with the floating platforms switched off.
    pub platforms_off: u8,
    pub shots: [Shot; MAX_SHOTS],
}

impl Boss {
    pub fn new() -> Self {
        Boss {
            phase: 1,
            hp: HP,
            locks: [true; 3],
            lock_fx: [0; 3],
            shield_fx: 0,
            clock: 0,
            attacks: 0,
            platforms_off: 0,
            shots: [Shot::default(); MAX_SHOTS],
        }
    }

    /// Straight into a later phase, for tests and reviews.
    #[cfg(test)]
    pub fn at_phase(p: u8) -> Self {
        let mut b = Boss::new();
        if p >= 2 {
            (b.locks, b.phase, b.hp) = ([false; 3], 2, PHASE_2_HP);
        }
        if p >= 3 {
            (b.phase, b.hp) = (3, PHASE_3_HP);
        }
        b
    }

    pub fn body() -> Rect {
        Rect {
            x: AT.0,
            y: AT.1,
            w: SIZE.0,
            h: SIZE.1,
        }
    }

    pub fn shielded(&self) -> bool {
        self.locks.iter().any(|&l| l)
    }

    /// The last ticks before an attack: the boss raises its hands and the
    /// lane it will shoot along is marked.
    pub fn warning(&self) -> bool {
        self.clock >= period(self.phase) - warning(self.phase)
    }

    /// The lane of the next shot: low, high, low…
    pub fn lane(&self) -> i32 {
        LANES[(self.attacks % 2) as usize]
    }

    pub fn defeated(&self) -> bool {
        self.hp == 0
    }

    /// One tick: effects fade, the attack clock runs, shots fly. Returns
    /// true if a shot hit the Wizard's `body`. New minions are pushed to
    /// `enemies`, away from the Wizard at `wizard_x`.
    pub fn tick(&mut self, body: Rect, wizard_x: i32, enemies: &mut Vec<Enemy>) -> bool {
        for fx in &mut self.lock_fx {
            *fx = fx.saturating_sub(1);
        }
        self.shield_fx = self.shield_fx.saturating_sub(1);
        self.platforms_off = self.platforms_off.saturating_sub(1);
        self.attack(wizard_x, enemies);
        self.fly(body)
    }

    fn attack(&mut self, wizard_x: i32, enemies: &mut Vec<Enemy>) {
        self.clock += 1;
        if self.clock < period(self.phase) {
            return;
        }
        let lane = self.lane();
        self.clock = 0;
        self.attacks = self.attacks.wrapping_add(1);
        let speed = if self.phase == 3 { -3 } else { -2 };
        self.shoot(AT.0 - 3, lane, speed);
        if self.phase == 2 {
            self.platforms_off = PLATFORMS_OFF;
            self.summon(self.attacks.is_multiple_of(2), wizard_x, enemies);
        }
        if self.phase == 3 {
            // The second shot follows in the same lane, never in the other:
            // both lanes at once would be a wall nobody can dodge.
            self.shoot(AT.0 + 5, lane, -2);
        }
    }

    /// A full pool skips the shot.
    fn shoot(&mut self, x: i32, y: i32, dx: i32) {
        if let Some(s) = self.shots.iter_mut().find(|s| s.ttl == 0) {
            *s = Shot {
                x,
                y,
                dx,
                ttl: SHOT_TTL,
            };
        }
    }

    /// A goblin or an orc on the side away from the Wizard, walking toward
    /// him. Skipped if two are alive or one stands near the spawn point.
    fn summon(&self, orc: bool, wizard_x: i32, enemies: &mut Vec<Enemy>) {
        let x = if wizard_x < 32 { 49 } else { 4 };
        let alive = enemies.iter().filter(|e| e.hp > 0);
        if alive.clone().count() >= MAX_MINIONS || alive.clone().any(|e| (e.x() - x).abs() < 9) {
            return;
        }
        let kind = if orc { Kind::Orc } else { Kind::Goblin };
        let dir = if x > wizard_x { -1 } else { 1 };
        enemies.retain(|e| e.hp > 0);
        enemies.push(Enemy::new(kind, x, FLOOR - kind.size().1, dir, AT.0));
    }

    /// Shots move one pixel at a time, so they cannot skip past the Wizard.
    fn fly(&mut self, body: Rect) -> bool {
        let mut hit = false;
        for s in self.shots.iter_mut().filter(|s| s.ttl > 0) {
            s.ttl -= 1;
            for _ in 0..s.dx.abs() {
                s.x += s.dx.signum();
                if s.x < 0 || s.x + 3 > 80 {
                    s.ttl = 0;
                    break;
                }
                let r = Rect {
                    x: s.x,
                    y: s.y,
                    w: 3,
                    h: 3,
                };
                if r.hits(&body) {
                    s.ttl = 0;
                    hit = true;
                    break;
                }
            }
        }
        hit
    }

    /// A fireball at `r` against the locks. Minions come next (in
    /// `World`), the body last.
    pub fn strike_lock(&mut self, r: &Rect) -> bool {
        for (i, &(x, y)) in LOCKS.iter().enumerate() {
            let lock = Rect {
                x,
                y,
                w: LOCK_SIZE.0,
                h: LOCK_SIZE.1,
            };
            if self.locks[i] && lock.hits(r) {
                self.locks[i] = false;
                self.lock_fx[i] = LOCK_FLASH;
                return true;
            }
        }
        false
    }

    /// A fireball at `r` against the body: the shield flashes while any
    /// lock holds; otherwise the boss loses one point.
    pub fn strike_body(&mut self, r: &Rect) -> Option<Struck> {
        if !Self::body().hits(r) {
            return None;
        }
        if self.shielded() {
            self.shield_fx = SHIELD_FLASH;
            return Some(Struck::Shield);
        }
        self.hp = self.hp.saturating_sub(1);
        let phase = match self.hp {
            0 => {
                self.calm();
                return Some(Struck::Defeated);
            }
            h if h <= PHASE_3_HP => 3,
            h if h <= PHASE_2_HP => 2,
            _ => 1,
        };
        if phase == self.phase {
            return Some(Struck::Hurt);
        }
        // A new phase starts clean: no attack carried over from the last.
        self.phase = phase;
        (self.clock, self.attacks) = (0, 0);
        self.calm();
        Some(Struck::NextPhase)
    }

    fn calm(&mut self) {
        self.platforms_off = 0;
        self.shots = [Shot::default(); MAX_SHOTS];
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(x: i32, y: i32) -> Rect {
        Rect { x, y, w: 3, h: 3 }
    }
    const AWAY: Rect = Rect {
        x: -100,
        y: -100,
        w: 1,
        h: 1,
    };

    #[test]
    fn shield_holds_until_the_three_locks_break() {
        let mut b = Boss::new();
        assert_eq!(b.strike_body(&at(AT.0, 32)), Some(Struck::Shield));
        assert_eq!(b.hp, HP);
        for (i, &(x, y)) in LOCKS.iter().enumerate() {
            assert!(b.strike_lock(&at(x, y + 1)));
            assert!(!b.locks[i]);
        }
        assert!(!b.shielded());
        assert_eq!(b.strike_body(&at(AT.0, 32)), Some(Struck::Hurt));
        assert_eq!(b.hp, HP - 1);
    }

    #[test]
    fn shield_flash_is_visual_and_fades() {
        let mut b = Boss::new();
        b.strike_body(&at(AT.0, 32));
        assert_eq!((b.hp, b.shield_fx), (HP, SHIELD_FLASH));
        for _ in 0..SHIELD_FLASH {
            b.tick(AWAY, 0, &mut vec![]);
        }
        assert_eq!(b.shield_fx, 0);
        assert!(b.shielded());
    }

    #[test]
    fn phases_follow_health_down_to_defeat() {
        let mut b = Boss::at_phase(2);
        b.hp = HP;
        b.phase = 1;
        for hp in (0..HP).rev() {
            let s = b.strike_body(&at(AT.0, 32));
            assert_eq!(b.hp, hp);
            match hp {
                0 => assert_eq!(s, Some(Struck::Defeated)),
                5 | 2 => assert_eq!(s, Some(Struck::NextPhase)),
                _ => assert_eq!(s, Some(Struck::Hurt)),
            }
            if hp > 0 {
                assert_eq!(
                    b.phase,
                    if hp <= 2 {
                        3
                    } else if hp <= 5 {
                        2
                    } else {
                        1
                    }
                );
            }
        }
        assert!(b.defeated() && b.shots.iter().all(|s| s.ttl == 0));
    }

    #[test]
    fn warning_comes_before_the_attack() {
        let mut b = Boss::at_phase(2);
        let mut minions = vec![];
        for _ in 0..period(2) - warning(2) {
            b.tick(AWAY, 0, &mut minions);
        }
        assert!(b.warning());
        assert!(b.shots.iter().all(|s| s.ttl == 0), "a warning, not a shot");
        for _ in 0..warning(2) {
            b.tick(AWAY, 0, &mut minions);
        }
        assert!(!b.warning());
        assert!(b.shots.iter().any(|s| s.ttl > 0));
        assert!(b.platforms_off > 0);
        assert_eq!(minions.len(), 1);
    }

    #[test]
    fn lanes_alternate_and_panic_never_walls_both() {
        let mut b = Boss::at_phase(3);
        let mut lanes = vec![];
        for _ in 0..period(3) * 4 {
            b.tick(AWAY, 0, &mut vec![]);
            let live: Vec<i32> = b.shots.iter().filter(|s| s.ttl > 0).map(|s| s.y).collect();
            if let Some(&y) = live.first() {
                assert!(live.iter().all(|&l| l == y), "two lanes at once");
                lanes.push(y);
            }
        }
        lanes.dedup();
        assert!(lanes.len() >= 3 && lanes[0] != lanes[1]);
    }

    #[test]
    fn minions_spawn_away_from_the_wizard_two_at_most() {
        let mut b = Boss::at_phase(2);
        let mut minions = vec![];
        for _ in 0..period(2) * 6 {
            b.tick(AWAY, 10, &mut minions);
            let alive = minions.iter().filter(|e| e.hp > 0).count();
            assert!(alive <= MAX_MINIONS);
        }
        assert!(
            minions.iter().all(|e| e.x() > 30),
            "spawned on the far side"
        );
    }
}

//! Estado y física del juego, sin E/S. Posiciones en dieciseisavos de
//! píxel para movimiento suave con enteros.

pub const VIEW_W: i32 = 80;
pub const VIEW_H: i32 = 44; // 22 filas de terminal

const SUB: i32 = 16;
const GRAVITY: i32 = 4;
const JUMP: i32 = 52; // ≈21 px de altura: alcanza la plataforma
const MAX_FALL: i32 = 64;
const WALK: i32 = 16; // 1 px por cuadro
const H: i32 = 16;
const HIT: (i32, i32) = (2, 10); // columnas sólidas del sprite

// La terminal no avisa cuando se suelta una tecla: cada pulsación mueve
// unos cuadros, y la repetición automática del teclado los renueva.
const HOLD_FIRST: u8 = 8;
const HOLD_REPEAT: u8 = 5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Input {
    Left,
    Right,
    Jump,
    Quit,
}

/// Superficie de una sola vía: se aterriza encima, se atraviesa desde abajo.
pub struct Surface {
    pub x0: i32,
    pub x1: i32,
    pub top: i32,
}

/// Columna izquierda de la jaula: el Wizard no la atraviesa.
pub const CAGE_X: i32 = 62;

pub const SURFACES: [Surface; 2] = [
    Surface { x0: 0, x1: VIEW_W, top: 40 },
    Surface { x0: 24, x1: 48, top: 28 },
];

pub struct Player {
    x: i32,
    y: i32,
    vy: i32,
    dir: i32,
    hold: u8,
    jump: bool,
    pub facing_left: bool,
}

fn supported(px: i32, feet: i32) -> bool {
    SURFACES
        .iter()
        .any(|s| s.top == feet && px + HIT.0 < s.x1 && px + HIT.1 > s.x0)
}

impl Player {
    pub fn new(px: i32, py: i32) -> Self {
        Player { x: px * SUB, y: py * SUB, vy: 0, dir: 0, hold: 0, jump: false, facing_left: false }
    }

    /// Posición en píxeles de la esquina superior izquierda del sprite.
    pub fn pos(&self) -> (i32, i32) {
        (self.x.div_euclid(SUB), self.y.div_euclid(SUB))
    }

    pub fn grounded(&self) -> bool {
        let (px, py) = self.pos();
        self.vy >= 0 && self.y.rem_euclid(SUB) == 0 && supported(px, py + H)
    }

    pub fn press(&mut self, k: Input) {
        let d = match k {
            Input::Left => -1,
            Input::Right => 1,
            Input::Jump => return self.jump = true,
            Input::Quit => return,
        };
        self.hold = if self.dir == d && self.hold > 0 { self.hold.max(HOLD_REPEAT) } else { HOLD_FIRST };
        self.dir = d;
        self.facing_left = d < 0;
    }

    pub fn tick(&mut self) {
        if self.hold > 0 {
            self.hold -= 1;
            self.x = (self.x + self.dir * WALK).clamp(0, (CAGE_X - HIT.1) * SUB);
        }
        let grounded = self.grounded();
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
        if self.vy <= 0 {
            self.y = target;
            return;
        }
        // Caída: revisar cada píxel recorrido para no atravesar superficies.
        let px = self.pos().0;
        let first = (self.y + SUB - 1).div_euclid(SUB);
        for py in first..=target.div_euclid(SUB) {
            if supported(px, py + H) {
                self.y = py * SUB;
                self.vy = 0;
                return;
            }
        }
        self.y = target;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settle(p: &mut Player, frames: usize) {
        for _ in 0..frames {
            p.tick();
        }
    }

    #[test]
    fn falls_and_lands_on_ground() {
        let mut p = Player::new(8, 0);
        settle(&mut p, 60);
        assert_eq!(p.pos(), (8, 24));
        assert!(p.grounded());
    }

    #[test]
    fn jumps_onto_platform_and_walks_off() {
        let mut p = Player::new(26, 24);
        settle(&mut p, 2);
        p.press(Input::Jump);
        let mut top = i32::MAX;
        for _ in 0..60 {
            p.tick();
            top = top.min(p.pos().1);
        }
        assert!(top + 16 < 28, "el salto no rebasa la plataforma: pies en {}", top + 16);
        assert_eq!(p.pos(), (26, 12), "debe quedar sobre la plataforma");
        for _ in 0..40 {
            p.press(Input::Right);
            p.tick();
        }
        settle(&mut p, 60);
        assert_eq!(p.pos().1, 24, "al salir del borde cae al suelo");
    }

    #[test]
    fn stops_at_the_cage() {
        let mut p = Player::new(40, 24);
        for _ in 0..40 {
            p.press(Input::Right);
            p.tick();
        }
        assert_eq!(p.pos().0 + HIT.1, CAGE_X);
    }

    #[test]
    fn stays_inside_the_screen() {
        let mut p = Player::new(1, 24);
        for _ in 0..20 {
            p.press(Input::Left);
            p.tick();
        }
        assert_eq!(p.pos().0, 0);
    }
}

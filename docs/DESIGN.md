# The Wizard of Tampico — Design Manual

How everything in the game moves, collides, animates and renders.

This manual is for anyone with basic programming knowledge. You do not need
to know physics or game development. If you can read a Rust `if` and a
`struct`, you can change how the game feels.

**Rule of this manual:** every number here must match the code. If you
change a value, update this file in the same commit. If they disagree,
the code wins: fix the manual. Values marked *(tested)* are checked by
`cargo test`, so CI fails when they drift.

---

## How to read each section

| Part | What you get |
|------|--------------|
| **What it is** | The idea in plain words |
| **How it works** | The steps the code follows, in order |
| **Code** | The essential lines and the file they live in |
| **Tuning** | Each value: what it changes, current value, safe range, what happens if too low or too high |
| **Try it** | A small experiment to feel the parameter |
| **Common problems** | What usually goes wrong and how to fix it |

[Section 21](#21-quick-reference-all-values) lists every value in one table.

---

## Contents

0. [Units: pixels, subpixels, cells and ticks](#0-units-pixels-subpixels-cells-and-ticks)
1. [The game loop](#1-the-game-loop)
2. [Terminal input](#2-terminal-input)
3. [Walking](#3-walking)
4. [Gravity and falling](#4-gravity-and-falling)
5. [Jumping and momentum](#5-jumping-and-momentum)
6. [Collisions and one-way platforms](#6-collisions-and-one-way-platforms)
7. [Wave motion (the sine table)](#7-wave-motion-the-sine-table)
8. [Gliding and flapping (the gull)](#8-gliding-and-flapping-the-gull)
9. [Ambient walkers (crab and raccoon)](#9-ambient-walkers-crab-and-raccoon)
10. [Enemies](#10-enemies)
11. [The fireball](#11-the-fireball)
12. [Animation timing](#12-animation-timing)
13. [Twinkling stars](#13-twinkling-stars)
14. [Randomness and chance](#14-randomness-and-chance)
15. [Level rules: lives, cauldrons and the door](#15-level-rules-lives-cauldrons-and-the-door)
16. [Rendering in the terminal](#16-rendering-in-the-terminal)
17. [Terminal safety](#17-terminal-safety)
18. [Tests](#18-tests)
19. [How to tune the game](#19-how-to-tune-the-game)
20. [Not implemented: optional improvements](#20-not-implemented-optional-improvements)
21. [Quick reference: all values](#21-quick-reference-all-values)
22. [Glossary](#22-glossary)
23. [Music](#23-music)
24. [The Proprietor](#24-the-proprietor)
25. [The title screen](#25-the-title-screen)

---

## 0. Units: pixels, subpixels, cells and ticks

### What it is

| Unit | Meaning | Value |
|------|---------|-------|
| **Pixel (px)** | One dot of the game screen | Screen = 80 × 44 px (`VIEW_W`, `VIEW_H`) |
| **Subpixel** | A fraction of a pixel, for smooth movement | 1 px = 16 subpixels (`SUB`) |
| **Cell** | One character of a domain map | 8 px wide × 4 px tall |
| **Tick** | One step of the game clock | 33 ms, about 30 per second (`TICK`) |

### How it works

**Subpixels.** Gravity adds a quarter of a pixel per tick to the falling
speed. Integers cannot hold 0.25, so the Wizard's position and speed are
stored in sixteenths of a pixel: 0.25 px = 4 subpixels. To draw, the code
divides by 16 with `div_euclid(SUB)`, which rounds toward minus infinity
(correct for negative positions too, as when a jump goes above the
screen). The game uses no floating-point numbers, so it behaves the same
on every machine.

Decorative creatures use a finer scale, 1 px = 256 (`ASUB`), because
their slow drifts (a gull sinking 1/12 px per tick) need it. They never
touch gameplay.

**Axes.** The origin (0, 0) is the top-left corner. **x grows to the
right, y grows downward.** Moving up means a **negative** vertical speed.

**Maps.** Each domain in `src/level.rs` is 11 rows of 10 characters:

```
"          ",   row 0  (y = 0)
...
"  ==  ==  ",   row 7  (y = 28): two floating platforms
"          ",
"          ",
"### ### ##",   row 10 (y = 40): the floor, with two pits
```

`#` is floor, `=` is a floating platform, a space is empty. Cell (col,
row) covers pixels `col × 8` to `col × 8 + 7` and `row × 4` to
`row × 4 + 3`.

**Not everything uses subpixels.** The Wizard and enemy x do. Enemy y,
fireballs, cauldrons and the door are whole pixels.

### Reading speeds and durations

| Written as | Means |
|------------|-------|
| `16` (speed) | 16 subpixels/tick = 1 px/tick = 30 px/s |
| `30` (duration) | 30 ticks = 1 second |

**Convert:** px per second = subpixels per tick ÷ 16 × 30.

---

## 1. The game loop

### What it is

The game repeats one cycle about 30 times per second: read the keys,
update the world one **tick**, draw the screen.

### How it works

`play()` in `src/main.rs`:

1. Wait for keys **until the next tick is due** (`term::keys(timeout)`
   uses `poll`, so a key press is handled as soon as it arrives).
2. When the tick is due: `world.tick()`, draw, write the frame.
3. Schedule the next tick 33 ms later. If the game fell more than 4
   ticks behind (Ctrl-Z, a slow SSH link), it **skips** the missed ticks
   instead of replaying them in a burst.

**Order inside `World::tick()`** (`src/game.rs`), always the same:

1. Stop if paused, won or out of lives
2. `t += 1`; move the ambient creatures (Playa Miramar only)
3. Count down invulnerability and fireball cooldown
4. Move the Wizard: walking, jumping, gravity, landing
5. Falling below the screen
6. Enemies patrol and hurt the Wizard
7. Fireballs move and hit
8. Pick up cauldrons
9. Check the door

### Tuning

| Value | Where | Current | Safe range | Too low | Too high |
|-------|-------|---------|------------|---------|----------|
| `TICK` | `main.rs` | 33 ms (~30/s) | 16–50 ms | More terminal output per second; every tick value must be recalculated | Choppy |

If you change the tick length, every duration and speed changes with it.
It is much easier to leave it alone.

---

## 2. Terminal input

### What it is

A terminal is not a game controller. It only tells the program **which
characters were typed**. It never says "a key was released". Holding a key
sends one character, a pause (the keyboard's *repeat delay*, usually
250–660 ms), then a fast stream of repeats.

This one fact shapes the controls of the whole game.

### How it works

- **Walking** uses a "keep moving" window. The first press of a direction
  walks for `HOLD_FIRST` = 8 ticks; repeats of the same key refill the
  window to at least `HOLD_REPEAT` = 5 ticks. Pressing the other
  direction turns at once.
- **Jumping** happens on the press, only if standing on something.
- **Casting** happens on the press, if the cooldown is over and a
  fireball is free.
- **Arrow keys** arrive as three bytes (`ESC [ A/C/D`) and are decoded
  from the same read (`term::parse`). A lone `Esc` quits.
- **Ring Zero keys:** `k` Open Ward and `x` Free Passage (section 24),
  only in the Fortress of Ring Zero.
- **Title screen:** `j` or Enter starts; `1`–`6` start on a screen.
- **Other keys:** `p` pause, `r` restart the domain (in the arena: retry
  the fight; after the epilogue: back to the title), `1`–`6` jump to a
  screen (`6` is the arena), `q` or Ctrl-C quit.

**Consequence: no variable jump height.** Many platformers let you tap
for a short hop and hold for a high jump. That needs key releases, which
a terminal cannot report. Every jump has the same height.

### Code

```rust
// src/game.rs, Player::press
self.hold = if self.dir == d && self.hold > 0 { self.hold.max(HOLD_REPEAT) } else { HOLD_FIRST };
```

### Tuning

| Value | Current | Safe range | Too low | Too high |
|-------|---------|------------|---------|----------|
| `HOLD_FIRST` | 8 ticks (0.27 s) | 4–16 | Holding a key stutters during the repeat delay | The Wizard keeps walking after you let go |
| `HOLD_REPEAT` | 5 ticks | 2–8 | Stutters between repeats on slow keyboards | Late stops |

**The trade-off.** A longer first window hides the keyboard's repeat
delay but makes stopping feel late; a short tap moves the Wizard 8 px.

### Try it

Set `HOLD_FIRST` to 2 and hold an arrow: the Wizard steps, pauses, then
walks. Set it to 16 and tap: he walks half a platform.

---

## 3. Walking

### What it is

The Wizard walks at a **constant speed**: no acceleration, no sliding on
the ground. That keeps the controls precise in a terminal, where input
already has some delay.

### How it works

While the walk window is open, x changes by `WALK` per tick, kept
between the screen edges (sprite x from 0 to 70). Floating platforms
never block sideways (section 6).

### Tuning

| Value | Current | Safe range | Too low | Too high |
|-------|---------|------------|---------|----------|
| `WALK` | 16 (1 px/tick, 30 px/s) | 12–24 | Crossing the screen drags | Hard to stop on 16 px platforms |

**Useful number:** the screen is crossed in about 70 ticks ≈ 2.3 s.

---

## 4. Gravity and falling

### What it is

Every tick, gravity makes the downward speed a little bigger, so falls
start slow and get faster, up to a limit called **terminal velocity**.

### How it works

1. Standing on something: vertical speed stays 0.
2. Otherwise add `GRAVITY` to the vertical speed, never above `MAX_FALL`.
3. Move down with the sweep of section 6.

### Code

```rust
self.vy = (self.vy + GRAVITY).min(MAX_FALL);
```

### Tuning

| Value | Current | Safe range | Too low | Too high |
|-------|---------|------------|---------|----------|
| `GRAVITY` | 4 sub/tick² (0.25 px/tick²) | 2–8 | Floaty, Moon-like | Heavy; jumps become very short |
| `MAX_FALL` | 64 (4 px/tick) | 32–96 | Slow parachute falls | Falls too fast to react to |

Because falling checks **every pixel** on the way (section 6), a high
`MAX_FALL` cannot make the Wizard pass through a platform.

---

## 5. Jumping and momentum

### What it is

Pressing jump while standing gives the Wizard an upward speed of `JUMP`.
Gravity slows the rise, stops it at the top (the **apex**) and brings him
back down. If he was walking, he **keeps drifting** that way until he
lands: that is what draws the arc.

### How it works

1. Jump pressed this tick **and** standing: `vy = -JUMP`.
2. **Momentum.** In the air, the walking direction is kept even after the
   walk window closes, and cleared on landing. A direction pressed in the
   air steers. This matters in a terminal: pressing Jump interrupts the
   keyboard's repeat of the arrow key, so without momentum every running
   jump would fall straight down.
3. Gravity and landing do the rest (sections 4 and 6).

**Measured with the current values:**

| Result | Value |
|--------|-------|
| Jump height | **20 px** (5 map rows) *(tested)* |
| Time to the top | about 12 ticks (0.4 s) |
| Total time in the air | 25 ticks (0.83 s) |
| Forward distance with momentum | about 25 px (3 cells) |

**Level design rules:**

- A platform can sit at most 20 px above the floor (the highest today is
  row 6, 16 px up) *(tested)*.
- A cauldron must be reachable by the Wizard's head from the floor
  *(tested)*.
- Pits are one cell (8 px) wide today; a running jump clears up to about
  2 cells.

### The formulas (to plan a new jump)

For a jump of height `H` px that reaches the top in `T` ticks, in
subpixels:

```
GRAVITY = 2 × H × 16 / T²
JUMP    = 2 × H × 16 / T
```

Example: `H` = 21, `T` = 13 gives about 4 and 52, the current values.
Ticks and rounding make the measured height 20.

### Tuning

| Value | Current | Safe range | Too low | Too high |
|-------|---------|------------|---------|----------|
| `JUMP` | 52 sub/tick | 44–60 | Cannot reach the highest platforms | Platforms become trivial |

Change `JUMP` and `GRAVITY` together with the formulas if you want the
same height at a different speed. If the height changes, update the test
`jump_height_matches_the_design_manual` and this section.

### Try it

1. Set `JUMP` to 44: the cauldrons on high platforms get hard to reach,
   and `platforms_and_cauldrons_are_within_reach` tells you which.
2. Set `GRAVITY` to 2 and `JUMP` to 37: about the same height, slow and
   floaty.

### Common problems

- **No jump after landing:** the press came while still in the air. The
  game does not remember early presses (section 20, jump buffer).
- **Cannot jump right after walking off an edge:** he is already falling
  (section 20, coyote time).

---

## 6. Collisions and one-way platforms

### What it is

The Wizard has an invisible rectangle, the **hitbox**: 8 px wide and
16 px tall, starting 2 px right of the sprite's left edge (`HIT` = 2..10;
the sprite is 12 px wide and the staff does not collide).

**Every surface is one-way**, the floor included: the Wizard lands on it
from above and passes through it from below and from the sides. That is
what lets him jump up onto a ledge from underneath, a classic platformer
behavior. Only the screen edges stop him sideways.

### How it works

**Standing** (`Player::grounded`): falling or still, at an exact pixel,
and a surface cell lies right under the **middle of the feet**, sprite
columns 4 and 5 (`FEET`, `Domain::supported`). The feet, not the whole
hitbox: with the full 8 px width the Wizard could stand on the last
pixel of a ledge, looking suspended in the air, and walk straight across
one-cell pits *(tested)*.

**Falling is a sweep.** Instead of jumping to the new position, the code
checks every pixel row the feet cross this tick and stops at the first
surface top. Passing through a thin platform in one tick (**tunneling**)
is impossible at any speed. Rising never checks: that is the one-way
rule.

**Falling below the screen** (y ≥ 44): one life lost, back to the start
(2, 24), invulnerable for 30 ticks.

### Code

```rust
// src/game.rs, Player::tick
for py in (self.y + SUB - 1).div_euclid(SUB)..=target.div_euclid(SUB) {
    if self.supported_at(lvl, px, py + H) { self.y = py * SUB; self.vy = 0; return; }
}
```

### Tuning

| Value | Where | Current | Too low | Too high |
|-------|-------|---------|---------|----------|
| Hitbox columns | `HIT` | 2..10 (8 px) | Enemies brush past | Harder to fit between enemies |
| Feet columns | `FEET` | 4..6 (2 px) | — | Stands on thin air at ledges; walks over pits |
| Hitbox height | `H` | 16 px | — | — |
| Start | `START` | (2, 24) | — | Must not overlap a platform *(tested)* |
| Invulnerability | `INVULNERABLE` | 30 ticks (1 s) | Can lose two lives at once | Walk through enemies too long |

### Common problems

- **Falling through a platform:** the feet must cross its top exactly;
  check that the platform row is in the map and `supported` sees it.
- **Landing on a platform instead of in a pit:** in Laguna and Hanging
  Pass the pits sit under platforms. That is intended: to fall in, you
  must walk in from the floor.

---

## 7. Wave motion (the sine table)

### What it is

Some things move up and down smoothly and repeatedly: the bats, the
crocodile in the lagoon. That shape is a **sine wave**. Instead of
floating-point math, the game uses a table of 32 whole numbers that trace
one full wave from 0 up to 64, down to −64 and back.

```
step:   0    8    16    24    32
value:  0   64     0   -64     0   (repeats)
```

### How it works

`wave(t, div, phase, amp)` (`src/game.rs`) returns an offset in pixels:

1. Advance one table step every `div` ticks: `step = (t / div + phase) % 32`.
2. Read the value (−64 to 64).
3. Scale it: `value × amp / 64`, from `−amp` to `+amp`.

| Setting | Meaning |
|---------|---------|
| `amp` | How many pixels up and down |
| `div` | Ticks per table step; one cycle lasts `32 × div` ticks |
| `phase` | Where in the cycle it starts (0–31) |

### Where it is used

| Creature | Call | Effect |
|----------|------|--------|
| Bat, Laguna | `5 + wave(t, 2, 0, 3)` | 3 px up and down, one cycle every 64 ticks (2.1 s) |
| Bat, Caverns | `10 + wave(t, 2, 0, 3)` | Same, lower in the cave |
| Crocodile, horizontal | `29 + wave(t, 4, 0, 5)` | Drifts 5 px, cycle of 128 ticks (4.3 s) |
| Crocodile, vertical | `39 + wave(t, 5, 0, 1)` | Bobs 1 px, cycle of 160 ticks (5.3 s) |

The crocodile uses **different** `div` values for x and y, so drift and
bob never line up. That is what makes it look like it floats. The bats
cross the screen with `t % 88 - 7` (Laguna) and `t % 70` (Caverns).

### Tuning

| Value | Current (bat) | Safe range | Too low | Too high |
|-------|---------------|------------|---------|----------|
| `amp` | 3 px | 1–6 | Straight line | Zig-zags through the scenery |
| `div` | 2 | 1–6 | Nervous, vibrating | Lazy swaying |

### Try it

Give the crocodile the same `div` for x and y. It now moves in a fixed,
mechanical loop.

---

## 8. Gliding and flapping (the gull)

### What it is

The seagull over Playa Miramar glides, slowly losing height, and flaps
now and then to climb. That contrast makes it read as a bird.

### How it works

Every tick (Miramar only, `Ambient::step`):

1. Move 1 px left; after leaving the screen, reappear on the right.
2. Flapping: count down `flap` and climb `ASUB / 6` (about 0.17 px).
3. Gliding: sink `ASUB / 12` (about 0.08 px); with a 1 in 60 chance,
   start an 18-tick flap.
4. Keep the height between 5 and 15 px.

While flapping, the wings alternate every 3 ticks; gliding, they stay
spread (`GULL_1`).

### Tuning

| Value | Where | Current | Safe range |
|-------|-------|---------|------------|
| Speed | `gull_x -= ASUB` | 1 px/tick | 0.5–2 px/tick |
| Climb / sink | `ASUB / 6`, `ASUB / 12` | ~0.17 / ~0.08 px/tick | — |
| Flap length | `flap = 18` | 18 ticks | 8–30 |
| Flap chance | `% 60` | 1 in 60 (every 2 s on average) | 30–180 |
| Height range | `clamp(5 * ASUB, 15 * ASUB)` | 5–15 px | — |

---

## 9. Ambient walkers (crab and raccoon)

### What it is

The crab and the raccoon on Playa Miramar walk back and forth, stop now
and then, and turn around. They never hurt the Wizard and fireballs pass
through them.

### How it works

`Ambient::walk()` is shared by both:

1. Resting: count down the pause, nothing else.
2. Next x outside the allowed range: turn around. Otherwise move.
3. With a 1 in 90 chance, rest for 20 to 49 ticks.

Resting, the raccoon sits and the crab freezes on frame 0. They use a
fixed range, not the map: if you move a platform, check their ranges.
Keep them on a background they contrast with: the gray raccoon used to
walk at 65–68 px, over the gray rocks and behind the door, and could not
be seen. On the sand it reads clearly.

### Tuning

| Value | Crab | Raccoon |
|-------|------|---------|
| Speed | `ASUB / 2` (0.5 px/tick) | `ASUB / 4` (0.25 px/tick) |
| Range | 4–16 px | 18–24 px |
| Rest chance | 1 in 90 | 1 in 90 |
| Rest length | `20 + rng % 30` ticks | same |

---

## 10. Enemies

### What it is

Each of the first four domains has one or two enemies. They patrol the
floor, turn around at ledges and at the screen edge, and hurt the Wizard
on contact. In the arena The Proprietor summons the same goblins and orcs
(section 24).

| Kind | Size | Hit points | Speed | Story |
|------|------|------------|-------|-------|
| Goblin | 8 × 8 | 1 | 8 sub/tick (0.5 px/tick) | Zombie process |
| Orc | 8 × 10 | 2 | 4 (0.25 px/tick) | Orphan process |

### How it works

Every tick, for each living enemy (`Enemy::patrol`):

1. Compute the next x.
2. Turn around if the body would leave the screen, **or** if there is no
   ground under the front foot (**ledge detection**).
3. Otherwise move.
4. If the Wizard is not blinking or warded and his hitbox touches the
   enemy, he loses a life and blinks for 30 ticks.

```
   enemy →     checks under this pixel
  [ORC]        ↓
  ███████████  ?   ← no ground ahead: turn around
```

**Floating platforms do not block enemies.** They walk in front of the
low ones. In the first review build, platforms were walls for enemies;
five of the nine enemies started inside a platform and never moved, and the goblin of
Forgotten Caverns could not be hit at all, which made that domain
unwinnable. The test `every_enemy_can_be_hit_from_the_floor` now guards
against it.

Enemies are drawn facing their walking direction.

### Tuning

| Value | Where | Current | Safe range | Too low | Too high |
|-------|-------|---------|------------|---------|----------|
| Speeds | `Kind::speed` | 8 / 4 | 2–16 | Static | Unavoidable on short floors |
| Hit points | `Kind::hp` | 1 / 2 | — | — | Fireball spam |
| Invulnerability | `INVULNERABLE` | 30 ticks | 15–60 | Several lives lost at once | Walk through enemies |

### Try it

Remove the ledge check and watch the goblin of Laguna walk into the
water. That check is the difference between "alive" and "broken".

### Common problems

- **Enemy floats:** its y in `level.rs` does not put its feet on a
  surface (`y + height` must be a surface top, 40 for the floor).
  `enemies_never_leave_their_ground` catches it.

---

## 11. The fireball

### What it is

The Wizard's spell: a small ball of fire that flies straight ahead and
disappears when it hits an enemy, the screen edge, or runs out of time. In the story it is the oldest signal: it does not ask a
process to stop, it ends it.

### How it works

**Casting** (`World::fire`, on a `j` press):

1. Cooldown still running: nothing.
2. Find a free fireball in the **pool** of 2; both flying: nothing.
3. Place it at the hand: 12 px right of the sprite, or 3 px left, 8 px
   below the top. Lifetime 25 ticks, cooldown 7.

**Every tick, each flying fireball:**

1. Loses 1 tick of lifetime.
2. Moves **3 times, 1 px each**, checking after every pixel:
   - screen edge → gone;
   - enemy → the enemy loses 1 hit point; the fireball is gone.

Moving in 1-pixel steps (a **sweep**) means it never skips a thin enemy.

**Platforms do not stop it.** Like the Wizard, the fireball treats every
platform as one-way. It flies at chest height (8 px below the top of the
sprite), the same height as the low platforms of Playa Miramar and
Hanging Pass, which used to swallow every cast aimed under them *(tested)*.

**Range:** 25 × 3 = 75 px, almost the whole screen.

**Point blank:** the fireball appears 12 px ahead of the sprite. An
enemy touching the Wizard can be behind that point; step back first.

**Animation:** three 3×3 frames rotate orange, cream and white every 3
ticks (**palette cycling**), with a short tail behind a bright tip,
mirrored when flying left so the tip leads (`FIREBALL_0..2` in
`src/art.rs`). **No red:** red belongs to the enemy, so a cast never reads
as one of the boss's shots *(tested)*.

**Trail:** behind the ball, up to 7 px long: orange next to it, cream
further back, gray smoke at the end (`TRAIL` in `src/main.rs`). The
loose pixels switch rows every 2 ticks, so the trail flickers. It only
covers the distance already flown, so it never shows behind the hand.
The trail is drawn only; it does not collide.

### Tuning

| Value | Where | Current | Safe range | Too low | Too high |
|-------|-------|---------|------------|---------|----------|
| Pool | `FIRE_POOL` | 2 | 1–4 | One shot at a time | Spam |
| Cooldown | `FIRE_COOLDOWN` | 7 ticks (0.23 s) | 4–15 | Machine gun | Sluggish |
| Lifetime | `FIRE_TTL` | 25 ticks | 10–30 | Short range | — |
| Speed | `FIRE_STEPS` | 3 px/tick | 2–5 | The Wizard runs into his own spell | Hard to see |

**Rule of thumb:** fireball speed (3 px/tick) must stay well above
walking speed (1 px/tick).

### Try it

Set the pool to 1 and the cooldown to 4. Your fire rate now depends on
the distance to the target: close shots come back fast. Many classic
games use exactly this rule.

---

## 12. Animation timing

### What it is

An animation is a short list of sprites shown one after another. The
frame is computed from a counter, never stored, so animations stay in
sync with the world.

```
frame = (t / ticks_per_frame) % number_of_frames
```

**Flipping:** sprites face right; `blit(..., flip = true)` reads the
columns in reverse to face left. One drawing, two directions.

### Where it is used

| What | Frames | Changes every | Condition |
|------|--------|---------------|-----------|
| Wizard legs | 2 (`WIZARD_IDLE`, `WIZARD_STRIDE`) | 4 px walked | Stride pose while airborne |
| Wizard blink | visible / hidden | 2 of every 4 ticks | While invulnerable |
| Bat wings | 2 | 4 ticks | Always |
| Gull wings | 2 | 3 ticks | Only while flapping |
| Crab legs | 2 | 4 ticks | Frozen while resting |
| Raccoon | 2 | 6 ticks | Sitting sprite while resting |
| Fireball | 3 | 3 ticks | Always |
| Fireball trail | 2 | 2 ticks | Never longer than the distance flown |
| Lagoon water lines | moving | 1 px every 3 ticks | Laguna only |
| Epilogue raccoons | 2 | 2 ticks | Running; they hop the gaps in the boardwalk |

The Wizard's legs follow **distance**, not time, so they never slide:
standing still always shows the standing pose.

### Tuning

| Value | Where | Current |
|-------|-------|---------|
| Wizard stride | `STRIDE_FRAMES` | 4 px |

Legs should change about once every few pixels of travel; if a walker is
faster, lower its ticks per frame or it will look like it slides.

---

## 13. Twinkling stars

### What it is

Twenty stars in the upper sky blink softly, each on its own rhythm. In
the story, each star is a running process.

### How it works

1. **Placement:** `stars(d)` uses a random generator seeded with
   `0x51ca + d × 7919`. The same domain always has the same sky; nothing
   is saved *(tested)*.
2. **Rhythm:** each star gets a period of 24–71 ticks and a random phase.
3. **Color each tick:** `(t + phase) % period`: below 2 → white (15),
   below 6 → light gray (9), otherwise dark gray (14).
4. **Only on bare sky:** a star is drawn only where the background is
   index 0. Scenery always hides stars.

**Special cases:**

- **Forgotten Caverns:** no stars (a cave has no sky).
- **Fortress of Ring Zero** and the **Puente Tampico** before it: every
  star stays dark gray, **frozen**, until the daemon is free. Then they
  twinkle again *(tested)*.

**Where they are visible today:**

| Domain | Stars | Why |
|--------|-------|-----|
| Laguna del Carpintero | yes | Sky is index 0 |
| Playa Miramar | no | Sunset sky uses index 1 |
| Forgotten Caverns | no | Disabled (cave) |
| Hanging Pass | no | Sky uses index 1 |
| Puente Tampico (vestibule of V) | yes, frozen | Sky is index 0 |
| Fortress of Ring Zero | yes, frozen | Sky is index 0 |

To show stars in Miramar or Hanging Pass, paint their sky with index 0.

### Tuning

| Value | Where | Current | Safe range | Too low | Too high |
|-------|-------|---------|------------|---------|----------|
| Count | `STAR_COUNT` | 20 | 10–40 | Empty sky | Noisy |
| Sky band | `% 14` | top 14 px | — | — | Stars over scenery |
| Shortest period | `24 +` | 24 ticks | 12–48 | Strobing | Static |
| Period variety | `% 48` | 48 ticks | 16–96 | Stars blink together | — |
| Bright window | `phase < 2` | 2 ticks | 1–3 | Invisible twinkle | Too many bright |
| Fade window | `phase < 6` | 4 ticks | 0–8 | Harsh blink | Always half-lit |

About 4% of the stars are bright at once: usually 0 or 1 flashing. That
is the calm look.

---

## 14. Randomness and chance

### What it is

The game's randomness comes from **xorshift32**, a three-line formula
whose numbers look random but are fully determined by a starting number,
the **seed**.

```rust
pub fn rng(s: &mut u32) -> u32 {
    if *s == 0 { *s = 0x9e37_79b9; } // 0 would only ever produce 0
    *s ^= *s << 13; *s ^= *s >> 17; *s ^= *s << 5; *s
}
```

| Generator | Seed | Used for |
|-----------|------|----------|
| Stars | `0x51ca + d × 7919` | Star positions and rhythms |
| Ambient | `0xa31c + d` | Gull flaps, crab and raccoon rests |
| Gameplay | — | **None.** Enemies, jumps and fireballs are deterministic |

Keeping ambient randomness separate means decoration can never change
how the game plays.

**"1 in N" chances:** `rng % N == 0` is true once every N ticks on
average: N = 30 → once a second, N = 90 → every 3 s.

---

## 15. Level rules: lives, cauldrons and the door

| Rule | Value |
|------|-------|
| Lives at the start | 3 (`START_LIVES`) |
| Lose a life | Touching an enemy, a shot or The Proprietor, or falling below the screen |
| After losing a life | Blink and invulnerability for 30 ticks |
| To finish domains I–IV | Collect both cauldrons, defeat every enemy, then touch the door at (72, 32) *(tested)* |
| Next domain | Starts fresh but keeps the lives left *(tested)* |
| Domain V | Two screens: the vestibule, whose door is open, and the arena, which has no door (section 24) |
| Last screen | Defeating The Proprietor opens the epilogue *(tested)* |
| Game over | 0 lives; `r` restarts the domain with 3 lives. In the arena, `r` retries the fight with the lives the Wizard came in with *(tested)* |

| Value | Where | Current |
|-------|-------|---------|
| Start | `START` | (2, 24) |
| Door | `DOOR` | (72, 32), 8 × 8 |
| Cauldron size | `World::tick` | 5 × 5 |

Every domain is winnable: every enemy can be hit from the floor, every
cauldron is within reach and the door rule is tested.

---

## 16. Rendering in the terminal

### What it is

The game draws into an 80 × 44 grid of palette indices (the **frame
buffer**), then turns it into terminal text.

### How it works

1. **Frame buffer** (`render::Frame`): each pixel is 0–15, an index into
   `PALETTE` (`src/assets.rs`). Index 8 is the skin tone.
2. **Two pixels per character:** the terminal prints `▀` (upper half
   block). Its foreground paints the top pixel and its background the
   bottom one, so 44 pixel rows fit in 22 terminal rows. With the status
   line, the game needs **80 × 23** and refuses smaller terminals.
3. **Fewer bytes:** a color code is written only when the pair of colors
   changes from the previous character.
4. **Color modes:**

| Mode | Flag | Use when |
|------|------|----------|
| True color | `--colors=24` (default if `COLORTERM` says `truecolor` or `24bit`) | Modern terminals |
| 256 colors | `--colors=256` (default otherwise, e.g. over SSH) | Most terminals |
| 16 colors | `--colors=16` | Basic consoles like `vt(4)` |
| ASCII | `--ascii` | No color at all |

The 256- and 16-color tables (`ANSI256`, `ANSI16`) are **picked by
hand**. Nearest-color matching turns the dark blues and greens of this
palette gray; the tables keep the hue first. The 16 ANSI colors have no
orange: index 12 maps to bright yellow, not bright red, so the fireball
stays apart from red enemies there too.

5. **Other flags:** `--frame` prints one frame and exits (screenshots,
   reviews); `--domain=1..5` starts in a given domain.

### Drawing order (`scene()` in `src/main.rs`)

1. Background of the domain
2. Stars
3. Domain extras (water lines, bats, crocodile, gull, crab, raccoon)
4. Platforms (body + a 1-pixel highlight on top; wood in Laguna and
   Hanging Pass, stone elsewhere)
5. Cauldrons, door
6. Enemies
7. Fireballs
8. Wizard (blinking if invulnerable)

After the last door the game shows the **epilogue** instead (`epilogue()`):
the Laguna again, its stars twinkling, the crocodile and a second bat, two
raccoons racing along the boardwalk at different speeds (1 and 1.5
px/tick) and hopping each gap up to 5 px high, and the Wizard on the
middle boardwalk with the freed companion floating beside him. There is
no door, no cauldron and no enemy. `R` plays again from domain 1.

---

## 17. Terminal safety

### What it is

To read single keys and draw full-screen, the game puts the terminal in
**raw mode** and switches to the **alternate screen**. If it exits
without undoing that, the shell becomes unusable.

### How it works

`src/term.rs` talks to the system C library directly (no `stty`
process, no external crates):

- `tcgetattr` saves the current settings, `cfmakeraw` and `tcsetattr`
  switch to raw mode. The settings are an opaque buffer, so their
  different layout on Linux and FreeBSD never matters.
- `poll` and `read` take keys without blocking the clock.
- `ioctl(TIOCGWINSZ)` reads the terminal size before starting.
- The settings are restored when the game ends **and** from a panic
  hook: the release build uses `panic = "abort"`, which skips `Drop`.

**If the terminal is ever left broken** (for example after `kill -9`):
type `reset` and press Enter, even if you cannot see what you type.

### Capability mode on FreeBSD

A game reads keys, draws text and plays notes; it has no reason to open
a file, a socket or another program. On FreeBSD it gives those up with
**Capsicum** (`src/sandbox.rs`) before the first frame:

1. The sound device is opened (if sound is on) and limited to writing
   and its four `ioctl` requests.
2. The sound thread starts.
3. The terminal's descriptors are limited:

   | Descriptor | Rights | `ioctl` requests |
   |---|---|---|
   | 0, keys | read, poll, ioctl | `TIOCGETA`, `TIOCSETA`, `TIOCGWINSZ` |
   | 1, screen | write, ioctl | `TIOCGETA`, `TIOCGWINSZ` |
   | 2, errors | write | none |

4. `cap_enter` puts the process in capability mode, for good.

From then on, opening any path fails with `ECAPMODE` and any operation a
descriptor lost fails with `ENOTCAPABLE`. A bug in the game can still
draw wrong pixels or play wrong notes, but it cannot read your files.
The order matters: everything the game needs is open **before** step 4,
because nothing can be opened after it.

`--sandbox-check` enters capability mode and proves it: opening
`/etc/passwd` must be refused, and so must an `ioctl` outside the list.
The integration test `capability_mode_refuses_new_files` runs it on the
real binary (FreeBSD CI); `cap_enter` cannot be undone, so it never runs
inside the unit tests. On other systems the game says Capsicum is
FreeBSD only and runs as before.

The numbers come from `<sys/capsicum.h>`, `<sys/caprights.h>` and
`<sys/ttycom.h>`, with FreeBSD's 44-byte `struct termios`
*(tested)*.

---

## 18. Tests

Run with `cargo test`; CI runs them on Linux and FreeBSD.

| Test | What it protects |
|------|------------------|
| `jump_height_matches_the_design_manual` | Jump height is 20 px and the Wizard lands where he started |
| `start_is_clear_and_on_the_floor` | The start (2, 24) overlaps no platform in any domain |
| `platforms_and_cauldrons_are_within_reach` | Every platform and cauldron can be reached with that jump |
| `every_enemy_can_be_hit_from_the_floor` | No enemy is out of the fireball's reach |
| `enemies_never_leave_their_ground` | 1,000 ticks of patrol, feet always on a surface |
| `door_opens_only_when_the_domain_is_free` | The door rule, lives carried over, the vestibule's open door |
| `pit_costs_a_life_and_returns_to_start` | Falling out of the screen |
| `walking_into_a_pit_falls_and_ledges_need_the_feet` | Pits swallow a walking Wizard; no standing on a ledge's last pixel |
| `fireballs_are_bounded_and_hit_points_count` | Pool of 2; an orc takes two hits |
| `fireball_is_drawn_with_fire_colors` | The frames are drawn, in fire colors |
| `fireball_has_no_red_and_its_own_silhouette` | No red in the fireball or its trail; fireball, Hex and Panic shots have different shapes |
| `fireballs_fly_under_the_bridge` | Low platforms do not block a cast |
| `fireball_leaves_a_trail_behind_it_only` | The trail follows the ball and never shows behind the hand |
| `ring_zero_stars_are_frozen_until_victory` | The ending made visible: frozen stars in Ring Zero, then the Laguna's stars twinkling in the epilogue |
| `epilogue_is_the_laguna_without_door_or_cauldrons` | The epilogue scene |
| `raccoons_hop_the_gaps_and_run_on_the_boardwalk` | A raccoon over the water is always hopping |
| `sky_is_deterministic` | Same domain, same stars |
| `soundtrack_fits_the_budget`, `songs_are_well_formed` | 16 KiB for all music; voices line up; valid notes |
| `the_cave_answers_three_sixteenths_later` | The caverns' echo is the lead, delayed |
| `drums_hiss_then_fade` | A drum hit is noise and is silent after half its length |
| `the_music_steps_back_for_the_effects` | Live music at half its volume, centered on silence |
| `effects_are_short_and_play_once`, `the_newest_effect_wins` | Effects end, never loop, and match their bits |
| `the_world_asks_for_its_sounds` | Casting, a cauldron (once), a lost life and a broken lock raise their sounds |
| `notes_sound_at_their_pitch`, `the_loop_is_seamless` | C5 measures 523 Hz; the second loop is identical to the first |
| `wav_header_is_valid` | `--render-music` writes a valid WAV file |
| `every_domain_has_a_song` | Each domain's song id exists |
| `ioctl_numbers_match_soundcard_h` | The OSS requests are the ones in `<sys/soundcard.h>` |
| `a_pipe_without_a_reader_means_silence_not_a_hang`, `never_streams_into_a_regular_file`, `the_song_flows_into_a_pipe`, `a_player_that_starts_late_is_waited_for` | `--sound-to`: no reader, a regular file, and a real pipe with a reader |
| `muted_over_ssh_unless_asked` | Off over SSH; `--sound` and `--mute` win |
| `no_device_means_silence_not_a_hang`, `never_writes_to_something_that_is_not_a_sound_device` | Without a usable device the sound thread ends and writes nothing |
| `jump_keeps_momentum_until_landing` | The arc, and no sliding after landing |
| `walking_alternates_poses` | Legs move while walking, stand still otherwise |
| `every_domain_draws_valid_indices`, `art_is_valid` | Only palette indices 0–15 reach the screen |
| `maps_are_well_formed`, `parses_arrows_letters_and_quit`, `decodes_symbols` | Map syntax, keyboard decoding, sprite decoding |
| `shield_holds_until_the_three_locks_break`, `shield_flash_is_visual_and_fades` | No damage through the shield; it flashes and fades |
| `phases_follow_health_down_to_defeat` | 8 → 5 → 2 → 0, clean phase changes |
| `warning_comes_before_the_attack`, `lanes_alternate_and_panic_never_walls_both` | Every attack is announced; no unavoidable wall of shots |
| `minions_spawn_away_from_the_wizard_two_at_most` | Minions appear on the far side, never more than two |
| `ward_and_dash_are_learned_in_ring_zero`, `ward_blocks_hits_until_it_fades`, `dash_moves_fast_but_does_not_protect` | The two new spells |
| `switched_off_platforms_drop_the_wizard`, `the_wizard_drops_through_the_gap_between_the_platforms` | Vendor Lock-In's trap; the 8 px gap really is a gap |
| `touching_the_proprietor_hurts` | Contact with the boss costs a life |
| `the_fight_is_deterministic_and_winnable` | A whole fight on the real world, twice: identical, and won |
| `a_retry_resets_the_boss_and_keeps_the_entry_lives` | The checkpoint at the arena door |
| `the_visitor_waits_in_the_vestibule_and_speaks_up_close`, `the_saucer_flies_above_everything` | The visitor and his saucer: where, when he speaks, how high it flies |
| `the_title_waits_for_a_key`, `playing_again_goes_back_to_the_title`, `the_title_has_its_name_raccoons_and_the_wizard` | The title screen: keys, return after the epilogue, what it draws |
| `capability_mode_refuses_new_files` (in `tests/`) | On FreeBSD the real binary enters capability mode; opening a file and an unlisted `ioctl` are refused |
| `rights_and_requests_match_the_headers`, `the_terminal_keeps_only_what_it_needs` | Capsicum rights and `ioctl` numbers; no descriptor keeps more than it needs |
| `every_phase_draws_valid_indices_and_warns`, `the_shield_flashes_white_when_hit`, `hud_fits_eighty_columns` | The arena on screen |

---

## 19. How to tune the game

### The method

1. Change **one** value at a time.
2. Play a full domain, not a single jump.
3. Write down what you felt, not only the number.
4. Keep it or revert it.
5. Commit the code and this manual together; run `cargo test`.

### "It feels…" → what to change

| It feels… | Try changing |
|-----------|--------------|
| Slow | Raise `WALK` |
| Hard to stop on platforms | Lower `WALK` or `HOLD_FIRST` |
| Walking stutters | Raise `HOLD_FIRST` a little |
| Jumps too floaty | Raise `GRAVITY` and `JUMP` together (section 5) |
| Can't reach a platform | Raise `JUMP`, or lower the platform |
| Enemies too easy | Raise goblin speed or orc hit points |
| Boss fight drags | Lower `boss::HP`, or shorten the attack periods |
| Boss fight unfair | Lengthen the warnings (`boss::warning`) or `WARD_COOLDOWN` |
| Fireball spam | Raise the cooldown or set the pool to 1 |
| Bats look nervous | Raise their wave `div` |
| Sky too busy | Lower the star count or the bright window |
| Critters look robotic | Lower the rest chance divisor (more rests) |

---

## 20. Not implemented: optional improvements

Common platformer techniques the game does **not** use, so nobody
assumes they exist.

| Technique | What it does | Fits a terminal? |
|-----------|--------------|------------------|
| Acceleration and friction on the ground | Speed up and slow down gradually | Yes, but adds lag on top of the keyboard's |
| Coyote time | Jump a few ticks after walking off a ledge | **Yes.** Recommended |
| Jump buffer | Remember a jump pressed just before landing | **Yes.** Recommended |
| Variable jump height | Short tap = small hop | **No.** Needs key releases |
| Turning in place | Face the other way without stepping | Yes, with a dedicated key |
| Bouncing fireball | Fireball follows gravity and bounces | Yes |
| Solid walls | Platforms or walls that stop the Wizard and fireballs sideways | Yes, with a new map symbol |
| Map-aware ambient walkers | Crab and raccoon use ledge detection | Yes |
| Stomping enemies | Landing on an enemy defeats it | Yes |

---

## 21. Quick reference: all values

Units: px = pixels, sub = subpixels (16 per px; 256 for ambient
creatures), t = ticks (about 30 per s).

| Value | Current | Unit | In code | Section |
|-------|---------|------|---------|---------|
| Screen | 80 × 44 | px | `VIEW_W`, `VIEW_H` | 0 |
| Subpixels per px | 16 / 256 | sub | `SUB` / `ASUB` | 0 |
| Tick | 33 | ms | `TICK` | 1 |
| Walk window | 8, then 5 | t | `HOLD_FIRST`, `HOLD_REPEAT` | 2 |
| Walk speed | 16 | sub/t | `WALK` | 3 |
| Gravity | 4 | sub/t² | `GRAVITY` | 4 |
| Max fall | 64 | sub/t | `MAX_FALL` | 4 |
| Jump speed | 52 | sub/t | `JUMP` | 5 |
| Jump height | 20 | px | measured *(tested)* | 5 |
| Hitbox | columns 2..10, 16 tall | px | `HIT`, `H` | 6 |
| Feet | columns 4..6 | px | `FEET` | 6 |
| Start / door | (2, 24) / (72, 32) | px | `START`, `DOOR` | 6, 15 |
| Invulnerability | 30 | t | `INVULNERABLE` | 6, 10 |
| Fall-out line | 44 | px | `VIEW_H` | 6 |
| Wizard stride | 4 | px | `STRIDE_FRAMES` | 12 |
| Bat wave | div 2, amp 3 | t, px | literal | 7 |
| Gull speed / climb / sink | ASUB, ASUB/6, ASUB/12 | sub/t | literal | 8 |
| Flap length / chance | 18, 1 in 60 | t | literal | 8 |
| Crab / raccoon speed | ASUB/2, ASUB/4 | sub/t | literal | 9 |
| Rest chance / length | 1 in 90, 20–49 | t | literal | 9 |
| Enemy speed | 8 / 4 | sub/t | `Kind::speed` | 10 |
| Hit points | 1 / 2 | — | `Kind::hp` | 10 |
| Fireball pool | 2 | count | `FIRE_POOL` | 11 |
| Fireball cooldown | 7 | t | `FIRE_COOLDOWN` | 11 |
| Fireball lifetime | 25 | t | `FIRE_TTL` | 11 |
| Fireball speed | 3 | px/t | `FIRE_STEPS` | 11 |
| Star count | 20 | count | `STAR_COUNT` | 13 |
| Star period | 24 + 0..47 | t | literal | 13 |
| Lives | 3 | — | `START_LIVES` | 15 |
| Sample rate | 22 050 | Hz | `music::RATE` | 23 |
| Soundtrack budget | 16 | KiB | `music::BUDGET` | 23 |
| Boss health / phase thresholds | 8 / 5 / 2 | — | `boss::HP`, `PHASE_2_HP`, `PHASE_3_HP` | 24 |
| Attack period / warning | 76/18, 60/16, 42/12 | t | `boss::period`, `boss::warning` | 24 |
| Platforms off | 24 | t | `boss::PLATFORMS_OFF` | 24 |
| Shot pool / lifetime | 6 / 55 | count, t | `boss::MAX_SHOTS`, `SHOT_TTL` | 24 |
| Minions alive | 2 | count | `boss::MAX_MINIONS` | 24 |
| Ward / cooldown | 12 / 100 | t | `WARD_TICKS`, `WARD_COOLDOWN` | 24 |
| Dash / cooldown / speed | 4 / 45 / 40 | t, t, sub/t | `DASH_TICKS`, `DASH_COOLDOWN`, `DASH_SPEED` | 24 |

---

## 22. Glossary

| Term | Meaning |
|------|---------|
| **Alternate screen** | A separate terminal screen the game draws on; your shell reappears unchanged when the game exits |
| **Amplitude** | How far a wave goes up and down |
| **Apex** | The highest point of a jump |
| **Cell** | One character of a domain map: 8 × 4 px |
| **Frame buffer** | The 80 × 44 grid of palette indices the game draws into |
| **Half block (`▀`)** | Character used to show two pixels in one terminal cell |
| **Hitbox** | The invisible rectangle used for collisions |
| **Invulnerability** | Short time after a hit when the Wizard cannot be hurt again |
| **Ledge detection** | Checking for ground ahead before stepping, to avoid walking off |
| **Momentum** | Keeping the walking direction while airborne, which draws the jump's arc |
| **One-way platform** | A platform you can jump up through but land on from above |
| **Palette cycling** | Animating by rotating colors instead of drawing new frames |
| **Period** | How long one full cycle of a wave or twinkle takes |
| **Phase** | Where in its cycle something starts; makes copies move out of sync |
| **Pool** | A fixed array of objects reused instead of created and destroyed |
| **Raw mode** | Terminal mode that delivers every key immediately, without Enter |
| **Repeat delay** | The pause before a held key starts repeating |
| **Seed** | The starting number of a random generator |
| **Subpixel** | A fraction of a pixel (1/16 here), for smooth movement |
| **Sweep** | Moving one pixel at a time and checking each, so nothing is skipped |
| **Terminal velocity** | The fastest something can fall (`MAX_FALL`) |
| **Tick** | One step of the game clock (about 1/30 s) |
| **Tunneling** | Passing through a thin obstacle in one step; prevented here by sweeps |
| **TTL** | Time to live: ticks before something disappears |

---

## 23. Music

### What it is

The soundtrack is stored as notes, not recordings, and turned into sound
while the game runs, like the sprites are stored as palette indices and
drawn every frame. A 26.7 s recording at the same quality takes 588 000
bytes; the main theme takes 520 bytes.

### How it works

**Songs are bytes**, two per note (`src/music.rs`):

```rust
0x48, 2, // C5 for two sixteenth notes
0x00, 1, // a rest for one sixteenth
```

The first byte is the MIDI note number (60 is middle C, 0 is a rest); the
second is the length in sixteenth notes. Each song has up to four voices
of the same total length, so they always line up *(tested)*.

**Waves.** A *pulse* is a square wave whose high part is a few eighths of
the cycle (2/8 gives the thin, bright lead; 4/8 a round tone). A
*triangle* is soft and carries the bass. *Noise* plays the drums: a
15-bit shift register, the same idea as the NES, steps each time the
voice's phase wraps around, so a high note (116) hisses like a hat and a
lower one (100) rattles like a snare. Each hit fades to silence over half
its length *(tested)*.

**Pitch without floating point.** Each voice keeps a 32-bit phase that
wraps once per cycle. The step for each note comes from a table of twelve
numbers for the highest octave; every octave down halves it. C5 measures
523 Hz *(tested)*.

**Timing without drift.** Sixteenth note `k` starts at sample
`k × 22 050 × 60 / (BPM × 4)`, computed with integers, so a 144 BPM loop
lands exactly on 294 000 samples and loops seamlessly *(tested)*.

**Articulation.** Every note goes quiet for the last quarter of its final
sixteenth, so repeated notes are heard as separate notes.

**Mixing.** Voices are added around the middle value 128 and clamped to
8-bit unsigned samples.

### The budget

All songs and sound effects together must fit in **16 KiB**
(`BUDGET`); they use 2 694 bytes. The check runs when the game
compiles: an over-budget soundtrack does not build.

### Hearing it

```sh
./target/release/wizard-quest --render-music=theme.wav
```

writes two loops of the main theme (26.7 s) as an 8-bit WAV file that any
player opens. `--song=` picks another song: `caverns`, `visitor`, `boss`
or `epilogue`.

### Playing it in the game

Each screen names its song (`Domain::song`): the caverns and the arena
have their own, the other domains use the main theme, and the epilogue
plays *The Daemon Is Free!*. Sound goes out through OSS, the
sound interface of FreeBSD: the game opens `/dev/dsp`, asks for 8-bit
mono at 22 050 Hz and writes the samples.

**The game never waits for audio.** Everything that touches the device
runs in a thread of its own: opening it, configuring it and writing to it.
Each tick the game only stores the number of the song it wants; when the
number changes, the thread starts that song from the beginning. Writing
blocks until the device has room, and that is what paces the thread.
The device holds at most four fragments of 1 KiB (186 ms), so a new
domain changes the song quickly.

**When there is no sound.** If `/dev/dsp` is missing (Linux without OSS
emulation, a FreeBSD without a sound driver), busy, or refuses the
format, the thread ends and the game plays on in silence. It never writes
to a file that is not a sound device *(tested)*.

**Sound through a pipe (Linux).** Linux has dropped OSS, and Ubuntu 24.04
dropped `padsp`, its old OSS wrapper, too. With `--sound-to=FIFO` the same
samples go raw (8-bit unsigned, mono, 22 050 Hz) into a named pipe that a
player reads, such as `aplay -t raw -f U8 -r 22050 -c 1 FIFO`; nothing is
added to the game, and the player is optional. The rules:

- Only a named pipe is accepted, never a regular file, which would fill
  with endless sound *(tested)*.
- The player is usually started in the same command line, just before
  the game, and may not be reading yet; so the game tries to open the pipe
  for up to one second, every 50 ms *(tested)*. Each try returns at once:
  if no player comes, there is no sound and the game starts one second
  later, but never hangs *(tested)*. The tries happen before the sandbox,
  which forbids opening anything. Then writes block, and the player's
  pace drives the sound thread as the device does with OSS.
- On Linux the pipe is shrunk to one page (4096 samples, 186 ms), so a
  new song or an effect is heard quickly; the default 64 KiB would be
  three seconds late.
- When the player stops, the next write fails and the sound thread ends;
  the game plays on *(tested)*.
- `--sound-to` asks for sound by itself, even over SSH; `--mute` still
  wins. On FreeBSD the pipe keeps only the right to write.
- `tools/wizard game` does all of it: it makes the pipe, starts `aplay`,
  runs the game with `--sound-to` and cleans up; on FreeBSD it simply
  runs the game.

**Over SSH the sound is off** (`SSH_CONNECTION` or `SSH_TTY` set): it
would come out of the server, not out of the player's computer.
`--sound` turns it on anyway, `--mute` turns it off anywhere *(tested)*.

### The main theme

*The Great Wizard's Quest*, 144 BPM, C Dorian, eight bars that loop:

| Voice | Wave | Volume | Part |
|---|---|---|---|
| Lead | Pulse 2/8 | 44 | Melody in octave 5 with chromatic passing notes |
| Harmony | Pulse 4/8 | 10 | Chord arpeggio in sixteenths: root, third, fifth, third |
| Bass | Triangle | 40 | Eighth notes: root, root, fifth, root, octave, root, fifth, root |

Chords: Cm, F, E♭, G, F, Gm, Cm6, G. The notes were transcribed from the
original demo recording and checked against it per sixteenth note: lead
and bass match 256 of 256.

### The caverns

*Spectral Mischief*, for the Forgotten Caverns: 100 BPM, D minor, eight
bars that loop (19.2 s, 444 bytes). Slower and quieter than the theme,
with something moving in the dark:

| Voice | Wave | Volume | Part |
|---|---|---|---|
| Lead | Pulse 1/8 | 36 | Thin melody with half-step slides (A–G♯–A, D–C♯–D) |
| Echo | Pulse 2/8 | 14 | The lead again, three sixteenths later: the cave answers *(tested)* |
| Bass | Triangle | 44 | Staccato quarter notes that tiptoe: root, fifth, octave, fifth |
| Drips | Pulse 4/8 | 10 | Two high notes per bar, off the beat, like water from the roof |

Chords: Dm, B♭, Gm, A, Dm, E♭, B♭m, A7. The E♭ and B♭m are borrowed from
outside the key; they are what makes it sound uneasy. The last bar's bass
climbs A, B♭, B, C♯ back to D.

### Sound effects

Seven effects, written the same way as songs (a few notes at a very fast
tempo) and played **once** on top of the music. Together they take 48
bytes.

| Effect | When | Sound |
|---|---|---|
| `fire` | A fireball is cast | Noise falling in pitch, 62 ms |
| `hit` | A fireball hits a goblin or an orc | Three falling pulse notes |
| `shield` | A fireball hits the shield | Two thin clinks |
| `lock` | A lock breaks | A bright "ting" a fifth up |
| `cauldron` | A cauldron is taken (*Cauldron Chaos*) | C E G C, up the octave |
| `boss-hurt` | The Proprietor loses a point | A low triangle groan |
| `ouch` | The Wizard loses a life | Four falling notes |

The world never plays a sound: during a tick it only raises bits in
`World::sounds` (`game::sfx`). After the tick, `main` hands the bits to
the sound thread with one atomic operation and clears them. The thread
starts the newest effect, mixes it over the song (added around the middle
value and clamped) and drops it when it ends. While it plays live, the
music is brought down to half its volume (`MUSIC_LEVEL` = 4 eighths, about −6 dB)
so the effects stand out; the songs and `--render-music` are unchanged. One effect at a time is
enough at this pace; a new one replaces the old. Each effect is under a
quarter of a second and silent once it ends *(tested)*. `--song=fire`
(or any effect id) renders it once.

### The arena and the epilogue

| Song | Where | Tempo, key | Length | Bytes | Voices |
|---|---|---|---|---|---|
| *Lights over the Panuco* | The Puente Tampico, where the visitor waits | 96 BPM, C Lydian | 20 s | 504 | Triangle lead in long notes, like a theremin; a ship's computer bleeping chord tones three against four; soft pulse bass; a faint hat |
| *The Last Spell* | The arena of The Proprietor | 160 BPM, A minor | 12 s | 752 | Lead 2/8, rising arpeggio 4/8 in sixteenths, octave bass in eighths, drums with a snare roll at the end |
| *The Daemon Is Free!* | The epilogue | 132 BPM, C major | 14.5 s | 426 | Lead 2/8, chord stabs 1/8 off the beat, root-and-fifth bass, light drums |

*The Last Spell* (Am, F, G, E, Am, F, Dm, E7) ends on E7 so the loop
pulls back to A minor without a pause. *The Daemon Is Free!* (C, Am, F,
G, C, E7, F–G, C) is the only song in a major key: the first one the
Wizard hears after the fight.

### Tuning

| Value | Where | Current | Too low | Too high |
|---|---|---|---|---|
| Sample rate | `RATE` | 22 050 Hz | Dull, aliasing | More CPU and bytes per second |
| Voice volume | `Voice::volume` | 44 / 10 / 40 | Voice lost in the mix | Clipping when voices add up (keep the sum under 127) |
| Tempo | `Song::bpm` | 144 theme, 100 caverns, 96 bridge, 160 arena, 132 epilogue | Drags | Frantic |

---

## 24. The Proprietor

### What it is

The Fortress of Ring Zero, domain V, has two screens. The **vestibule**
is the **Puente Tampico** at night: its two inverted-Y pylons and fans of
stays, the arched deck with its lamps, the far bank of the Pánuco and
the lamps' reflections moving on the water (background 5, original pixel
art; the stars are frozen as over the fortress). It has no enemies and
no cauldrons; its door is open, and its song is *Lights over the
Panuco* (section 23). There the Wizard
learns two spells for the last fight from **the visitor**: a gray
traveler (10 × 20, tall and thin, a head above the Wizard) with large black eyes, a backpack and a torta de la
barda, gray so he is never taken for a goblin or an orc. He blinks now
and then, stands before the door (x 56) and turns to face the Wizard. Within 18 px the
status line shows `Visitor: K wards, X dashes` instead of `Learned: K
ward, X dash` *(tested)*. His saucer (20 × 8, with a rocket tail) flies
across the sky, bobbing, and comes around every 130 ticks; it stays
above y 16, behind the platforms *(tested)*. Both are scenery: nothing
collides with them. The **arena** is the fight with
The Proprietor, Lord of the Closed Source (the story is in `LORE.md`). It
has no door: defeating him opens the epilogue.

The boss stands still at the right of the arena (x 62, 16 × 24) and goes
through three phases as he loses health:

| Phase | Health | Attack every / warning | What he does |
|---|---|---|---|
| Access Denied | 8–6 | 76 / 18 ticks | Three locks hold a shield over him. One shot per attack, low lane then high lane |
| Vendor Lock-In | 5–3 | 60 / 16 ticks | A shot, the floating platforms switched off for 24 ticks, and a goblin or an orc |
| Kernel Panic | 2–1 | 42 / 12 ticks | Two shots in the same lane, the first faster; gray fragments drift across the sky |

### How it works

**The shield.** While any of the three locks (x 22, 37 and 51, on the
floor) holds, a fireball at the body only flashes the shield white for 6
ticks. A fireball breaks a lock with one hit. A fireball checks, in
order: locks, minions, the boss *(tested)*.

**The attack clock.** It counts up to the phase's period. In the last
ticks (the warning) the boss raises his hands and a dotted line marks
the lane of the coming shot; the line is harmless. Then he shoots. The
lanes alternate: low (y 34, jump it) and high (y 18, stay on the floor).
In Kernel Panic the second shot follows in the **same** lane, never the
other: both lanes at once would be a wall nobody can dodge *(tested)*.
Shots are 3 × 3, move one pixel at a time like fireballs, and live 55
ticks; a full pool of six skips the shot.

**Vendor Lock-In.** Before the attack the tops of the floating platforms
turn orange. When it lands, the platforms are switched off for 24 ticks:
only a dotted outline is left and the Wizard falls through to the floor
*(tested)*. A goblin or an orc appears on the side away from the Wizard
and walks toward him; at most two are alive, and none appears where
another stands. Minions are the same goblins and orcs as in domains
I–IV.

**A new phase starts clean.** The attack clock restarts, shots and
minions vanish and the platforms come back. Nothing from the last phase
carries over.

**The Wizard's spells**, from the vestibule on:

| Key | Spell | Effect | Lasts | Cooldown |
|---|---|---|---|---|
| `k` | Open Ward | No hit from shots, minions or the boss | 12 ticks (0.4 s) | 100 ticks |
| `x` | Free Passage | A dash the way he faces, 2.5 px/tick | 4 ticks (10 px) | 45 ticks |

The dash moves him; it does not protect him *(tested)*. The HUD shows
when each spell is ready again.

**Lives and retry.** The Wizard brings the lives he has left. Touching
the boss, a shot or a minion costs a life, with the usual 30 ticks of
blinking. At 0 lives, `r` retries the fight from the arena door with the
lives he came in with, and a fresh boss; domains I–IV stay done
*(tested)*.

**The gap.** The two platforms leave 8 px between them (x 32–39). The
Wizard stands on the middle of his feet (section 6), so he drops through
it *(tested)*.

### On screen

The boss's health is a row of red squares in the top-left corner; a
cream line under it means the shield is up. Each phase has its own
form, idle and casting. Broken locks stay on the floor, open. The ward
draws a small rune and cyan dots around the Wizard. The music is *The
Last Spell* (section 23).

### Tuning

| Value | Where | Current | Too low | Too high |
|---|---|---|---|---|
| Boss health | `boss::HP` | 8 | Over before Kernel Panic is seen | The fight drags |
| Warning | `boss::warning` | 18 / 16 / 12 | Unfair: no time to react | No tension |
| Platforms off | `boss::PLATFORMS_OFF` | 24 | Never noticed | Stuck on the floor with the minions |
| Ward | `WARD_TICKS`, `WARD_COOLDOWN` | 12 / 100 | Useless | The boss cannot hurt you |
| Dash | `DASH_TICKS`, `DASH_COOLDOWN` | 4 / 45 | Too short to escape | Crosses the arena |

### Try it

`--domain=6` starts in the arena. Lower `boss::HP` to 3 to reach Kernel
Panic in a few casts.

---

## 25. The title screen

### What it is

The first thing the game shows: **THE WIZARD** in cream and **OF
TAMPICO** in orange, on a band of night sky over the Laguna del
Carpintero. The Wizard stands at his starting place, one raccoon sits on
the right platform and two run along the boardwalk, hopping the gaps as
in the epilogue. The main theme plays. The status line reads
`The Wizard of Tampico | J or Enter start | 1-6 domain | Q quit`.

### How it works

- **No image file.** The title is drawn in code like the rest of the
  game. The lettering uses a 5×7 pixel font of only the 14 letters it
  needs, one byte per row (98 bytes, `GLYPHS`), centered, with a navy
  shadow one pixel down and right.
- **A status, not a mode.** `Status::Title` stands in front of domain I:
  the world does not move and ignores the game keys; only its clock runs,
  for the stars and the raccoons *(tested)*. `j` or Enter switches to
  `Playing` without casting a fireball; a digit starts on that screen.
- **When it shows.** At start on a terminal, unless `--skip-title` or
  `--domain=N` is given. `--frame` and a pipe print the game, as before.
  After the epilogue, `r` comes back here *(tested)*.

### Tuning

| Value | Where | Current |
|---|---|---|
| Height of the night band | `TITLE_BAND` | 21 px |
| Running raccoons | `TITLE_RACCOONS` | 2, at 1 and 1.5 px per tick |


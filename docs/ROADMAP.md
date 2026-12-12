# Roadmap: The Proprietor, the final boss

How the final boss, designed and tested in a separate review arena, comes
into this game. The story is in [LORE.md](LORE.md); the rules of
everything already in the game are in [DESIGN.md](DESIGN.md).

**One production line.** This repository is the only source of truth.
The review arena (`the-proprietor-boss` 0.1.1) is a laboratory: its
art, rules and tests are ported here, never its terminal code, its
`Game` type or its physics constants. Where the two differ, this code
wins and the boss is adapted to it.

**Status:** steps E, F and G are done, so The Proprietor is in the game
(`src/boss.rs`, DESIGN.md section 24). The title screen is drawn in code
(DESIGN.md section 25).

## What the boss is

The Proprietor, Lord of the Closed Source, waits at the end of domain V
in three phases of one character:

| Phase | Boss HP | Attack every / warning (ticks) | What happens |
|---|---|---|---|
| Access Denied | 8–6 | 76 / 18 | A shield that only falls after three locks are broken; shots in alternating lanes |
| Vendor Lock-In | 5–3 | 60 / 16 | Goblins and orcs join; the support platforms vanish for 24 ticks after a warning |
| Kernel Panic | 2–1 | 42 / 12 | Two staggered shots in the same lane; decorative glitches in dark gray |

Lanes are at y = 34 (jump over it) and y = 18 (stay on the ground). With
this game's 20 px jump and 16 px hitbox both are avoidable. Phase changes
clear hostile shots and minions and restore the platforms.

## Decided

| Topic | Decision |
|---|---|
| Lives | Carried over from domain IV, never refilled; the arena's 5 HP stay in the laboratory |
| Victory in V | Defeating the boss opens the epilogue; no door or cauldrons after the fight |
| Epilogue | Done: back at the Laguna, stars twinkling, raccoons and bats, the companion beside the Wizard |
| New skills | Open Ward (K) blocks damage for a short time; Free Passage (X) is a short dash with no invulnerability. Taught in a safe vestibule before the arena |
| Projectiles | Fireball warm with no red; Hex purple and red; Panic red with a dark center; three different silhouettes |
| Shield hit | A 6-tick white flash; the shot is spent and the boss loses nothing |
| Platforms | One rule for the whole game: shots pass through platforms (already true since the Hanging Pass fix) |
| Standing | Support comes from the middle of the feet, as in the rest of the game (the arena used the full hitbox and the Wizard could not drop through an 8 px gap) |
| Arena platforms | Same columns as the vestibule (2–3 and 5–6): the laboratory's (1–2 and 4–5) covered the start position. The 8 px gap stays, now at x 32–39 |
| Wizard | The red Wizard of this game (the arena still draws the old blue one, which vanished against the water in 16 colors) |

## Decisions D1–D6 (approved)

| # | Question | Decision |
|---|---|---|
| D1 | Where is the checkpoint? | At the arena door: the vestibule is harmless, repeating it only costs time |
| D2 | Lives on retry | The lives you entered with; playtest with 1, 2 and 3 before changing it |
| D3 | 16-color mapping of orange (index 12) | Bright yellow instead of bright red, so the fireball never reads as Panic |
| D4 | Formatting | A separate `cargo fmt` commit first, then `cargo fmt --check` in CI |
| D5 | Fireball colors | Ball frames in orange, cream and white; trail orange to cream to gray |
| D6 | Shape of domain V | Two screens: V-a vestibule (Ring Zero backdrop, no enemies) and V-b arena. Today's Ring Zero orc, walking boss, cauldrons and door go away |

## Integration steps

One commit per step, each with its own gate.

| Step | Change | Gate | Status |
|---|---|---|---|
| A | `#[rustfmt::skip]` on the private `beastie` module (rustfmt cannot read a git-ignored file), `cargo fmt`, the 7 clippy warnings, `fmt --check` in CI | Tests green; fmt and clippy clean | Done |
| B | Lore 0.1.1 replaces `LORE.md` | — | Done |
| C | D3 and D5 | Fireball tests adapted to the new colors | Done |
| D | Boss art: three forms and cast poses, locks whole and broken, Hex, Panic, ward, shatter, as `Sprite<W, H>` | `art_is_valid` covers them | Done |
| E | `boss.rs`: phases, locks, attack clock with warning, hostile pool of 6, minions reusing goblins and orcs, vanishing platforms. The arena's 16 tests ported to 16 subpixels per pixel | Boss tests green; determinism on the real `World` | Done |
| F | Domain V-a and V-b, K and X, checkpoint | Retry resets the boss and keeps I–IV; the Wizard drops through the gap between the supports | Done |
| T | Title screen (`--skip-title`) | Drawn in code with a 98-byte font: no `title.bin` needed | Done |
| G | Boss chapter in `DESIGN.md`, `README` | Every number in the manual matches the code | Done |
| H1 | Music synthesizer and the main theme; `--render-music` | Lead and bass match the demo recording note for note | Done |
| H2 | Live sound on FreeBSD through OSS (`/dev/dsp`, `ioctl`), in its own thread; off over SSH (`SSH_CONNECTION`), `--sound` and `--mute`; silent where there is no `/dev/dsp` | The game never waits for audio | Done |
| H3 | The other themes and a noise voice for drums, within the 16 KiB budget | Budget enforced at compile time | Done |
| H3b | Sound effects (fireball, hit, lock, cauldron cue) | Within the same budget | Done |
| H4 | Capsicum on FreeBSD: open the terminal and `/dev/dsp`, limit their `ioctl`s, then `cap_enter` | The game runs in capability mode | Done (`--sandbox-check`) |
| M | Live music at half volume under the effects (`MUSIC_LEVEL`) | Played on FreeBSD | Done |
| V1 | The visitor of the vestibule: a gray traveler who teaches K and X, and his flying saucer | Speaks only up close; the saucer stays high | Done |
| V2 | The vestibule becomes the Puente Tampico at night, with its song *Lights over the Panuco* | Original background; budget 2 694 of 16 384 bytes | Done |
| L1 | Sound on Linux through a named pipe (`--sound-to`), since Ubuntu 24.04 dropped `padsp` | Only FIFOs; no reader means silence, never a hang | Done |
| L2 | Wait up to a second for the player of the pipe | A player 300 ms late hears the theme | Done |
| L3 | `tools/wizard`: the `wizard game` launcher for Linux and FreeBSD | Played on Mint and on the Dell | Done |

Then: a full run I–V entering the arena with 1, 2 and 3 lives, on Linux,
FreeBSD and over SSH, in 16, 256 and 24-bit color and ASCII.

## Soundtrack

| Song | Where |
|---|---|
| The Great Wizard's Quest | Title and Laguna del Carpintero (done) |
| Cauldron Chaos | Short cue when a cauldron is taken (done, an effect) |
| Spectral Mischief | Forgotten Caverns (done) |
| Lights over the Panuco | The Puente Tampico, before Ring Zero (done) |
| The Last Spell | The arena of The Proprietor (done) |
| The Daemon Is Free! | The epilogue (done) |

Playa Miramar and Hanging Pass reuse a theme or get their own later.

## Review record

The arena 0.1.1 package (SHA-256 `2d8415b46ccd4e793aa7f08cd217c334f4db492421c402a9b8fa48fb215aecca`)
passes its 16 tests on Linux Mint with rustc 1.96.0, before and after the
gray-glitch patch. A full fight was won on Mint; that run found the blue
Wizard and the gap problem listed above.

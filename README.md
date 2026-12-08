# The Wizard of Tampico

A small 8-bit style platformer that runs in a text terminal, written in
Rust with no dependencies beyond the standard library. It is a side
project made for fun, with FreeBSD as the main target.

**Status:** domain 1 of 5 is playable. The Wizard walks, jumps, casts
Arcane Bolt at spectres, collects cauldrons and reaches the exit door.
Tested on Linux Mint and FreeBSD, locally and over SSH.

## Build and play

```sh
cargo build --release
./target/release/wizard-quest              # 24-bit color if COLORTERM says so, else 256
./target/release/wizard-quest --colors=16  # also --colors=24, --colors=256, --ascii
./target/release/wizard-quest --title      # title art, static
cargo test
```

It needs a terminal of at least 80×23. When the output is not a terminal
it prints a single frame and exits.

| Key | Action |
|---|---|
| ← → or A D | Walk |
| ↑, W or Space | Jump |
| J | Cast Arcane Bolt (free, short cooldown) |
| P | Pause / resume |
| R | Restart after game over or victory |
| Q, Esc or Ctrl-C | Quit and restore the terminal |

Terminals do not report key releases, so each press moves the Wizard for a
few frames and keyboard auto-repeat keeps it going.

## Layout

| Path | Contents |
|---|---|
| `src/game.rs` | Rules and physics, no I/O; integer sub-pixel positions |
| `src/level.rs` | Domain maps as text (one character per 8×4 px cell) |
| `src/render.rs` | Framebuffer and ANSI output with half blocks (`▀`) |
| `src/term.rs` | Raw terminal mode through a few direct libc calls |
| `src/sprites.rs`, `src/assets.rs` | Sprites as compile-time literals and the 16-color palette |
| `tools/` | `png2sprite.py` and palette files for pixel editors |
| `assets/beastie/` | Beastie sprites, built only with `--features beastie` |

## Drawing sprites

Load `tools/wizard-quest.gpl` (GIMP, Aseprite) or `tools/wizard-quest.hex`
in your editor, draw at real size (12×16 for characters, 8×8 for enemies
and items, 32×32 for title art) and convert:

```sh
python3 tools/png2sprite.py wizard_idle.png --name WIZARD_IDLE
```

Off-palette pixels are reported as errors instead of being approximated.
The spectre, bolt, cauldron and door in `src/sprites.rs` are placeholders.

## Art and licensing

Code and original art: BSD-2-Clause.

BSD Daemon Copyright 1988 by Marshall Kirk McKusick. All Rights Reserved.
Beastie art is not part of this repository: `assets/beastie/*.rs` is
ignored by git and only builds with `--features beastie`, pending written
permission from the copyright holder. Without it, the game uses an
original placeholder companion. This is an unofficial project and is not
endorsed by the FreeBSD Project.

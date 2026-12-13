# The Wizard of Tampico

A small 8-bit style platformer that runs in a text terminal, written in
Rust with no dependencies beyond the standard library. It is a side
project made for fun, with FreeBSD as the main target: every byte, every
pixel and every note has to earn its place.

Over the Gulf of Mexico every star is a process, and The Proprietor, Lord
of the Closed Source, has frozen them. The Wizard crosses the domains of
southern Tamaulipas to win back the stolen starlight and free the daemon.
The story is in [docs/LORE.md](docs/LORE.md).

**Status:** complete, from the title screen to the epilogue, with music
and sound effects. Tested on Linux Mint and FreeBSD, locally and over
SSH; CI builds and tests on both.

## Quick start

```sh
cargo build --release
tools/wizard game            # or install it once: cp tools/wizard ~/.local/bin/  (FreeBSD: ~/bin/)
```

`wizard game` starts the game with sound wherever there is a way to play
it (see [Sound](#sound)) and passes on any option, for example
`wizard game --domain=5`. Over SSH, add `--sound` to hear it from the
machine the game runs on.

## The journey

| # | Screen | What happens | Music |
|---|---|---|---|
| — | Title | The name over the Laguna at night; raccoons on the boardwalk | *The Great Wizard's Quest* |
| 1 | Laguna del Carpintero | Collect two cauldrons, defeat the enemies, take the door | *The Great Wizard's Quest* |
| 2 | Playa Miramar | Same rules, at sunset | *The Great Wizard's Quest* |
| 3 | Forgotten Caverns | Same rules, in the dark | *Spectral Mischief* |
| 4 | Hanging Pass | Same rules, on the bridges | *The Great Wizard's Quest* |
| 5 | Puente Tampico | No enemies. A gray visitor from beyond the stars teaches Ward (K) and Dash (X); his saucer circles the bridge | *Lights over the Panuco* |
| 6 | Ring Zero: the arena | The Proprietor, in three phases | *The Last Spell* |
| — | Epilogue | The stars are alive again | *The Daemon Is Free!* |

Screens 5 and 6 are the two halves of domain V, the Fortress of Ring
Zero.

## Build and play

```sh
cargo build --release
./target/release/wizard-quest                  # 24-bit color if COLORTERM says so, else 256
./target/release/wizard-quest --colors=16      # also --colors=24, --colors=256, --ascii
./target/release/wizard-quest --domain=3       # skip the title, start on a screen (1-6)
./target/release/wizard-quest --skip-title     # straight into the first domain
./target/release/wizard-quest --frame          # print one frame and exit (screenshots)
./target/release/wizard-quest --mute           # no sound; --sound forces it on over SSH
./target/release/wizard-quest --sound-to=FIFO  # raw sound into a named pipe (Linux)
./target/release/wizard-quest --sandbox-check  # FreeBSD: show that capability mode holds
./target/release/wizard-quest --render-music=theme.wav             # a song as a WAV file
./target/release/wizard-quest --render-music=x.wav --song=visitor  # caverns, visitor, boss, epilogue, or an effect
cargo test
```

It needs a terminal of at least 80×23. When the output is not a terminal
it prints a single frame and exits.

## Controls

| Key | Action |
|---|---|
| ← → or A D | Walk |
| ↑, W or Space | Jump |
| J or Enter | Start, on the title screen |
| J | Cast a fireball |
| K | Open Ward: 0.4 s safe from every hit (from the Puente Tampico on) |
| X | Free Passage: a quick dash that does not protect (from the Puente Tampico on) |
| P | Pause / resume |
| R | Restart the domain; in the arena, retry the fight; after the epilogue, back to the title |
| 1 to 6 | Jump to a screen (5: Puente Tampico, 6: the arena) |
| Q, Esc or Ctrl-C | Quit and restore the terminal |

## How to win

- **Domains 1–4:** collect both cauldrons, defeat every enemy, then walk
  through the door. Lives carry over to the next domain.
- **The Proprietor** (8 points of health) changes as he weakens:
  - *Access Denied:* three locks on the floor shield him; break them with
    fireballs, then hit him.
  - *Vendor Lock-In:* the floating platforms vanish for a moment (their
    tops turn orange first) and he summons goblins and orcs.
  - *Kernel Panic:* faster attacks, two shots in the same lane.
- Every attack is announced: he raises his hands and a dotted line marks
  the lane. Jump the low shots, stay down for the high ones.
- **Retry:** after a game over in the arena, `r` starts the fight again
  at the arena door, with the lives you came in with; domains 1–4 stay
  done.

## Sound

The music is not recorded. Songs are stored as notes, two bytes each, and
synthesized while the game runs: pulse and triangle waves, a noise voice
for drums, integer arithmetic only. Five songs and seven sound effects
take 2 694 bytes; the budget is 16 KiB, and a soundtrack over it does not
compile. While playing, the music runs at half volume so the effects
stand out.

**FreeBSD** plays through OSS, `/dev/dsp`, in a thread of its own: the
game never waits for audio. Load a sound driver (for example `snd_hda`)
if `cat /dev/sndstat` shows none. Without a usable device the game is
silent.

**Over SSH** the sound is off, since it would come out of the server.
`--sound` turns it on anyway, `--mute` turns it off anywhere.

**Linux** has no `/dev/dsp` (and Ubuntu 24.04 removed `padsp`). The game
hands the same samples to a player through a named pipe; nothing is added
to the game, and `aplay` comes with ALSA. This is what `wizard game`
does:

```sh
mkfifo /tmp/wq.pcm
aplay -q -t raw -f U8 -r 22050 -c 1 --buffer-time=100000 /tmp/wq.pcm &
./target/release/wizard-quest --sound-to=/tmp/wq.pcm
```

The game waits up to a second for the player, accepts only a named pipe
(never a regular file), keeps the pipe small so the sound is at most a
fifth of a second behind, and plays on in silence if the player stops.

## Security: capability mode on FreeBSD

A game reads keys, draws text and plays notes; it has no reason to open a
file or a socket. On FreeBSD it gives those up with Capsicum before the
first frame: the sound device and the terminal are opened, each is
limited to the operations and `ioctl` requests it needs, then `cap_enter`.
From then on, opening any path fails. `--sandbox-check` proves it, and an
integration test runs it on the real binary in the FreeBSD CI.

## Principles

- **No dependencies.** Only the standard library and a few direct libc
  calls (`ioctl`, `tcsetattr`, `poll`, `fcntl`, Capsicum). `Cargo.toml`
  has no crates.
- **Everything is drawn in code.** Sprites and backgrounds are palette
  indices in the source; the title uses a 5×7 font of the 14 letters it
  needs (98 bytes). No image files are loaded.
- **The world has no I/O.** `game.rs` holds the rules and physics with
  integer sub-pixel positions; it only raises bits for the sounds it
  wants. The same keys always give the same game *(tested on a whole
  boss fight)*.
- **Tested.** 69 tests: physics, every domain, the boss, the music (pitch,
  loops, budget), the sound thread, the sandbox, the title screen.
- **Original art only.** Every sprite and background is original,
  including the Puente Tampico, drawn from reference photos. The BSD
  daemon is not part of the repository (see below).

## Layout

| Path | Contents |
|---|---|
| `src/game.rs` | Rules and physics, no I/O; integer sub-pixel positions |
| `src/level.rs` | The five domains on six screens: maps as text, enemies and cauldrons |
| `src/boss.rs` | The Proprietor: phases, locks, attacks, minions |
| `src/music.rs` | The synthesizer, the songs and the sound effects |
| `src/audio.rs` | Live sound: OSS on FreeBSD, a named pipe elsewhere |
| `src/sandbox.rs` | Capsicum on FreeBSD: limited descriptors, then capability mode |
| `src/art.rs`, `src/assets.rs` | Sprites, backgrounds and the 16-color palette |
| `src/render.rs` | Framebuffer and ANSI output with half blocks (`▀`) |
| `src/term.rs` | Raw terminal mode through a few direct libc calls |
| `src/main.rs` | Options, the title screen, drawing each screen, the main loop |
| `tests/sandbox.rs` | Capability mode checked on the real binary |
| `docs/DESIGN.md` | How everything moves, collides, sounds and renders, with every tuning value |
| `docs/LORE.md` | The story |
| `docs/ROADMAP.md` | How the final boss and the soundtrack came in: decisions and steps |
| `tools/wizard` | The `wizard game` launcher |
| `tools/png2sprite.py`, palettes | Sprite conversion and palette files for pixel editors |
| `LICENSE` | BSD 2-Clause |
| `assets/beastie/` | Beastie sprites, built only with `--features beastie` |

## Drawing sprites

Load `tools/wizard-quest.gpl` (GIMP, Aseprite) or `tools/wizard-quest.hex`
in your editor, draw at real size and convert:

```sh
python3 tools/png2sprite.py wizard_idle.png --name WIZARD_IDLE
```

Off-palette pixels are reported as errors instead of being approximated.

## Art and licensing

Code and original art: BSD-2-Clause (see [LICENSE](LICENSE)).

BSD Daemon Copyright 1988 by Marshall Kirk McKusick. All Rights Reserved.
Beastie art is not part of this repository: `assets/beastie/*.rs` is
ignored by git and only builds with `--features beastie`, pending written
permission from the copyright holder. Without it, the game uses an
original companion. This is an unofficial project and is not endorsed by
the FreeBSD Project.

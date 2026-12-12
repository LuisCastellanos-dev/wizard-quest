# The Wizard of Tampico

A small 8-bit style platformer that runs in a text terminal, written in
Rust with no dependencies beyond the standard library. It is a side
project made for fun, with FreeBSD as the main target.

Over the Gulf of Mexico every star is a process, and The Proprietor, Lord
of the Closed Source, has frozen them. The Wizard crosses five domains of
southern Tamaulipas to win back the stolen starlight and free the daemon. The story is in
[docs/LORE.md](docs/LORE.md).

**Status:** all five domains are playable: Laguna del Carpintero, Playa
Miramar, Forgotten Caverns, Hanging Pass and the Fortress of Ring Zero,
where The Proprietor waits in the arena.
Tested on Linux Mint and FreeBSD, locally and over SSH; CI runs on both.

## Build and play

```sh
cargo build --release
./target/release/wizard-quest                  # 24-bit color if COLORTERM says so, else 256
./target/release/wizard-quest --colors=16      # also --colors=24, --colors=256, --ascii
./target/release/wizard-quest --domain=3       # skip the title, start in a domain (1-5; 6 is the arena)
./target/release/wizard-quest --skip-title     # straight into the first domain
./target/release/wizard-quest --frame          # print one frame and exit (screenshots)
./target/release/wizard-quest --mute           # no music (--sound forces it on over SSH)
./target/release/wizard-quest --sandbox-check  # FreeBSD: show that capability mode holds
./target/release/wizard-quest --render-music=theme.wav   # the main theme, synthesized, as a WAV file
./target/release/wizard-quest --render-music=boss.wav --song=boss   # also caverns, visitor, epilogue
cargo test
```

It needs a terminal of at least 80×23. When the output is not a terminal
it prints a single frame and exits.

Music plays on FreeBSD through `/dev/dsp` (load a sound driver, e.g.
`snd_hda`, if `cat /dev/sndstat` shows none). Over SSH it is off, since
the sound would come out of the server.

Linux has no `/dev/dsp`, but the game can hand its sound to a player
through a named pipe (`aplay` comes with ALSA; nothing is added to the
game):

```sh
mkfifo /tmp/wq.pcm
aplay -q -t raw -f U8 -r 22050 -c 1 --buffer-time=100000 /tmp/wq.pcm &
./target/release/wizard-quest --sound-to=/tmp/wq.pcm
```

Without either, the game is silent.

| Key | Action |
|---|---|
| ← → or A D | Walk |
| ↑, W or Space | Jump |
| J or Enter | Start, on the title screen |
| J | Cast a fireball |
| K | Open Ward: a moment safe from every hit (Ring Zero) |
| X | Free Passage: a quick dash (Ring Zero) |
| P | Pause / resume |
| R | Restart the domain; in the arena, retry the fight |
| 1 to 6 | Jump to a domain (6: the arena) |
| Q, Esc or Ctrl-C | Quit and restore the terminal |

To clear a domain, collect both cauldrons, defeat its enemies and walk
through the door. Lives carry over to the next domain. In Ring Zero,
break the three locks that shield The Proprietor, then defeat him.

## Layout

| Path | Contents |
|---|---|
| `src/game.rs` | Rules and physics, no I/O; integer sub-pixel positions |
| `src/level.rs` | The five domains (six screens): maps as text, enemies and cauldrons |
| `src/boss.rs` | The Proprietor: phases, locks, attacks, minions |
| `src/music.rs`, `src/audio.rs` | The synthesizer and its songs; live sound through OSS |
| `src/art.rs`, `src/assets.rs` | Sprites, backgrounds and the 16-color palette |
| `src/render.rs` | Framebuffer and ANSI output with half blocks (`▀`) |
| `src/term.rs` | Raw terminal mode through a few direct libc calls |
| `src/sandbox.rs` | Capsicum on FreeBSD: limited descriptors, then capability mode |
| `docs/DESIGN.md` | How everything moves, collides and renders, with every tuning value |
| `docs/ROADMAP.md` | The final boss, The Proprietor: what is decided, what is pending, integration steps |
| `tools/` | `png2sprite.py` and palette files for pixel editors |
| `assets/beastie/` | Beastie sprites, built only with `--features beastie` |

## Drawing sprites

Load `tools/wizard-quest.gpl` (GIMP, Aseprite) or `tools/wizard-quest.hex`
in your editor, draw at real size and convert:

```sh
python3 tools/png2sprite.py wizard_idle.png --name WIZARD_IDLE
```

Off-palette pixels are reported as errors instead of being approximated.

## Art and licensing

Code and original art: BSD-2-Clause.

BSD Daemon Copyright 1988 by Marshall Kirk McKusick. All Rights Reserved.
Beastie art is not part of this repository: `assets/beastie/*.rs` is
ignored by git and only builds with `--features beastie`, pending written
permission from the copyright holder. Without it, the game uses an
original companion. This is an unofficial project and is not endorsed by
the FreeBSD Project.

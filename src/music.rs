//! Chiptune synthesizer. Songs are bytes, two per note: pitch (MIDI number,
//! 0 for a rest) and length in sixteenth notes. Samples are computed while
//! the game plays: 8-bit unsigned mono PCM at 22 050 Hz. No recordings are
//! stored, and the whole soundtrack must fit in `BUDGET` bytes.

pub const RATE: u32 = 22_050;
/// Bytes allowed for every song and sound effect together.
pub const BUDGET: usize = 16 * 1024;

#[derive(Clone, Copy, Debug)]
pub enum Wave {
    /// Square wave; `duty` is the high part in eighths of a cycle.
    Pulse {
        duty: u32,
    },
    Triangle,
    /// Drums: a 15-bit noise generator clocked at the note's pitch, so a
    /// high note hisses (hat) and a lower one rattles (snare). Each hit
    /// fades out over half its length.
    Noise,
}

pub struct Voice {
    pub wave: Wave,
    /// Peak amplitude out of 127.
    pub volume: i32,
    pub notes: &'static [u8],
}

pub struct Song {
    /// Short name for `--song=`.
    pub id: &'static str,
    pub name: &'static str,
    pub bpm: u32,
    pub voices: &'static [Voice],
}

impl Song {
    pub const fn bytes(&self) -> usize {
        let (mut i, mut total) = (0, 0);
        while i < self.voices.len() {
            total += self.voices[i].notes.len();
            i += 1;
        }
        total
    }

    /// Length in sixteenth notes (every voice has the same).
    pub fn sixteenths(&self) -> u32 {
        self.voices[0].notes.chunks(2).map(|n| n[1] as u32).sum()
    }

    /// First sample of sixteenth `k`. Exact integer timing: at 144 BPM a
    /// sixteenth lasts 2 296.875 samples, so the rounding never drifts.
    pub fn boundary(&self, k: u64) -> u64 {
        k * RATE as u64 * 60 / (self.bpm as u64 * 4)
    }

    pub fn len_samples(&self) -> u64 {
        self.boundary(self.sixteenths() as u64)
    }
}

/// Phase steps (2^32 per cycle) of octave 9, MIDI 108-119; lower octaves
/// halve them, so the table is twelve numbers.
const OCTAVE_9: [u32; 12] = [
    815_363_807,
    863_847_862,
    915_214_929,
    969_636_441,
    1_027_294_024,
    1_088_380_105,
    1_153_098_554,
    1_221_665_363,
    1_294_309_365,
    1_371_273_005,
    1_452_813_141,
    1_539_201_906,
];

fn step(note: u8) -> u32 {
    OCTAVE_9[(note % 12) as usize] >> (9 - note as u32 / 12)
}

/// Plays a song in a loop, one sample at a time.
pub struct Player {
    song: &'static Song,
    n: u64,
    k: u32,
    /// Per voice: byte index of the current note and the sixteenth where it ends.
    at: [(usize, u32); 4],
    phase: [u32; 4],
    noise: [u16; 4],
}

impl Player {
    pub fn new(song: &'static Song) -> Self {
        let mut p = Player {
            song,
            n: 0,
            k: 0,
            at: [(0, 0); 4],
            phase: [0; 4],
            noise: [1; 4],
        };
        p.rewind();
        p
    }

    /// Back to the first sample, phases included: every loop is identical.
    fn rewind(&mut self) {
        self.n = 0;
        self.k = 0;
        self.phase = [0; 4];
        self.noise = [1; 4];
        for (v, voice) in self.song.voices.iter().enumerate() {
            self.at[v] = (0, voice.notes[1] as u32);
        }
    }

    /// A sound effect plays once: done after its last sample.
    pub fn finished(&self) -> bool {
        self.n >= self.song.len_samples()
    }

    /// Adds this player's sound on top of `out`, until it finishes.
    pub fn mix_into(&mut self, out: &mut [u8]) {
        for s in out {
            if self.finished() {
                return;
            }
            *s = mix(*s, self.sample());
        }
    }

    pub fn fill(&mut self, out: &mut [u8]) {
        for s in out {
            *s = self.sample();
        }
    }

    fn sample(&mut self) -> u8 {
        let song = self.song;
        if self.n == song.len_samples() {
            self.rewind();
        }
        while song.boundary(self.k as u64 + 1) <= self.n {
            self.k += 1;
        }
        // Each note goes quiet for the last quarter of its final sixteenth,
        // so repeated notes are heard as separate notes.
        let release = song.boundary(1) / 4;
        let mut mix = 0;
        for (v, voice) in song.voices.iter().enumerate() {
            let (i, end) = &mut self.at[v];
            while *end <= self.k {
                *i += 2;
                *end += voice.notes[*i + 1] as u32;
            }
            let note = voice.notes[*i];
            if note == 0 || self.n + release >= song.boundary(*end as u64) {
                continue;
            }
            let (p, wrapped) = self.phase[v].overflowing_add(step(note));
            self.phase[v] = p;
            mix += match voice.wave {
                Wave::Pulse { duty } => {
                    if p >> 29 < duty {
                        voice.volume
                    } else {
                        -voice.volume
                    }
                }
                Wave::Triangle => {
                    let t = (p >> 24) as i32;
                    let tri = if t < 128 {
                        t * 2 - 128
                    } else {
                        (255 - t) * 2 - 128
                    };
                    tri * voice.volume / 128
                }
                Wave::Noise => {
                    let r = &mut self.noise[v];
                    if wrapped {
                        *r = *r >> 1 | ((*r ^ *r >> 1) & 1) << 14;
                    }
                    let start = song.boundary((*end - voice.notes[*i + 1] as u32) as u64);
                    let fade = (song.boundary(*end as u64) - start) / 2;
                    let left = fade.saturating_sub(self.n - start) as i32;
                    let amp = voice.volume * left / fade as i32;
                    if *r & 1 == 1 {
                        amp
                    } else {
                        -amp
                    }
                }
            };
        }
        self.n += 1;
        (128 + mix).clamp(0, 255) as u8
    }
}

/// Two 8-bit unsigned samples added around the middle value, clamped.
pub fn mix(a: u8, b: u8) -> u8 {
    (a as i32 + b as i32 - 128).clamp(0, 255) as u8
}

/// A RIFF WAVE file around 8-bit mono samples, for `--render-music`.
pub fn wav(samples: &[u8]) -> Vec<u8> {
    let mut f = Vec::with_capacity(44 + samples.len());
    let len = samples.len() as u32;
    f.extend_from_slice(b"RIFF");
    f.extend_from_slice(&(36 + len).to_le_bytes());
    f.extend_from_slice(b"WAVEfmt ");
    f.extend_from_slice(&16u32.to_le_bytes());
    f.extend_from_slice(&1u16.to_le_bytes()); // PCM
    f.extend_from_slice(&1u16.to_le_bytes()); // mono
    f.extend_from_slice(&RATE.to_le_bytes());
    f.extend_from_slice(&RATE.to_le_bytes()); // bytes per second
    f.extend_from_slice(&1u16.to_le_bytes()); // block align
    f.extend_from_slice(&8u16.to_le_bytes()); // bits per sample
    f.extend_from_slice(b"data");
    f.extend_from_slice(&len.to_le_bytes());
    f.extend_from_slice(samples);
    f
}

// ---------------------------------------------------------------- Songs

/// Every song, for the budget check.
pub const SONGS: [&Song; 5] = [&THEME, &CAVERNS, &BOSS, &FREE, &VISITOR];

/// The song or effect with this id.
pub fn by_id(id: &str) -> Option<&'static Song> {
    SONGS
        .iter()
        .chain(EFFECTS.iter())
        .copied()
        .find(|s| s.id == id)
}

// The budget is checked when the game is compiled: a soundtrack over
// 16 KiB does not build.
const _: () = {
    let (mut i, mut total) = (0, 0);
    while i < SONGS.len() {
        total += SONGS[i].bytes();
        i += 1;
    }
    i = 0;
    while i < EFFECTS.len() {
        total += EFFECTS[i].bytes();
        i += 1;
    }
    assert!(total <= BUDGET, "the soundtrack is over its 16 KiB budget");
};

/// The Great Wizard's Quest: title and Laguna del Carpintero. Original
/// chiptune in C Dorian, 144 BPM, eight bars that loop.
pub const THEME: Song = Song {
    id: "theme",
    name: "The Great Wizard's Quest",
    bpm: 144,
    voices: &[
        Voice {
            wave: Wave::Pulse { duty: 2 },
            volume: 44,
            notes: THEME_LEAD,
        },
        Voice {
            wave: Wave::Pulse { duty: 4 },
            volume: 10,
            notes: THEME_HARMONY,
        },
        Voice {
            wave: Wave::Triangle,
            volume: 40,
            notes: THEME_BASS,
        },
    ],
};

/// Lead, 25 % pulse.
#[rustfmt::skip]
const THEME_LEAD: &[u8] = &[
    0x48, 2, 0x4B, 2, 0x4F, 3, 0x51, 1, 0x4F, 2, 0x4B, 2, 0x4A, 2, 0x48, 2, // Cm: C5 Eb5 G5 A5 G5 Eb5 D5 C5
    0x4D, 2, 0x51, 2, 0x54, 2, 0x51, 2, 0x4E, 1, 0x4F, 1, 0x4D, 2, 0x4A, 2, 0x00, 2, // F: F5 A5 C6 A5 F#5 G5 F5 D5 rest
    0x4B, 2, 0x4F, 2, 0x52, 3, 0x51, 1, 0x4F, 2, 0x4B, 2, 0x48, 2, 0x4A, 2, // Eb: Eb5 G5 Bb5 A5 G5 Eb5 C5 D5
    0x4A, 2, 0x4D, 2, 0x51, 2, 0x53, 2, 0x54, 3, 0x4F, 1, 0x4A, 2, 0x00, 2, // G: D5 F5 A5 B5 C6 G5 D5 rest
    0x54, 2, 0x51, 1, 0x4F, 1, 0x4B, 2, 0x4F, 2, 0x51, 3, 0x52, 1, 0x51, 2, 0x4D, 2, // F: C6 A5 G5 Eb5 G5 A5 Bb5 A5 F5
    0x52, 2, 0x4F, 2, 0x4D, 2, 0x4B, 2, 0x4A, 1, 0x4B, 1, 0x4D, 2, 0x4E, 2, 0x4F, 2, // Gm: Bb5 G5 F5 Eb5 D5 Eb5 F5 F#5 G5
    0x48, 2, 0x4B, 2, 0x4F, 2, 0x51, 2, 0x54, 2, 0x56, 2, 0x57, 2, 0x56, 2, // Cm6: C5 Eb5 G5 A5 C6 D6 Eb6 D6
    0x54, 2, 0x51, 2, 0x4F, 2, 0x4E, 1, 0x4F, 1, 0x4A, 2, 0x4B, 2, 0x48, 3, 0x00, 1, // G: C6 A5 G5 F#5 G5 D5 Eb5 C5 rest
];

/// Arpeggio, quiet 50 % pulse.
#[rustfmt::skip]
const THEME_HARMONY: &[u8] = &[
    0x3C, 1, 0x3F, 1, 0x43, 1, 0x3F, 1, 0x3C, 1, 0x3F, 1, 0x43, 1, 0x3F, 1, 0x3C, 1, 0x3F, 1, 0x43, 1, 0x3F, 1, 0x3C, 1, 0x3F, 1, 0x43, 1, 0x3F, 1, // Cm: C4 Eb4 G4 Eb4 C4 Eb4 G4 Eb4 C4 Eb4 G4 Eb4 C4 Eb4 G4 Eb4
    0x41, 1, 0x45, 1, 0x48, 1, 0x45, 1, 0x41, 1, 0x45, 1, 0x48, 1, 0x45, 1, 0x41, 1, 0x45, 1, 0x48, 1, 0x45, 1, 0x41, 1, 0x45, 1, 0x48, 1, 0x45, 1, // F: F4 A4 C5 A4 F4 A4 C5 A4 F4 A4 C5 A4 F4 A4 C5 A4
    0x3F, 1, 0x43, 1, 0x46, 1, 0x43, 1, 0x3F, 1, 0x43, 1, 0x46, 1, 0x43, 1, 0x3F, 1, 0x43, 1, 0x46, 1, 0x43, 1, 0x3F, 1, 0x43, 1, 0x46, 1, 0x43, 1, // Eb: Eb4 G4 Bb4 G4 Eb4 G4 Bb4 G4 Eb4 G4 Bb4 G4 Eb4 G4 Bb4 G4
    0x43, 1, 0x47, 1, 0x4A, 1, 0x47, 1, 0x43, 1, 0x47, 1, 0x4A, 1, 0x47, 1, 0x43, 1, 0x47, 1, 0x4A, 1, 0x47, 1, 0x43, 1, 0x47, 1, 0x4A, 1, 0x47, 1, // G: G4 B4 D5 B4 G4 B4 D5 B4 G4 B4 D5 B4 G4 B4 D5 B4
    0x41, 1, 0x45, 1, 0x48, 1, 0x45, 1, 0x41, 1, 0x45, 1, 0x48, 1, 0x45, 1, 0x41, 1, 0x45, 1, 0x48, 1, 0x45, 1, 0x41, 1, 0x45, 1, 0x48, 1, 0x45, 1, // F: F4 A4 C5 A4 F4 A4 C5 A4 F4 A4 C5 A4 F4 A4 C5 A4
    0x43, 1, 0x46, 1, 0x4A, 1, 0x46, 1, 0x43, 1, 0x46, 1, 0x4A, 1, 0x46, 1, 0x43, 1, 0x46, 1, 0x4A, 1, 0x46, 1, 0x43, 1, 0x46, 1, 0x4A, 1, 0x46, 1, // Gm: G4 Bb4 D5 Bb4 G4 Bb4 D5 Bb4 G4 Bb4 D5 Bb4 G4 Bb4 D5 Bb4
    0x3C, 1, 0x3F, 1, 0x45, 1, 0x3F, 1, 0x3C, 1, 0x3F, 1, 0x45, 1, 0x3F, 1, 0x3C, 1, 0x3F, 1, 0x45, 1, 0x3F, 1, 0x3C, 1, 0x3F, 1, 0x45, 1, 0x3F, 1, // Cm6: C4 Eb4 A4 Eb4 C4 Eb4 A4 Eb4 C4 Eb4 A4 Eb4 C4 Eb4 A4 Eb4
    0x43, 1, 0x47, 1, 0x4A, 1, 0x47, 1, 0x43, 1, 0x47, 1, 0x4A, 1, 0x47, 1, 0x43, 1, 0x47, 1, 0x4A, 1, 0x47, 1, 0x43, 1, 0x47, 1, 0x4A, 1, 0x47, 1, // G: G4 B4 D5 B4 G4 B4 D5 B4 G4 B4 D5 B4 G4 B4 D5 B4
];

/// Bass, triangle, in eighth notes.
#[rustfmt::skip]
const THEME_BASS: &[u8] = &[
    0x30, 2, 0x30, 2, 0x37, 2, 0x30, 2, 0x3C, 2, 0x30, 2, 0x37, 2, 0x30, 2, // Cm: C3 C3 G3 C3 C4 C3 G3 C3
    0x35, 2, 0x35, 2, 0x3C, 2, 0x35, 2, 0x41, 2, 0x35, 2, 0x3C, 2, 0x35, 2, // F: F3 F3 C4 F3 F4 F3 C4 F3
    0x33, 2, 0x33, 2, 0x3A, 2, 0x33, 2, 0x3F, 2, 0x33, 2, 0x3A, 2, 0x33, 2, // Eb: Eb3 Eb3 Bb3 Eb3 Eb4 Eb3 Bb3 Eb3
    0x37, 2, 0x37, 2, 0x3E, 2, 0x37, 2, 0x43, 2, 0x37, 2, 0x3E, 2, 0x37, 2, // G: G3 G3 D4 G3 G4 G3 D4 G3
    0x35, 2, 0x35, 2, 0x3C, 2, 0x35, 2, 0x41, 2, 0x35, 2, 0x3C, 2, 0x35, 2, // F: F3 F3 C4 F3 F4 F3 C4 F3
    0x37, 2, 0x37, 2, 0x3E, 2, 0x37, 2, 0x43, 2, 0x37, 2, 0x3E, 2, 0x37, 2, // Gm: G3 G3 D4 G3 G4 G3 D4 G3
    0x30, 2, 0x30, 2, 0x37, 2, 0x30, 2, 0x3C, 2, 0x30, 2, 0x37, 2, 0x30, 2, // Cm6: C3 C3 G3 C3 C4 C3 G3 C3
    0x37, 2, 0x37, 2, 0x3E, 2, 0x37, 2, 0x43, 2, 0x37, 2, 0x3E, 2, 0x37, 2, // G: G3 G3 D4 G3 G4 G3 D4 G3
];

/// Spectral Mischief: the Forgotten Caverns. Original chiptune in
/// D minor, 100 BPM, eight bars that loop. A thin lead with chromatic
/// steps, its own echo three sixteenths behind, a tiptoeing bass and
/// water dripping from the roof.
pub const CAVERNS: Song = Song {
    id: "caverns",
    name: "Spectral Mischief",
    bpm: 100,
    voices: &[
        Voice {
            wave: Wave::Pulse { duty: 1 },
            volume: 36,
            notes: CAVERNS_LEAD,
        },
        Voice {
            wave: Wave::Pulse { duty: 2 },
            volume: 14,
            notes: CAVERNS_ECHO,
        },
        Voice {
            wave: Wave::Triangle,
            volume: 44,
            notes: CAVERNS_BASS,
        },
        Voice {
            wave: Wave::Pulse { duty: 4 },
            volume: 10,
            notes: CAVERNS_DRIPS,
        },
    ],
};

/// Lead, thin 12.5 % pulse.
#[rustfmt::skip]
const CAVERNS_LEAD: &[u8] = &[
    0x4A, 3, 0x4D, 1, 0x51, 2, 0x50, 2, 0x51, 4, 0x00, 4, // Dm: D5 F5 A5 Ab5 A5
    0x56, 2, 0x55, 2, 0x56, 2, 0x4D, 2, 0x52, 4, 0x00, 2, 0x51, 2, // Bb: D6 C#6 D6 F5 Bb5 A5
    0x4F, 3, 0x52, 1, 0x56, 2, 0x57, 2, 0x56, 4, 0x00, 4, // Gm: G5 Bb5 D6 Eb6 D6
    0x55, 2, 0x52, 2, 0x51, 2, 0x4F, 2, 0x4D, 2, 0x4C, 2, 0x49, 4, // A: C#6 Bb5 A5 G5 F5 E5 C#5
    0x4A, 2, 0x00, 2, 0x4A, 1, 0x4C, 1, 0x4D, 2, 0x51, 2, 0x00, 2, 0x4D, 2, 0x4A, 2, // Dm: D5 D5 E5 F5 A5 F5 D5
    0x4B, 2, 0x4F, 2, 0x52, 4, 0x51, 1, 0x52, 1, 0x51, 2, 0x4F, 4, // Eb: Eb5 G5 Bb5 A5 Bb5 A5 G5
    0x4D, 2, 0x55, 2, 0x54, 2, 0x52, 2, 0x50, 2, 0x4D, 2, 0x49, 4, // Bbm: F5 C#6 C6 Bb5 Ab5 F5 C#5
    0x4C, 2, 0x4F, 2, 0x52, 2, 0x55, 2, 0x58, 4, 0x00, 4, // A7: E5 G5 Bb5 C#6 E6
];

/// The lead again, three sixteenths later and quiet: the cave answers.
#[rustfmt::skip]
const CAVERNS_ECHO: &[u8] = &[
    0x00, 3, 0x4A, 3, 0x4D, 1, 0x51, 2, 0x50, 2, 0x51, 4, 0x00, 1, // Dm: D5 F5 A5 Ab5 A5
    0x00, 3, 0x56, 2, 0x55, 2, 0x56, 2, 0x4D, 2, 0x52, 4, 0x00, 1, // Bb: D6 C#6 D6 F5 Bb5
    0x00, 1, 0x51, 2, 0x4F, 3, 0x52, 1, 0x56, 2, 0x57, 2, 0x56, 4, 0x00, 1, // Gm: A5 G5 Bb5 D6 Eb6 D6
    0x00, 3, 0x55, 2, 0x52, 2, 0x51, 2, 0x4F, 2, 0x4D, 2, 0x4C, 2, 0x49, 1, // A: C#6 Bb5 A5 G5 F5 E5 C#5
    0x49, 3, 0x4A, 2, 0x00, 2, 0x4A, 1, 0x4C, 1, 0x4D, 2, 0x51, 2, 0x00, 2, 0x4D, 1, // Dm: C#5 D5 D5 E5 F5 A5 F5
    0x4D, 1, 0x4A, 2, 0x4B, 2, 0x4F, 2, 0x52, 4, 0x51, 1, 0x52, 1, 0x51, 2, 0x4F, 1, // Eb: F5 D5 Eb5 G5 Bb5 A5 Bb5 A5 G5
    0x4F, 3, 0x4D, 2, 0x55, 2, 0x54, 2, 0x52, 2, 0x50, 2, 0x4D, 2, 0x49, 1, // Bbm: G5 F5 C#6 C6 Bb5 Ab5 F5 C#5
    0x49, 3, 0x4C, 2, 0x4F, 2, 0x52, 2, 0x55, 2, 0x58, 4, 0x00, 1, // A7: C#5 E5 G5 Bb5 C#6 E6
];

/// Bass, triangle, tiptoeing in staccato quarter notes.
#[rustfmt::skip]
const CAVERNS_BASS: &[u8] = &[
    0x26, 1, 0x00, 3, 0x2D, 1, 0x00, 3, 0x32, 1, 0x00, 3, 0x2D, 1, 0x00, 3, // Dm: D2 A2 D3 A2
    0x22, 1, 0x00, 3, 0x29, 1, 0x00, 3, 0x2E, 1, 0x00, 3, 0x29, 1, 0x00, 3, // Bb: Bb1 F2 Bb2 F2
    0x2B, 1, 0x00, 3, 0x32, 1, 0x00, 3, 0x37, 1, 0x00, 3, 0x32, 1, 0x00, 3, // Gm: G2 D3 G3 D3
    0x21, 1, 0x00, 3, 0x28, 1, 0x00, 3, 0x2D, 1, 0x00, 3, 0x28, 1, 0x00, 3, // A: A1 E2 A2 E2
    0x26, 1, 0x00, 3, 0x2D, 1, 0x00, 3, 0x32, 1, 0x00, 3, 0x2D, 1, 0x00, 3, // Dm: D2 A2 D3 A2
    0x27, 1, 0x00, 3, 0x2E, 1, 0x00, 3, 0x33, 1, 0x00, 3, 0x2E, 1, 0x00, 3, // Eb: Eb2 Bb2 Eb3 Bb2
    0x22, 1, 0x00, 3, 0x29, 1, 0x00, 3, 0x2E, 1, 0x00, 3, 0x29, 1, 0x00, 3, // Bbm: Bb1 F2 Bb2 F2
    0x21, 1, 0x00, 3, 0x22, 1, 0x00, 3, 0x23, 1, 0x00, 3, 0x25, 1, 0x00, 3, // A7: A1 Bb1 B1 C#2
];

/// Drips: two high notes per bar, off the beat.
#[rustfmt::skip]
const CAVERNS_DRIPS: &[u8] = &[
    0x00, 6, 0x56, 1, 0x00, 7, 0x51, 1, 0x00, 1, // Dm: D6 A5
    0x00, 6, 0x56, 1, 0x00, 7, 0x52, 1, 0x00, 1, // Bb: D6 Bb5
    0x00, 6, 0x56, 1, 0x00, 7, 0x4F, 1, 0x00, 1, // Gm: D6 G5
    0x00, 6, 0x55, 1, 0x00, 7, 0x58, 1, 0x00, 1, // A: C#6 E6
    0x00, 6, 0x59, 1, 0x00, 7, 0x56, 1, 0x00, 1, // Dm: F6 D6
    0x00, 6, 0x57, 1, 0x00, 7, 0x52, 1, 0x00, 1, // Eb: Eb6 Bb5
    0x00, 6, 0x55, 1, 0x00, 7, 0x52, 1, 0x00, 1, // Bbm: C#6 Bb5
    0x00, 6, 0x55, 1, 0x00, 7, 0x4F, 1, 0x00, 1, // A7: C#6 G5
];

/// The Last Spell: the arena of The Proprietor. Original chiptune in
/// A minor, 160 BPM, eight bars that loop, with drums.
pub const BOSS: Song = Song {
    id: "boss",
    name: "The Last Spell",
    bpm: 160,
    voices: &[
        Voice {
            wave: Wave::Pulse { duty: 2 },
            volume: 38,
            notes: BOSS_LEAD,
        },
        Voice {
            wave: Wave::Pulse { duty: 4 },
            volume: 10,
            notes: BOSS_HARMONY,
        },
        Voice {
            wave: Wave::Triangle,
            volume: 42,
            notes: BOSS_BASS,
        },
        Voice {
            wave: Wave::Noise,
            volume: 22,
            notes: BOSS_DRUMS,
        },
    ],
};

/// The Daemon Is Free!: the epilogue. Original chiptune in C major,
/// 132 BPM, eight bars that loop.
pub const FREE: Song = Song {
    id: "epilogue",
    name: "The Daemon Is Free!",
    bpm: 132,
    voices: &[
        Voice {
            wave: Wave::Pulse { duty: 2 },
            volume: 40,
            notes: FREE_LEAD,
        },
        Voice {
            wave: Wave::Pulse { duty: 1 },
            volume: 12,
            notes: FREE_STABS,
        },
        Voice {
            wave: Wave::Triangle,
            volume: 40,
            notes: FREE_BASS,
        },
        Voice {
            wave: Wave::Noise,
            volume: 16,
            notes: FREE_DRUMS,
        },
    ],
};

/// Lead, 25 % pulse.
#[rustfmt::skip]
const BOSS_LEAD: &[u8] = &[
    0x51, 3, 0x4C, 1, 0x51, 2, 0x53, 2, 0x54, 4, 0x53, 2, 0x51, 2, // Am: A5 E5 A5 B5 C6 B5 A5
    0x4D, 2, 0x51, 2, 0x54, 3, 0x56, 1, 0x54, 2, 0x51, 2, 0x4D, 4, // F: F5 A5 C6 D6 C6 A5 F5
    0x4F, 2, 0x53, 2, 0x56, 3, 0x58, 1, 0x56, 2, 0x53, 2, 0x4F, 2, 0x51, 1, 0x53, 1, // G: G5 B5 D6 E6 D6 B5 G5 A5 B5
    0x50, 4, 0x53, 4, 0x58, 6, 0x00, 2, // E: Ab5 B5 E6
    0x51, 2, 0x54, 2, 0x58, 2, 0x54, 2, 0x51, 2, 0x4C, 2, 0x51, 2, 0x54, 2, // Am: A5 C6 E6 C6 A5 E5 A5 C6
    0x59, 4, 0x58, 2, 0x56, 2, 0x54, 4, 0x51, 4, // F: F6 E6 D6 C6 A5
    0x56, 2, 0x59, 2, 0x58, 2, 0x56, 2, 0x54, 2, 0x53, 2, 0x51, 2, 0x50, 2, // Dm: D6 F6 E6 D6 C6 B5 A5 Ab5
    0x53, 3, 0x51, 1, 0x50, 2, 0x4C, 2, 0x4A, 2, 0x4C, 2, 0x50, 2, 0x53, 2, // E7: B5 A5 Ab5 E5 D5 E5 Ab5 B5
];

/// Rising arpeggio in sixteenths, quiet 50 % pulse.
#[rustfmt::skip]
const BOSS_HARMONY: &[u8] = &[
    0x39, 1, 0x3C, 1, 0x40, 1, 0x45, 1, 0x39, 1, 0x3C, 1, 0x40, 1, 0x45, 1, 0x39, 1, 0x3C, 1, 0x40, 1, 0x45, 1, 0x39, 1, 0x3C, 1, 0x40, 1, 0x45, 1, // Am: A3 C4 E4 A4 A3 C4 E4 A4 A3 C4 E4 A4 A3 C4 E4 A4
    0x35, 1, 0x39, 1, 0x3C, 1, 0x41, 1, 0x35, 1, 0x39, 1, 0x3C, 1, 0x41, 1, 0x35, 1, 0x39, 1, 0x3C, 1, 0x41, 1, 0x35, 1, 0x39, 1, 0x3C, 1, 0x41, 1, // F: F3 A3 C4 F4 F3 A3 C4 F4 F3 A3 C4 F4 F3 A3 C4 F4
    0x37, 1, 0x3B, 1, 0x3E, 1, 0x43, 1, 0x37, 1, 0x3B, 1, 0x3E, 1, 0x43, 1, 0x37, 1, 0x3B, 1, 0x3E, 1, 0x43, 1, 0x37, 1, 0x3B, 1, 0x3E, 1, 0x43, 1, // G: G3 B3 D4 G4 G3 B3 D4 G4 G3 B3 D4 G4 G3 B3 D4 G4
    0x38, 1, 0x3B, 1, 0x40, 1, 0x44, 1, 0x38, 1, 0x3B, 1, 0x40, 1, 0x44, 1, 0x38, 1, 0x3B, 1, 0x40, 1, 0x44, 1, 0x38, 1, 0x3B, 1, 0x40, 1, 0x44, 1, // E: Ab3 B3 E4 Ab4 Ab3 B3 E4 Ab4 Ab3 B3 E4 Ab4 Ab3 B3 E4 Ab4
    0x39, 1, 0x3C, 1, 0x40, 1, 0x45, 1, 0x39, 1, 0x3C, 1, 0x40, 1, 0x45, 1, 0x39, 1, 0x3C, 1, 0x40, 1, 0x45, 1, 0x39, 1, 0x3C, 1, 0x40, 1, 0x45, 1, // Am: A3 C4 E4 A4 A3 C4 E4 A4 A3 C4 E4 A4 A3 C4 E4 A4
    0x35, 1, 0x39, 1, 0x3C, 1, 0x41, 1, 0x35, 1, 0x39, 1, 0x3C, 1, 0x41, 1, 0x35, 1, 0x39, 1, 0x3C, 1, 0x41, 1, 0x35, 1, 0x39, 1, 0x3C, 1, 0x41, 1, // F: F3 A3 C4 F4 F3 A3 C4 F4 F3 A3 C4 F4 F3 A3 C4 F4
    0x32, 1, 0x35, 1, 0x39, 1, 0x3E, 1, 0x32, 1, 0x35, 1, 0x39, 1, 0x3E, 1, 0x32, 1, 0x35, 1, 0x39, 1, 0x3E, 1, 0x32, 1, 0x35, 1, 0x39, 1, 0x3E, 1, // Dm: D3 F3 A3 D4 D3 F3 A3 D4 D3 F3 A3 D4 D3 F3 A3 D4
    0x38, 1, 0x3B, 1, 0x3E, 1, 0x40, 1, 0x38, 1, 0x3B, 1, 0x3E, 1, 0x40, 1, 0x38, 1, 0x3B, 1, 0x3E, 1, 0x40, 1, 0x38, 1, 0x3B, 1, 0x3E, 1, 0x40, 1, // E7: Ab3 B3 D4 E4 Ab3 B3 D4 E4 Ab3 B3 D4 E4 Ab3 B3 D4 E4
];

/// Bass, triangle, octaves in eighth notes.
#[rustfmt::skip]
const BOSS_BASS: &[u8] = &[
    0x2D, 2, 0x39, 2, 0x2D, 2, 0x39, 2, 0x2D, 2, 0x39, 2, 0x2D, 2, 0x39, 2, // Am: A2 A3 A2 A3 A2 A3 A2 A3
    0x29, 2, 0x35, 2, 0x29, 2, 0x35, 2, 0x29, 2, 0x35, 2, 0x29, 2, 0x35, 2, // F: F2 F3 F2 F3 F2 F3 F2 F3
    0x2B, 2, 0x37, 2, 0x2B, 2, 0x37, 2, 0x2B, 2, 0x37, 2, 0x2B, 2, 0x37, 2, // G: G2 G3 G2 G3 G2 G3 G2 G3
    0x28, 2, 0x34, 2, 0x28, 2, 0x34, 2, 0x28, 2, 0x34, 2, 0x28, 2, 0x34, 2, // E: E2 E3 E2 E3 E2 E3 E2 E3
    0x2D, 2, 0x39, 2, 0x2D, 2, 0x39, 2, 0x2D, 2, 0x39, 2, 0x2D, 2, 0x39, 2, // Am: A2 A3 A2 A3 A2 A3 A2 A3
    0x29, 2, 0x35, 2, 0x29, 2, 0x35, 2, 0x29, 2, 0x35, 2, 0x29, 2, 0x35, 2, // F: F2 F3 F2 F3 F2 F3 F2 F3
    0x26, 2, 0x32, 2, 0x26, 2, 0x32, 2, 0x26, 2, 0x32, 2, 0x26, 2, 0x32, 2, // Dm: D2 D3 D2 D3 D2 D3 D2 D3
    0x28, 2, 0x34, 2, 0x28, 2, 0x34, 2, 0x28, 2, 0x34, 2, 0x28, 2, 0x34, 2, // E7: E2 E3 E2 E3 E2 E3 E2 E3
];

/// Drums: hat on every eighth, snare on beats 2 and 4, a roll at the end.
#[rustfmt::skip]
const BOSS_DRUMS: &[u8] = &[
    0x74, 1, 0x00, 1, 0x74, 1, 0x00, 1, 0x64, 1, 0x00, 1, 0x74, 1, 0x00, 1, 0x74, 1, 0x00, 1, 0x74, 1, 0x00, 1, 0x64, 1, 0x00, 1, 0x74, 1, 0x00, 1, // Am: hat hat snare hat hat hat snare hat
    0x74, 1, 0x00, 1, 0x74, 1, 0x00, 1, 0x64, 1, 0x00, 1, 0x74, 1, 0x00, 1, 0x74, 1, 0x00, 1, 0x74, 1, 0x00, 1, 0x64, 1, 0x00, 1, 0x74, 1, 0x00, 1, // F: hat hat snare hat hat hat snare hat
    0x74, 1, 0x00, 1, 0x74, 1, 0x00, 1, 0x64, 1, 0x00, 1, 0x74, 1, 0x00, 1, 0x74, 1, 0x00, 1, 0x74, 1, 0x00, 1, 0x64, 1, 0x00, 1, 0x74, 1, 0x00, 1, // G: hat hat snare hat hat hat snare hat
    0x74, 1, 0x00, 1, 0x74, 1, 0x00, 1, 0x64, 1, 0x00, 1, 0x74, 1, 0x00, 1, 0x74, 1, 0x00, 1, 0x74, 1, 0x00, 1, 0x64, 1, 0x00, 1, 0x74, 1, 0x00, 1, // E: hat hat snare hat hat hat snare hat
    0x74, 1, 0x00, 1, 0x74, 1, 0x00, 1, 0x64, 1, 0x00, 1, 0x74, 1, 0x00, 1, 0x74, 1, 0x00, 1, 0x74, 1, 0x00, 1, 0x64, 1, 0x00, 1, 0x74, 1, 0x00, 1, // Am: hat hat snare hat hat hat snare hat
    0x74, 1, 0x00, 1, 0x74, 1, 0x00, 1, 0x64, 1, 0x00, 1, 0x74, 1, 0x00, 1, 0x74, 1, 0x00, 1, 0x74, 1, 0x00, 1, 0x64, 1, 0x00, 1, 0x74, 1, 0x00, 1, // F: hat hat snare hat hat hat snare hat
    0x74, 1, 0x00, 1, 0x74, 1, 0x00, 1, 0x64, 1, 0x00, 1, 0x74, 1, 0x00, 1, 0x74, 1, 0x00, 1, 0x74, 1, 0x00, 1, 0x64, 1, 0x00, 1, 0x74, 1, 0x00, 1, // Dm: hat hat snare hat hat hat snare hat
    0x74, 1, 0x00, 1, 0x74, 1, 0x00, 1, 0x64, 1, 0x00, 1, 0x74, 1, 0x00, 1, 0x74, 1, 0x00, 1, 0x74, 1, 0x00, 1, 0x64, 1, 0x64, 1, 0x64, 1, 0x64, 1, // E7: hat hat snare hat hat hat snare snare snare snare
];

/// Lead, 25 % pulse.
#[rustfmt::skip]
const FREE_LEAD: &[u8] = &[
    0x4C, 2, 0x4F, 2, 0x54, 4, 0x53, 2, 0x54, 2, 0x56, 2, 0x58, 2, // C: E5 G5 C6 B5 C6 D6 E6
    0x54, 4, 0x51, 2, 0x54, 2, 0x58, 4, 0x56, 2, 0x54, 2, // Am: C6 A5 C6 E6 D6 C6
    0x51, 2, 0x54, 2, 0x59, 4, 0x58, 2, 0x56, 2, 0x54, 2, 0x51, 2, // F: A5 C6 F6 E6 D6 C6 A5
    0x53, 2, 0x56, 2, 0x5B, 6, 0x59, 2, 0x58, 2, 0x56, 2, // G: B5 D6 G6 F6 E6 D6
    0x58, 2, 0x54, 2, 0x4F, 2, 0x54, 2, 0x58, 2, 0x5B, 2, 0x58, 2, 0x54, 2, // C: E6 C6 G5 C6 E6 G6 E6 C6
    0x50, 2, 0x53, 2, 0x58, 4, 0x56, 2, 0x53, 2, 0x50, 2, 0x4C, 2, // E7: Ab5 B5 E6 D6 B5 Ab5 E5
    0x51, 2, 0x54, 2, 0x59, 2, 0x5D, 2, 0x5B, 2, 0x59, 2, 0x56, 2, 0x53, 2, // F G: A5 C6 F6 A6 G6 F6 D6 B5
    0x54, 6, 0x4F, 2, 0x54, 4, 0x00, 4, // C: C6 G5 C6
];

/// Chord stabs off the beat, thin 12.5 % pulse.
#[rustfmt::skip]
const FREE_STABS: &[u8] = &[
    0x00, 2, 0x40, 2, 0x00, 2, 0x43, 2, 0x00, 2, 0x40, 2, 0x00, 2, 0x43, 2, // C: E4 G4 E4 G4
    0x00, 2, 0x3C, 2, 0x00, 2, 0x40, 2, 0x00, 2, 0x3C, 2, 0x00, 2, 0x40, 2, // Am: C4 E4 C4 E4
    0x00, 2, 0x41, 2, 0x00, 2, 0x45, 2, 0x00, 2, 0x41, 2, 0x00, 2, 0x45, 2, // F: F4 A4 F4 A4
    0x00, 2, 0x3E, 2, 0x00, 2, 0x43, 2, 0x00, 2, 0x3E, 2, 0x00, 2, 0x43, 2, // G: D4 G4 D4 G4
    0x00, 2, 0x40, 2, 0x00, 2, 0x43, 2, 0x00, 2, 0x40, 2, 0x00, 2, 0x43, 2, // C: E4 G4 E4 G4
    0x00, 2, 0x3E, 2, 0x00, 2, 0x44, 2, 0x00, 2, 0x3E, 2, 0x00, 2, 0x44, 2, // E7: D4 Ab4 D4 Ab4
    0x00, 2, 0x41, 2, 0x00, 2, 0x45, 2, 0x00, 2, 0x3E, 2, 0x00, 2, 0x43, 2, // F G: F4 A4 D4 G4
    0x00, 2, 0x40, 2, 0x00, 2, 0x43, 2, 0x00, 2, 0x40, 2, 0x00, 2, 0x43, 2, // C: E4 G4 E4 G4
];

/// Bass, triangle: root and fifth in quarter notes.
#[rustfmt::skip]
const FREE_BASS: &[u8] = &[
    0x30, 4, 0x37, 4, 0x30, 4, 0x37, 4, // C: C3 G3 C3 G3
    0x2D, 4, 0x34, 4, 0x2D, 4, 0x34, 4, // Am: A2 E3 A2 E3
    0x29, 4, 0x30, 4, 0x29, 4, 0x30, 4, // F: F2 C3 F2 C3
    0x2B, 4, 0x32, 4, 0x2B, 4, 0x32, 4, // G: G2 D3 G2 D3
    0x30, 4, 0x37, 4, 0x30, 4, 0x37, 4, // C: C3 G3 C3 G3
    0x28, 4, 0x2F, 4, 0x28, 4, 0x2F, 4, // E7: E2 B2 E2 B2
    0x29, 4, 0x30, 4, 0x2B, 4, 0x32, 4, // F G: F2 C3 G2 D3
    0x30, 4, 0x37, 4, 0x30, 4, 0x37, 4, // C: C3 G3 C3 G3
];

/// Drums: hat off the beat, snare on 2 and 4.
#[rustfmt::skip]
const FREE_DRUMS: &[u8] = &[
    0x00, 2, 0x74, 2, 0x64, 2, 0x74, 2, 0x00, 2, 0x74, 2, 0x64, 2, 0x74, 2, // C: hat snare hat hat snare hat
    0x00, 2, 0x74, 2, 0x64, 2, 0x74, 2, 0x00, 2, 0x74, 2, 0x64, 2, 0x74, 2, // Am: hat snare hat hat snare hat
    0x00, 2, 0x74, 2, 0x64, 2, 0x74, 2, 0x00, 2, 0x74, 2, 0x64, 2, 0x74, 2, // F: hat snare hat hat snare hat
    0x00, 2, 0x74, 2, 0x64, 2, 0x74, 2, 0x00, 2, 0x74, 2, 0x64, 2, 0x74, 2, // G: hat snare hat hat snare hat
    0x00, 2, 0x74, 2, 0x64, 2, 0x74, 2, 0x00, 2, 0x74, 2, 0x64, 2, 0x74, 2, // C: hat snare hat hat snare hat
    0x00, 2, 0x74, 2, 0x64, 2, 0x74, 2, 0x00, 2, 0x74, 2, 0x64, 2, 0x74, 2, // E7: hat snare hat hat snare hat
    0x00, 2, 0x74, 2, 0x64, 2, 0x74, 2, 0x00, 2, 0x74, 2, 0x64, 2, 0x74, 2, // F G: hat snare hat hat snare hat
    0x00, 2, 0x74, 2, 0x64, 2, 0x74, 2, 0x64, 1, 0x64, 1, 0x64, 2, 0x00, 4, // C: hat snare hat snare snare snare
];

/// Lights over the Pánuco: the Puente Tampico, where the visitor waits.
/// Original chiptune in C Lydian (the raised fourth sounds far away),
/// 96 BPM, eight bars that loop.
pub const VISITOR: Song = Song {
    id: "visitor",
    name: "Lights over the Panuco",
    bpm: 96,
    voices: &[
        Voice {
            wave: Wave::Triangle,
            volume: 44,
            notes: VISITOR_LEAD,
        },
        Voice {
            wave: Wave::Pulse { duty: 1 },
            volume: 12,
            notes: VISITOR_BLEEPS,
        },
        Voice {
            wave: Wave::Pulse { duty: 4 },
            volume: 16,
            notes: VISITOR_BASS,
        },
        Voice {
            wave: Wave::Noise,
            volume: 10,
            notes: VISITOR_DRUMS,
        },
    ],
};

/// Lead, triangle: long notes like a theremin.
#[rustfmt::skip]
const VISITOR_LEAD: &[u8] = &[
    0x4C, 4, 0x4F, 2, 0x53, 6, 0x51, 1, 0x53, 1, 0x54, 2, // Cmaj7: E5 G5 B5 A5 B5 C6
    0x4E, 6, 0x4C, 1, 0x4E, 1, 0x51, 8, // D/C: F#5 E5 F#5 A5
    0x4F, 2, 0x53, 2, 0x58, 8, 0x56, 2, 0x53, 2, // Cmaj7: G5 B5 E6 D6 B5
    0x51, 4, 0x4E, 4, 0x4A, 8, // D/C: A5 F#5 D5
    0x4A, 4, 0x4D, 2, 0x51, 6, 0x4F, 2, 0x4D, 2, // Bbmaj7: D5 F5 A5 G5 F5
    0x4C, 6, 0x4F, 2, 0x54, 8, // Am7: E5 G5 C6
    0x4B, 4, 0x4F, 4, 0x54, 4, 0x52, 2, 0x4F, 2, // Abmaj7: Eb5 G5 C6 Bb5 G5
    0x4A, 2, 0x4D, 2, 0x4F, 4, 0x54, 4, 0x53, 4, // G7sus: D5 F5 G5 C6 B5
];

/// Bleeps of a ship's computer: a chord tone every three sixteenths, three against four.
#[rustfmt::skip]
const VISITOR_BLEEPS: &[u8] = &[
    0x60, 1, 0x00, 2, 0x64, 1, 0x00, 2, 0x67, 1, 0x00, 2, 0x6B, 1, 0x00, 2, 0x60, 1, 0x00, 2, 0x00, 1, // Cmaj7: C7 E7 G7 B7 C7
    0x66, 1, 0x00, 2, 0x69, 1, 0x00, 2, 0x60, 1, 0x00, 2, 0x62, 1, 0x00, 2, 0x66, 1, 0x00, 2, 0x00, 1, // D/C: F#7 A7 C7 D7 F#7
    0x67, 1, 0x00, 2, 0x6B, 1, 0x00, 2, 0x60, 1, 0x00, 2, 0x64, 1, 0x00, 2, 0x67, 1, 0x00, 2, 0x00, 1, // Cmaj7: G7 B7 C7 E7 G7
    0x60, 1, 0x00, 2, 0x62, 1, 0x00, 2, 0x66, 1, 0x00, 2, 0x69, 1, 0x00, 2, 0x60, 1, 0x00, 2, 0x00, 1, // D/C: C7 D7 F#7 A7 C7
    0x5E, 1, 0x00, 2, 0x62, 1, 0x00, 2, 0x65, 1, 0x00, 2, 0x69, 1, 0x00, 2, 0x5E, 1, 0x00, 2, 0x00, 1, // Bbmaj7: Bb6 D7 F7 A7 Bb6
    0x60, 1, 0x00, 2, 0x64, 1, 0x00, 2, 0x67, 1, 0x00, 2, 0x5D, 1, 0x00, 2, 0x60, 1, 0x00, 2, 0x00, 1, // Am7: C7 E7 G7 A6 C7
    0x63, 1, 0x00, 2, 0x67, 1, 0x00, 2, 0x5C, 1, 0x00, 2, 0x60, 1, 0x00, 2, 0x63, 1, 0x00, 2, 0x00, 1, // Abmaj7: Eb7 G7 Ab6 C7 Eb7
    0x65, 1, 0x00, 2, 0x5B, 1, 0x00, 2, 0x60, 1, 0x00, 2, 0x62, 1, 0x00, 2, 0x65, 1, 0x00, 2, 0x00, 1, // G7sus: F7 G6 C7 D7 F7
];

/// Bass, soft pulse: root, octave, fifth.
#[rustfmt::skip]
const VISITOR_BASS: &[u8] = &[
    0x24, 6, 0x30, 2, 0x2B, 6, 0x30, 2, // Cmaj7: C2 C3 G2 C3
    0x24, 6, 0x30, 2, 0x2B, 6, 0x30, 2, // D/C: C2 C3 G2 C3
    0x24, 6, 0x30, 2, 0x2B, 6, 0x30, 2, // Cmaj7: C2 C3 G2 C3
    0x24, 6, 0x30, 2, 0x2B, 6, 0x30, 2, // D/C: C2 C3 G2 C3
    0x22, 6, 0x2E, 2, 0x29, 6, 0x2E, 2, // Bbmaj7: Bb1 Bb2 F2 Bb2
    0x21, 6, 0x2D, 2, 0x28, 6, 0x2D, 2, // Am7: A1 A2 E2 A2
    0x20, 6, 0x2C, 2, 0x27, 6, 0x2C, 2, // Abmaj7: Ab1 Ab2 Eb2 Ab2
    0x1F, 6, 0x2B, 2, 0x26, 6, 0x2B, 2, // G7sus: G1 G2 D2 G2
];

/// A faint hat after each beat.
#[rustfmt::skip]
const VISITOR_DRUMS: &[u8] = &[
    0x00, 2, 0x74, 1, 0x00, 1, 0x00, 2, 0x74, 1, 0x00, 1, 0x00, 2, 0x74, 1, 0x00, 1, 0x00, 2, 0x74, 1, 0x00, 1, // Cmaj7: hat hat hat hat
    0x00, 2, 0x74, 1, 0x00, 1, 0x00, 2, 0x74, 1, 0x00, 1, 0x00, 2, 0x74, 1, 0x00, 1, 0x00, 2, 0x74, 1, 0x00, 1, // D/C: hat hat hat hat
    0x00, 2, 0x74, 1, 0x00, 1, 0x00, 2, 0x74, 1, 0x00, 1, 0x00, 2, 0x74, 1, 0x00, 1, 0x00, 2, 0x74, 1, 0x00, 1, // Cmaj7: hat hat hat hat
    0x00, 2, 0x74, 1, 0x00, 1, 0x00, 2, 0x74, 1, 0x00, 1, 0x00, 2, 0x74, 1, 0x00, 1, 0x00, 2, 0x74, 1, 0x00, 1, // D/C: hat hat hat hat
    0x00, 2, 0x74, 1, 0x00, 1, 0x00, 2, 0x74, 1, 0x00, 1, 0x00, 2, 0x74, 1, 0x00, 1, 0x00, 2, 0x74, 1, 0x00, 1, // Bbmaj7: hat hat hat hat
    0x00, 2, 0x74, 1, 0x00, 1, 0x00, 2, 0x74, 1, 0x00, 1, 0x00, 2, 0x74, 1, 0x00, 1, 0x00, 2, 0x74, 1, 0x00, 1, // Am7: hat hat hat hat
    0x00, 2, 0x74, 1, 0x00, 1, 0x00, 2, 0x74, 1, 0x00, 1, 0x00, 2, 0x74, 1, 0x00, 1, 0x00, 2, 0x74, 1, 0x00, 1, // Abmaj7: hat hat hat hat
    0x00, 2, 0x74, 1, 0x00, 1, 0x00, 2, 0x74, 1, 0x00, 1, 0x00, 2, 0x74, 1, 0x00, 1, 0x00, 2, 0x74, 1, 0x00, 1, // G7sus: hat hat hat hat
];

// ---------------------------------------------------------- Sound effects

/// Effects in the order of `game::Sfx` bits; when several start in the
/// same tick, the last one wins.
pub const EFFECTS: [&Song; 7] = [&FIRE, &HIT, &SHIELD, &LOCK, &CAULDRON, &BOSS_HURT, &OUCH];

const fn effect(id: &'static str, bpm: u32, voices: &'static [Voice]) -> Song {
    Song {
        id,
        name: id,
        bpm,
        voices,
    }
}

/// A cast: a short hiss that falls in pitch. 62 ms.
pub const FIRE: Song = effect(
    "fire",
    1200,
    &[Voice {
        wave: Wave::Noise,
        volume: 26,
        notes: &[112, 1, 108, 1, 104, 1, 100, 2],
    }],
);

/// A fireball hits a goblin or an orc.
pub const HIT: Song = effect(
    "hit",
    1200,
    &[Voice {
        wave: Wave::Pulse { duty: 4 },
        volume: 30,
        notes: &[84, 1, 76, 1, 69, 2],
    }],
);

/// The shield holds: two thin clinks.
pub const SHIELD: Song = effect(
    "shield",
    1200,
    &[Voice {
        wave: Wave::Pulse { duty: 1 },
        volume: 26,
        notes: &[91, 1, 0, 1, 91, 2],
    }],
);

/// A lock breaks: a bright "ting" a fifth higher.
pub const LOCK: Song = effect(
    "lock",
    1200,
    &[Voice {
        wave: Wave::Pulse { duty: 2 },
        volume: 30,
        notes: &[96, 1, 0, 1, 103, 3],
    }],
);

/// Cauldron Chaos: a cauldron taken, C E G C up the octave.
pub const CAULDRON: Song = effect(
    "cauldron",
    600,
    &[Voice {
        wave: Wave::Pulse { duty: 2 },
        volume: 30,
        notes: &[84, 1, 88, 1, 91, 1, 96, 3],
    }],
);

/// The Proprietor is hurt: a low groan.
pub const BOSS_HURT: Song = effect(
    "boss-hurt",
    900,
    &[Voice {
        wave: Wave::Triangle,
        volume: 50,
        notes: &[57, 1, 52, 1, 45, 3],
    }],
);

/// The Wizard loses a life: four falling notes.
pub const OUCH: Song = effect(
    "ouch",
    480,
    &[Voice {
        wave: Wave::Pulse { duty: 4 },
        volume: 30,
        notes: &[76, 1, 72, 1, 67, 1, 60, 3],
    }],
);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn soundtrack_fits_the_budget() {
        let total: usize = SONGS.iter().chain(EFFECTS.iter()).map(|s| s.bytes()).sum();
        assert!(total <= BUDGET, "{total} bytes");
    }

    #[test]
    fn songs_are_well_formed() {
        for s in SONGS.iter().chain(EFFECTS.iter()) {
            assert!(s.voices.len() <= 4);
            for v in s.voices {
                assert_eq!(v.notes.len() % 2, 0, "{}", s.name);
                assert!(v.notes.chunks(2).all(|n| n[0] < 120 && n[1] > 0));
                let len: u32 = v.notes.chunks(2).map(|n| n[1] as u32).sum();
                assert_eq!(len, s.sixteenths(), "{}: voices must line up", s.name);
            }
        }
        assert_eq!(THEME.sixteenths(), 8 * 16);
        assert_eq!(THEME.len_samples(), 294_000); // 13.33 s: 8 bars at 144 BPM
    }

    #[test]
    fn notes_sound_at_their_pitch() {
        static LEAD: [Voice; 1] = [Voice {
            wave: Wave::Pulse { duty: 4 },
            volume: 40,
            notes: THEME_LEAD,
        }];
        static SOLO: Song = Song {
            id: "solo",
            name: "lead",
            bpm: 144,
            voices: &LEAD,
        };
        let mut p = Player::new(&SOLO);
        // The first note, C5 for two sixteenths, sounds for 4 018 samples.
        let mut buf = vec![0u8; 4_000];
        p.fill(&mut buf);
        let rises = buf.windows(2).filter(|w| w[0] < 128 && w[1] >= 128).count() as f64;
        let hz = rises * RATE as f64 / buf.len() as f64;
        assert!((hz - 523.25).abs() < 6.0, "{hz} Hz");
    }

    #[test]
    fn every_domain_has_a_song() {
        for d in &crate::level::DOMAINS {
            assert!(by_id(d.song).is_some(), "{}: no song {:?}", d.name, d.song);
        }
        assert_eq!(by_id("caverns").map(|s| s.name), Some("Spectral Mischief"));
        assert!(by_id("epilogue").is_some(), "the epilogue's song");
    }

    #[test]
    fn effects_are_short_and_play_once() {
        for e in EFFECTS {
            assert!(e.len_samples() < RATE as u64 / 4, "{}: under 0.25 s", e.id);
            let mut out = vec![128; e.len_samples() as usize + 1000];
            let mut p = Player::new(e);
            p.mix_into(&mut out);
            assert!(p.finished(), "{}", e.id);
            assert!(out[..500].iter().any(|&s| s != 128), "{}: audible", e.id);
            assert!(
                out[out.len() - 1000..].iter().all(|&s| s == 128),
                "{}: once",
                e.id
            );
        }
        use crate::game::sfx;
        let bits = [
            sfx::FIRE,
            sfx::HIT,
            sfx::SHIELD,
            sfx::LOCK,
            sfx::CAULDRON,
            sfx::BOSS_HURT,
            sfx::OUCH,
        ];
        let ids = [
            "fire",
            "hit",
            "shield",
            "lock",
            "cauldron",
            "boss-hurt",
            "ouch",
        ];
        for (i, e) in EFFECTS.iter().enumerate() {
            assert_eq!(
                (bits[i], e.id),
                (1 << i, ids[i]),
                "bit order matches EFFECTS"
            );
        }
        assert_eq!(mix(128, 200), 200);
        assert_eq!(mix(250, 250), 255);
        assert_eq!(mix(5, 5), 0);
    }

    #[test]
    fn drums_hiss_then_fade() {
        static HIT: Song = Song {
            id: "hit",
            name: "hit",
            bpm: 120,
            voices: &[Voice {
                wave: Wave::Noise,
                volume: 40,
                notes: &[116, 4],
            }],
        };
        let mut out = vec![0; HIT.len_samples() as usize];
        Player::new(&HIT).fill(&mut out);
        let loud = |r: std::ops::Range<usize>| out[r].iter().map(|&s| (s as i32 - 128).abs()).max();
        let half = out.len() / 2;
        assert!(loud(0..500).unwrap() >= 30, "starts loud");
        assert!(out[..500].iter().any(|&s| s > 128) && out[..500].iter().any(|&s| s < 128));
        assert_eq!(
            loud(half..out.len()),
            Some(0),
            "silent after half its length"
        );
    }

    #[test]
    fn the_cave_answers_three_sixteenths_later() {
        fn unroll(notes: &[u8]) -> Vec<u8> {
            notes
                .chunks(2)
                .flat_map(|n| vec![n[0]; n[1] as usize])
                .collect()
        }
        let lead = unroll(CAVERNS_LEAD);
        let echo = unroll(CAVERNS_ECHO);
        assert_eq!(CAVERNS.len_samples(), 423_360); // 19.2 s: 8 bars at 100 BPM
        for k in 0..lead.len() {
            assert_eq!(echo[(k + 3) % lead.len()], lead[k], "sixteenth {k}");
        }
    }

    #[test]
    fn the_loop_is_seamless() {
        let len = THEME.len_samples() as usize;
        let mut p = Player::new(&THEME);
        let mut buf = vec![0u8; 2 * len];
        p.fill(&mut buf);
        assert!(
            buf[..len] == buf[len..],
            "the second loop differs from the first"
        );
        assert!(buf.iter().any(|&s| s != 128));
    }

    #[test]
    fn wav_header_is_valid() {
        let f = wav(&[128; 10]);
        assert_eq!(f.len(), 54);
        assert_eq!(&f[..4], b"RIFF");
        assert_eq!(u32::from_le_bytes(f[24..28].try_into().unwrap()), RATE);
        assert_eq!(u32::from_le_bytes(f[40..44].try_into().unwrap()), 10);
    }
}

//! Master palette: the only source of color in the game. Every sprite and
//! background stores indices into this table.

/// Reference RGB for each index.
pub const PALETTE: [(u8, u8, u8); 16] = [
    (0x10, 0x18, 0x27), // 0 night
    (0x23, 0x38, 0x53), // 1 navy
    (0x3B, 0x60, 0x7D), // 2 slate blue
    (0x70, 0xA9, 0xB6), // 3 teal
    (0x23, 0x46, 0x38), // 4 dark green
    (0x54, 0x80, 0x4B), // 5 green
    (0x65, 0x47, 0x35), // 6 brown
    (0xB6, 0x8B, 0x56), // 7 tan
    (0xE4, 0xB1, 0x84), // 8 skin
    (0xC5, 0xC8, 0xC4), // 9 light gray
    (0xF7, 0xE6, 0xAB), // A cream
    (0xB4, 0x48, 0x45), // B red
    (0xE5, 0x84, 0x43), // C orange
    (0x76, 0x61, 0x8D), // D purple
    (0x53, 0x57, 0x66), // E dark gray
    (0xEA, 0xF3, 0xE7), // F white
];

/// Hand-picked xterm-256 equivalents. Nearest-color matching turns the
/// dark blues and greens gray; this keeps the hue first.
pub const ANSI256: [u8; 16] = [
    233, 236, 24, 73, 22, 65, 94, 137, 180, 251, 223, 131, 172, 96, 240, 255,
];

/// 16-color ANSI equivalents for `--colors=16`. There is no orange: index 12
/// maps to bright yellow, not bright red, so the fireball never reads as
/// the boss's red Panic shots.
pub const ANSI16: [u8; 16] = [0, 4, 12, 6, 2, 10, 3, 11, 11, 7, 15, 1, 11, 5, 8, 15];

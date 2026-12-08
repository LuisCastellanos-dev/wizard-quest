//! Master palette (GDD §3.3). The only source of color in the game.

/// Reference RGB for each index.
pub const PALETTE: [(u8, u8, u8); 16] = [
    (0x00, 0x00, 0x00), // 0 black
    (0x14, 0x1B, 0x38), // 1 night blue
    (0x29, 0x3E, 0x9B), // 2 deep blue
    (0x54, 0x75, 0xED), // 3 bright blue
    (0x40, 0x24, 0x5F), // 4 dark purple
    (0x87, 0x58, 0xB7), // 5 light purple
    (0x85, 0x0B, 0x19), // 6 dark red
    (0xDA, 0x18, 0x25), // 7 vivid red
    (0xF0, 0xB4, 0x8C), // 8 skin (was an unused light red)
    (0x21, 0x64, 0x3A), // 9 dark green
    (0x43, 0xCB, 0x63), // A bright green
    (0xF4, 0xC4, 0x45), // B gold
    (0x65, 0xDA, 0xE9), // C cyan
    (0x78, 0x51, 0x37), // D brown
    (0xB9, 0xC2, 0xD3), // E silver gray
    (0xF5, 0xF4, 0xEC), // F ivory white
];

/// 16-color ANSI equivalents for `--colors=16`.
pub const ANSI16: [u8; 16] = [0, 0, 4, 12, 5, 13, 1, 9, 9, 2, 10, 11, 14, 3, 7, 15];

/// Hand-picked xterm-256 equivalents. Nearest-RGB matching turned blue 2
/// teal and the dark purples and greens gray; this keeps the hue first.
pub const ANSI256: [u8; 16] = [16, 17, 26, 69, 54, 97, 88, 160, 216, 22, 77, 221, 80, 94, 251, 255];

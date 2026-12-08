//! Paleta maestra (GDD §3.3). Única fuente de color del juego.

/// RGB de referencia de cada índice.
pub const PALETTE: [(u8, u8, u8); 16] = [
    (0x00, 0x00, 0x00), // 0 negro
    (0x14, 0x1B, 0x38), // 1 azul noche
    (0x29, 0x3E, 0x9B), // 2 azul profundo
    (0x54, 0x75, 0xED), // 3 azul brillante
    (0x40, 0x24, 0x5F), // 4 morado oscuro
    (0x87, 0x58, 0xB7), // 5 morado claro
    (0x85, 0x0B, 0x19), // 6 rojo oscuro
    (0xDA, 0x18, 0x25), // 7 rojo vivo
    (0xF0, 0xB4, 0x8C), // 8 piel (antes rojo claro, sin uso)
    (0x21, 0x64, 0x3A), // 9 verde oscuro
    (0x43, 0xCB, 0x63), // A verde brillante
    (0xF4, 0xC4, 0x45), // B oro
    (0x65, 0xDA, 0xE9), // C cian
    (0x78, 0x51, 0x37), // D marrón
    (0xB9, 0xC2, 0xD3), // E gris plata
    (0xF5, 0xF4, 0xEC), // F blanco marfil
];

/// Color ANSI de 16 para `--colors=16`.
pub const ANSI16: [u8; 16] = [0, 0, 4, 12, 5, 13, 1, 9, 9, 2, 10, 11, 14, 3, 7, 15];

/// Equivalentes en xterm-256 elegidos a mano: la distancia RGB pasaba el
/// azul 2 a turquesa y los morados y verdes oscuros a gris; aquí se
/// conserva el tono antes que la luminosidad exacta.
pub const ANSI256: [u8; 16] = [16, 17, 26, 69, 54, 97, 88, 160, 216, 22, 77, 221, 80, 94, 251, 255];

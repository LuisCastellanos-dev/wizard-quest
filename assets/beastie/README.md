# assets/beastie — fuera del repositorio público

BSD Daemon Copyright 1988 by Marshall Kirk McKusick. All Rights Reserved.

Los sprites de Beastie van en `beastie.rs` dentro de esta carpeta y solo
se compilan con `cargo build --features beastie`. El archivo está en
`.gitignore`: no se publica hasta contar con autorización escrita de su
titular para distribuirlo. Sin esa opción, el juego usa un compañero
original (`COMPANION_GAME` en `src/sprites.rs`).

`beastie.rs` debe definir, con el tipo y el decodificador de
`src/sprites.rs`:

    use crate::sprites::{decode, Sprite};
    pub static BEASTIE_GAME: Sprite<12, 16> = decode([ /* 16 filas */ ]);
    pub static BEASTIE_ART: Sprite<32, 32> = decode([ /* 32 filas */ ]);

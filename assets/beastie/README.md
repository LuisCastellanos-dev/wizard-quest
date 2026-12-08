# assets/beastie: kept out of the public repository

BSD Daemon Copyright 1988 by Marshall Kirk McKusick. All Rights Reserved.

Beastie sprites go in `beastie.rs` in this folder and only build with
`cargo build --features beastie`. The file is listed in `.gitignore` and
is not published until the copyright holder grants written permission to
distribute it. Without the feature, the game uses an original companion
(`COMPANION` in `src/art.rs`).

`beastie.rs` must define, using the type and decoder from
`src/sprites.rs` and the palette indices of `src/assets.rs`:

    use crate::sprites::{decode, Sprite};
    pub static BEASTIE_GAME: Sprite<12, 16> = decode([ /* 16 rows */ ]);
    pub static BEASTIE_ART: Sprite<32, 32> = decode([ /* 32 rows */ ]);

`BEASTIE_GAME` is drawn at (60, 24) after the last domain is cleared.

# The Wizard of Tampico — P0 (escena de prueba)

Prototipo del juego en Rust, sin dependencias externas. P0 solo dibuja
escenas estáticas para validar el estilo en terminal: no lee teclado ni
tiene física todavía.

```sh
cargo build --release
./target/release/wizard-quest              # escena; 24 bits si COLORTERM lo anuncia
./target/release/wizard-quest --title      # Wizard 32×32
./target/release/wizard-quest --colors=256 # o --colors=16, --colors=24, --ascii
cargo test
```

## Arte y licencias

| Ruta | Contenido | Licencia |
|---|---|---|
| `src/` | Código y sprites originales (Wizard, escenario, compañero provisional) | BSD-2-Clause |
| `assets/beastie/` | Sprites de Beastie, solo con `--features beastie` | Sujetos a autorización; `*.rs` en `.gitignore` |
| `tools/` | `png2sprite.py` y la paleta del juego para editores | BSD-2-Clause |

BSD Daemon Copyright 1988 by Marshall Kirk McKusick. All Rights Reserved.
Proyecto no oficial; no implica respaldo del FreeBSD Project.

Para dibujar: usar la paleta de `tools/` en el editor, dibujar a tamaño
real (12×16 en juego, 32×32 en título) y convertir con
`python3 tools/png2sprite.py cuadro.png --name WIZARD_IDLE --rust`.

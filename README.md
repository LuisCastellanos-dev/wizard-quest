# The Wizard of Tampico — P1 (movimiento)

Prototipo del juego en Rust, sin dependencias externas. P1: el Wizard
camina y salta en una escena con suelo, una plataforma y la jaula.
Requiere una terminal de al menos 80×23. Probado en Linux Mint y FreeBSD.

```sh
cargo build --release
./target/release/wizard-quest              # 24 bits si COLORTERM lo anuncia; si no, 256
./target/release/wizard-quest --title      # Wizard 32×32 (estático)
./target/release/wizard-quest --colors=256 # o --colors=16, --colors=24, --ascii
cargo test
```

Controles: ← → o A D para caminar; ↑, W o espacio para saltar; Q, Esc o
Ctrl-C para salir. La terminal no informa cuándo se suelta una tecla, así
que cada pulsación mueve unos cuadros y la repetición del teclado los
prolonga. Sin terminal (salida redirigida) imprime un solo cuadro.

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

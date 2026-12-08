#!/usr/bin/env python3
"""
png2sprite — convierte un PNG dibujado a tamaño real con la paleta del juego
en la matriz de texto que usa wizard-quest (assets/*.txt).

Reglas: cada píxel debe ser exactamente un color de la paleta (o
transparente, alfa 0). Un color fuera de paleta es un error, no se
aproxima: así el sprite queda como lo dibujaste.

Salida: secciones con encabezado `[nombre ancho alto]` seguidas de las
filas (0-F = paleta, `.` = transparente), el mismo formato que
assets/*/sprites.txt.

Con --rust, emite en cambio constantes para src/sprites.rs o
assets/beastie/beastie.rs:
    pub static NOMBRE: Sprite<W, H> = decode([ b"....", ... ]);

Uso:
    python3 png2sprite.py wizard_idle.png --name wizard_idle >> sprites.txt
    python3 png2sprite.py wizard_idle.png --name WIZARD_IDLE --rust
    python3 png2sprite.py hoja.png --frame 16x16 --name wizard_walk >> sprites.txt
      (corta una tira o rejilla en cuadros: wizard_walk_00, wizard_walk_01…;
       los cuadros totalmente transparentes se omiten)

Requiere Pillow (solo para esta herramienta; el juego no lo usa).
"""
import argparse
import sys
from pathlib import Path

from PIL import Image

PALETTE = ["000000", "141B38", "293E9B", "5475ED", "40245F", "8758B7", "850B19", "DA1825",
           "F0B48C", "21643A", "43CB63", "F4C445", "65DAE9", "785137", "B9C2D3", "F5F4EC"]
LOOKUP = {tuple(int(h[i:i + 2], 16) for i in (0, 2, 4)): "0123456789ABCDEF"[n]
          for n, h in enumerate(PALETTE)}


def to_rows(img: Image.Image, origin: str) -> list[str]:
    rows, bad = [], {}
    for y in range(img.height):
        row = ""
        for x in range(img.width):
            r, g, b, a = img.getpixel((x, y))
            if a == 0:
                row += "."
            elif a != 255 or (r, g, b) not in LOOKUP:
                bad.setdefault((r, g, b, a), (x, y))
                row += "?"
            else:
                row += LOOKUP[(r, g, b)]
        rows.append(row)
    if bad:
        for color, (x, y) in list(bad.items())[:10]:
            print(f"{origin}: color fuera de paleta #{color[0]:02X}{color[1]:02X}{color[2]:02X} "
                  f"alfa={color[3]} en ({x},{y})", file=sys.stderr)
        raise SystemExit(1)
    return rows


def section(name: str, rows: list[str], rust: bool = False) -> str:
    if rust:
        body = "\n".join(f'    b"{r}",' for r in rows)
        return (f"pub static {name.upper()}: Sprite<{len(rows[0])}, {len(rows)}> = decode([\n"
                f"{body}\n]);\n\n")
    return f"[{name} {len(rows[0])} {len(rows)}]\n" + "\n".join(rows) + "\n"


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("png", type=Path)
    ap.add_argument("--name", required=True, help="nombre del cuadro (o prefijo con --frame)")
    ap.add_argument("--frame", help="tamaño de cuadro WxH para cortar una hoja")
    ap.add_argument("--rust", action="store_true", help="emitir constantes de Rust")
    args = ap.parse_args()
    img = Image.open(args.png).convert("RGBA")
    if not args.frame:
        sys.stdout.write(section(args.name, to_rows(img, args.png.name), args.rust))
        return
    w, h = (int(v) for v in args.frame.lower().split("x"))
    if img.width % w or img.height % h:
        raise SystemExit(f"la hoja {img.width}x{img.height} no es múltiplo de {w}x{h}")
    n = 0
    for fy in range(0, img.height, h):
        for fx in range(0, img.width, w):
            rows = to_rows(img.crop((fx, fy, fx + w, fy + h)), f"{args.png.name}[{n}]")
            if all(set(r) == {"."} for r in rows):
                continue
            sys.stdout.write(section(f"{args.name}_{n:02d}", rows, args.rust))
            n += 1


if __name__ == "__main__":
    main()

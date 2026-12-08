#!/usr/bin/env python3
"""
png2sprite: turn a PNG drawn at real size with the game palette into a
Rust sprite constant for src/sprites.rs (or assets/beastie/beastie.rs).

Every pixel must be exactly a palette color or fully transparent (alpha 0).
An off-palette color is an error and is never approximated, so the sprite
stays exactly as drawn.

Usage:
    python3 png2sprite.py wizard_idle.png --name WIZARD_IDLE
    python3 png2sprite.py sheet.png --frame 12x16 --name WIZARD_WALK
      (slices a strip or grid into WIZARD_WALK_00, WIZARD_WALK_01, ...;
       fully transparent frames are skipped)

Output:
    pub static WIZARD_IDLE: Sprite<12, 16> = decode([ b"....", ... ]);

Needs Pillow (only this tool does; the game does not).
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
            print(f"{origin}: off-palette color #{color[0]:02X}{color[1]:02X}{color[2]:02X} "
                  f"alpha={color[3]} at ({x},{y})", file=sys.stderr)
        raise SystemExit(1)
    return rows


def constant(name: str, rows: list[str]) -> str:
    body = "\n".join(f'    b"{r}",' for r in rows)
    return f"pub static {name.upper()}: Sprite<{len(rows[0])}, {len(rows)}> = decode([\n{body}\n]);\n\n"


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("png", type=Path)
    ap.add_argument("--name", required=True, help="constant name (prefix with --frame)")
    ap.add_argument("--frame", help="frame size WxH to slice a sheet")
    args = ap.parse_args()
    img = Image.open(args.png).convert("RGBA")
    if not args.frame:
        sys.stdout.write(constant(args.name, to_rows(img, args.png.name)))
        return
    w, h = (int(v) for v in args.frame.lower().split("x"))
    if img.width % w or img.height % h:
        raise SystemExit(f"sheet {img.width}x{img.height} is not a multiple of {w}x{h}")
    n = 0
    for fy in range(0, img.height, h):
        for fx in range(0, img.width, w):
            rows = to_rows(img.crop((fx, fy, fx + w, fy + h)), f"{args.png.name}[{n}]")
            if all(set(r) == {"."} for r in rows):
                continue
            sys.stdout.write(constant(f"{args.name}_{n:02d}", rows))
            n += 1


if __name__ == "__main__":
    main()

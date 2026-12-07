#!/usr/bin/env python3
"""Renders the Lucide icons, the icons of just UI, into a glyph atlas: the
icons of justScript programs (`icon: "house"`) and of the system's just UI
components.

Output: rootfs/system/gui/symbols.bin, gzipped, in the format of the font
atlas (tools/assets/gen_fonts.py): two faces of the same icons, at 20 and
at 40 pixels (for screens with two pixels per unit; the size field of a face
is its size, so the atlas draws sharply with Fonts::double_sizes). Code
points are the ones of the font, the names are in justScript's table
(system/libs/arcc-core/src/ui/icons.rs).

Lucide: ISC License (tools/assets/fonts/LICENSE-Lucide.txt).

Usage: tools/assets/gen_symbols.py [output]
"""
import gzip
import os
import re
import struct
import sys

from PIL import Image, ImageDraw, ImageFont

HERE = os.path.dirname(os.path.abspath(__file__))
FONT = os.path.join(HERE, "fonts", "Lucide.ttf")
TABLE = os.path.join(HERE, "..", "..", "system", "libs", "arcc-core", "src", "ui", "icons.rs")
SIZES = [20, 40]


def codes():
    with open(TABLE) as f:
        found = {int(c, 16) for c in re.findall(r"'\\u\{([0-9a-f]+)\}'", f.read())}
    return sorted(found)


def render(size, points):
    font = ImageFont.truetype(FONT, size)
    ascent, descent = font.getmetrics()
    glyphs = []
    for code in points:
        ch = chr(code)
        left, top, right, bottom = font.getbbox(ch, anchor="ls")
        advance = round(font.getlength(ch))
        w, h = max(0, right - left), max(0, bottom - top)
        if w == 0 or h == 0:
            glyphs.append((code, 0, 0, 0, 0, advance, b""))
            continue
        img = Image.new("L", (w, h), 0)
        ImageDraw.Draw(img).text((-left, -top), ch, font=font, fill=255, anchor="ls")
        glyphs.append((code, w, h, left, top, advance, img.tobytes()))
    return ascent, ascent + descent, glyphs


def main():
    out = sys.argv[1] if len(sys.argv) > 1 else os.path.join(HERE, "..", "..", "rootfs", "system", "gui", "symbols.bin")
    points = codes()
    header = bytearray(b"JFNT" + struct.pack("<HH", 1, len(SIZES)))
    tables, data = bytearray(), bytearray()
    for size in SIZES:
        ascent, line, glyphs = render(size, points)
        tables += struct.pack("<HHhH", size, line, ascent, len(glyphs))
        for code, w, h, x, y, adv, mask in glyphs:
            assert w < 256 and h < 256 and -128 <= x < 128 and -128 <= y < 128 and adv < 256, chr(code)
            tables += struct.pack("<IBBbbBBI", code, w, h, x, y, adv, 0, len(data))
            data += mask
    blob = gzip.compress(bytes(header + tables + data), 9, mtime=0)
    with open(out, "wb") as f:
        f.write(blob)
    print(f"{out}: {len(points)} icons, {len(blob)} bytes")


if __name__ == "__main__":
    main()

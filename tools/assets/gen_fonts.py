#!/usr/bin/env python3
"""Renders the GUI fonts into an anti-aliased glyph atlas for the kernel.

The kernel has no font rasterizer: it draws text from alpha masks rendered
here, once, with Pillow. Output: system/kernel/assets/fonts.bin, and with
--sharp the same faces at twice the size for screens with two pixels per
unit (system/kernel/assets/fonts@2x.bin.gz, gzipped). With --persian the
Persian and Arabic letters that go with those faces, gzipped, which the
system reads from its volume only when a text has them
(rootfs/system/gui/persian.bin, and persian@2x.bin with --sharp).

Format (little-endian):
    "JFNT" u16 version=1, u16 font count
    per font:  u16 size, u16 line height, i16 ascent, u16 glyph count,
               then per glyph: u32 code point, u8 width, u8 height,
               i8 x offset, i8 y offset (top of the mask relative to the
               baseline, negative is up), u8 advance, u8 pad,
               u32 offset of the mask in the data area
    data area: one byte of coverage (0-255) per mask pixel, row by row

Fonts: Allo by Josh Puckett (SIL Open Font License, in tools/assets/fonts,
the typeface of just UI; a variable font, rendered at the weight and
optical size each use asks for), DejaVu Sans Mono (Bitstream Vera licence)
for the terminal, and Noto Sans Arabic (SIL Open Font License) for the
Persian glyphs Allo does not have; see system/kernel/assets/LICENSES.md.

Usage: tools/assets/gen_fonts.py [--sharp] [--persian] [output]
"""
import struct
import sys

from PIL import Image, ImageDraw, ImageFont

import os

SANS = os.path.join(os.path.dirname(os.path.abspath(__file__)), "fonts", "Allo.ttf")
DEJAVU = "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf"
# Allo has no Arabic letters: they come from Noto Sans Arabic (Debian's
# fonts-noto-core). The terminal's font has its own.
NOTO_ARABIC = "/usr/share/fonts/truetype/noto/NotoSansArabic-Regular.ttf"
NOTO_ARABIC_BOLD = "/usr/share/fonts/truetype/noto/NotoSansArabic-Bold.ttf"

TEXT = [chr(c) for c in range(0x20, 0x7F)] + list("àèéìòùÀÈÉÌÒÙçÇ°·…–—€«»‘’“”×÷±²³•©−★→›£§äöüÄÖÜß„´µ")
DIGITS = list(" 0123456789:.,-")
# Persian and Arabic: the shapes the letters take next to each other, which
# system/libs/justgfx/src/rtl.rs chooses from (Unicode's presentation
# forms; the letters themselves are not needed), the digits, the
# punctuation and the vowels of the Persian keyboard (ISIRI 9147).
PERSIAN = [chr(c) for r in (
    (0x0640, 0x0640), (0x060C, 0x060C), (0x061B, 0x061B), (0x061F, 0x061F),
    (0x064B, 0x0656), (0x0670, 0x0670),                     # vowels
    (0x0660, 0x066C), (0x06F0, 0x06F9),                     # digits, ٪ ٫ ٬
    (0xFB50, 0xFB51), (0xFB56, 0xFB59), (0xFB7A, 0xFB7D), (0xFB8A, 0xFB8B),
    (0xFB8E, 0xFB95), (0xFBA4, 0xFBA5), (0xFBE8, 0xFBE9), (0xFBFC, 0xFBFF),
    (0xFD3E, 0xFD3F), (0xFDFC, 0xFDFC), (0xFE80, 0xFEFC),
) for c in range(r[0], r[1] + 1)]
VOWELS = {chr(c) for c in range(0x064B, 0x0657)} | {"\u0670"}

# (file, pixel size, characters, weight) — the order is the font id in the
# kernel. The weight applies to the variable Allo only.
FONTS = [
    (SANS, 14, TEXT, 400),                  # 0 body
    (SANS, 14, TEXT, 560),                  # 1 body, strong
    (SANS, 12, TEXT, 400),                  # 2 small
    (SANS, 18, TEXT, 500),                  # 3 heading
    (SANS, 32, TEXT, 500),                  # 4 title
    (SANS, 64, DIGITS, 400),                # 5 big clock
    (DEJAVU, 14, TEXT, None),               # 6 terminal
    (SANS, 22, TEXT, 500),                  # 7 logo / buttons
    (SANS, 11, TEXT, 600),                  # 8 spaced capitals ("OGGI")
    (SANS, 16, TEXT, 400),                  # 9 to 12: large plain text, regular
    (SANS, 20, TEXT, 400),                  #   (the control centre)
    (SANS, 24, TEXT, 400),
    (SANS, 30, TEXT, 400),
    # 13 to 26: the dynamic bar and the windows (docs/design/dynamic-bar).
    (SANS, 13, TEXT, 500),                  # 13 launchpad labels
    (SANS, 15, TEXT, 500),                  # 14 window titles
    (SANS, 15, TEXT, 600),                  # 15 tile names
    (SANS, 16, TEXT, 600),                  # 16 notification title, account
    (SANS, 17, TEXT, 400),                  # 17 the search field
    (SANS, 18, TEXT, 600),                  # 18 subpage headers
    (SANS, 20, TEXT, 600),                  # 19 song title, power question
    (SANS, 22, TEXT, 600),                  # 20 account name, battery
    (SANS, 22, TEXT, 450),                  # 21 the desktop clock
    (SANS, 26, DIGITS + list("⌫"), 400),    # 22 PIN keypad
    (SANS, 120, DIGITS, 300),               # 23 the lock screen's clock
    (SANS, 13, TEXT, 600),                  # 24 slider values
]


def load(path, size, weight, optical=None):
    font = ImageFont.truetype(path, size)
    if weight is not None:
        axes = []
        for a in font.get_variation_axes():
            name = a["name"].decode() if isinstance(a["name"], bytes) else a["name"]
            if "Weight" in name:
                axes.append(weight)
            elif "Optical" in name:
                # The optical size is the size the text is read at: twice the
                # pixels on a sharper screen are the same size to the eye.
                axes.append(max(a["minimum"], min(a["maximum"], optical or size)))
            else:
                axes.append(a["default"])
        font.set_variation_by_axes(axes)
    return font


def render(path, size, chars, weight=None, optical=None):
    font = load(path, size, weight, optical)
    # One letter at a time: no shaping by Pillow.
    noto = ImageFont.truetype(NOTO_ARABIC_BOLD if (weight or 400) >= 560 else NOTO_ARABIC, size, layout_engine=ImageFont.Layout.BASIC)
    ascent, descent = font.getmetrics()
    glyphs = []
    for ch in chars:
        face = font
        if ch in PERSIAN:
            if path == SANS:
                face = noto
            elif not has(font, ch):
                continue
        left, top, right, bottom = face.getbbox(ch, anchor="ls")
        advance = 0 if ch in VOWELS else round(face.getlength(ch))
        if ch == " ":
            # Spaces rounded down to whole pixels run words together at the
            # small sizes.
            advance = max(advance, round(size * 0.28))
        w, h = max(0, right - left), max(0, bottom - top)
        if w == 0 or h == 0:
            glyphs.append((ord(ch), 0, 0, 0, 0, advance, b""))
            continue
        img = Image.new("L", (w, h), 0)
        ImageDraw.Draw(img).text((-left, -top), ch, font=face, fill=255, anchor="ls")
        glyphs.append((ord(ch), w, h, left, top, advance, img.tobytes()))
    return ascent, ascent + descent, glyphs


def has(font, ch):
    """Has the font a glyph for `ch`? (Else it draws the one it draws for
    a character that does not exist.)"""
    a, b = font.getmask(ch), font.getmask("\U000F1234")
    return a.size != b.size or bytes(a) != bytes(b)


def main():
    options = [a for a in sys.argv[1:] if a.startswith("--")]
    args = [a for a in sys.argv[1:] if not a.startswith("--")]
    sharp, persian = "--sharp" in options, "--persian" in options
    out = args[0] if args else {
        (False, False): "system/kernel/assets/fonts.bin",
        (True, False): "system/kernel/assets/fonts@2x.bin.gz",
        (False, True): "rootfs/system/gui/persian.bin",
        (True, True): "rootfs/system/gui/persian@2x.bin",
    }[sharp, persian]
    # The Persian letters for the same faces, in the same order: a face with
    # digits only has none.
    faces = [(p, s, (PERSIAN if c is TEXT or p == DEJAVU else []) if persian else c, wt) for p, s, c, wt in FONTS]
    if sharp:
        fonts = [(p, s * 2, c, s * 2, wt, s) for p, s, c, wt in faces]
    else:
        fonts = [(p, s, c, s, wt, None) for p, s, c, wt in faces]
    header = bytearray(b"JFNT" + struct.pack("<HH", 1, len(fonts)))
    data = bytearray()
    tables = bytearray()
    for path, size, chars, tag, weight, optical in fonts:
        ascent, line, glyphs = render(path, size, chars, weight, optical)
        tables += struct.pack("<HHhH", tag, line, ascent, len(glyphs))
        for code, w, h, x, y, adv, mask in glyphs:
            # Glyphs taller than 128 above the baseline keep the rest of
            # their offset in the spare byte.
            up = max(0, -128 - y)
            assert w < 256 and h < 256 and -128 <= x < 128 and -128 <= y + up < 128 and up < 256 and adv < 256, (path, size, chr(code))
            tables += struct.pack("<IBBbbBBI", code, w, h, x, y + up, adv, up, len(data))
            data += mask
    blob = bytes(header + tables + data)
    if sharp or persian:
        import gzip
        blob = gzip.compress(blob, 9, mtime=0)
    with open(out, "wb") as f:
        f.write(blob)
    print(f"{out}: {len(fonts)} fonts, {len(blob)} bytes")


if __name__ == "__main__":
    main()

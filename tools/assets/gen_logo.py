#!/usr/bin/env python3
"""Makes the justOS logo the system draws (the first setup): the symbol
and the "justOS" wordmark, cut from the brand banner.

Input: docs/brand/justos-banner.png (the logo in cream and orange on
#141414). Output: logo.qoi, the logo alone on a transparent background,
cream and orange, with smooth edges.

Usage: tools/assets/gen_logo.py [banner] [output]
"""
import os
import sys

from PIL import Image

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import qoi  # noqa: E402

BG = (0x14, 0x14, 0x14)
CREAM = (0xF2, 0xEF, 0xE6)
ORANGE = (0xFF, 0x5A, 0x1F)


def main():
    root = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
    src = sys.argv[1] if len(sys.argv) > 1 else os.path.join(root, "docs/brand/justos-banner.png")
    out = sys.argv[2] if len(sys.argv) > 2 else os.path.join(root, "rootfs/system/gui/logo.qoi")
    im = Image.open(src).convert("RGB")
    w, h = im.size
    px = im.load()
    rgba = Image.new("RGBA", (w, h))
    dst = rgba.load()
    for y in range(h):
        for x in range(w):
            r, g, b = px[x, y]
            # Orange where red stands well above blue; its alpha from red,
            # the cream's from green (the channels that differ most from
            # the background).
            if r - b > 40:
                a = (r - BG[0]) / (ORANGE[0] - BG[0])
                col = ORANGE
            else:
                a = (g - BG[1]) / (CREAM[1] - BG[1])
                col = CREAM
            a = max(0.0, min(1.0, a))
            dst[x, y] = col + (round(a * 255),) if a > 0.02 else (0, 0, 0, 0)
    box = rgba.getchannel("A").point(lambda v: 255 if v > 8 else 0).getbbox()
    logo = rgba.crop(box)
    os.makedirs(os.path.dirname(out), exist_ok=True)
    with open(out, "wb") as f:
        f.write(qoi.encode(logo.width, logo.height, logo.tobytes()))
    print(f"{out}: {logo.width}x{logo.height}")


if __name__ == "__main__":
    main()

#!/usr/bin/env python3
"""The README's animated demo (docs/screenshots/demo.gif) from the
screenshots of scripts/gui/demo.steps (the GUI test workflow with
steps=demo and setup=empty: its artifact gui-demo).

The boot is played fast, one frame a quarter of a second; frames that
look the same as the one before are dropped and their time added to it
(at boot, up to a second and a half).

Usage: scripts/demo-gif.py <shots folder> [out.gif] [width]
Needs Pillow.
"""
import os
import sys

from PIL import Image, ImageChops

# (shot, milliseconds on screen)
FRAMES = [(f"b{i:02d}", 250) for i in range(1, 26)] + [
    ("s1", 700), ("s2", 700), ("s3", 600), ("s4", 700),
    ("d1", 900), ("d2", 1300),
    ("l1", 700), ("l2", 600), ("l3", 800),
    ("t1", 700), ("t2", 350), ("t3", 350), ("t4", 700),
    ("t5", 800), ("t6", 900), ("t7", 2800),
    ("c1", 2000),
    ("f1", 1200), ("f2", 2800),
]


def same(a, b):
    """True when two frames differ in almost no pixel."""
    diff = ImageChops.difference(a, b).convert("L").point(lambda v: 255 if v > 24 else 0)
    return diff.getbbox() is None or sum(diff.histogram()[255:]) < 40


def main():
    folder = sys.argv[1]
    out = sys.argv[2] if len(sys.argv) > 2 else "docs/screenshots/demo.gif"
    width = int(sys.argv[3]) if len(sys.argv) > 3 else 800

    frames, times = [], []
    for name, ms in FRAMES:
        path = os.path.join(folder, name + ".png")
        if not os.path.exists(path):
            print(f"demo-gif: no {name}.png, left out", file=sys.stderr)
            continue
        img = Image.open(path).convert("RGB")
        img = img.resize((width, img.height * width // img.width), Image.Resampling.LANCZOS)
        if frames and same(frames[-1], img):
            # A boot screen that waits (the welcome before Enter) stays
            # only as long as its first frame and one more.
            times[-1] = min(times[-1] + ms, 1500) if name.startswith("b") else times[-1] + ms
            continue
        frames.append(img)
        times.append(ms)

    pal = [f.quantize(colors=256, method=Image.Quantize.MEDIANCUT, dither=Image.Dither.NONE) for f in frames]
    pal[0].save(out, save_all=True, append_images=pal[1:], duration=times, loop=0,
                optimize=True, disposal=1)
    print(f"demo-gif: {out}, {len(frames)} frames, {sum(times) / 1000:.1f} s, "
          f"{os.path.getsize(out) // 1024} KiB")


if __name__ == "__main__":
    main()

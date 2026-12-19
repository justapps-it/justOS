#!/usr/bin/env python3
"""9:16 "icon reveal" loop: a 5x4 grid of justOS icons that comes in zoomed
and blurred, shrinks, then springs to size under a fixed caption. One cycle
is 8 beats at 120 BPM, so it loops cleanly under most trending sounds.

Usage: python3 tools/assets/sneakpeek/infinity.py [out.mp4]
Env:   CAPTION="line one|line two"   CYCLES=2
"""
import math, os, subprocess, sys
from multiprocessing import Pool
from PIL import Image, ImageDraw, ImageFilter, ImageFont

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "../../.."))
OUT = sys.argv[1] if len(sys.argv) > 1 else os.path.join(ROOT, "justos-icons-reveal.mp4")
W, H, FPS = 1080, 1920, 60
CYCLE = 4.0
CYCLES = int(os.environ.get("CYCLES", "2"))
CAPTION = os.environ.get("CAPTION", "A first look at the|new justOS icons").split("|")
BOLD = "/usr/share/fonts/opentype/inter/InterDisplay-Bold.otf"

ICON_DIR = os.path.join(ROOT, "tools/assets/src/ticly-sequoia")
GRID = ["files", "calendar", "photos", "music", "store",
        "notes", "settings", "terminal", "calculator", "clock",
        "paint", "magnifier", "recorder", "activity", "reminders",
        "info", "disks", "snipping", "text-editor", "emoji"]
COLS, ROWS = 5, 4
CELL, ICON = 186, 138
CX, CY = W / 2, 1080           # grid centre
ICONS = [Image.open(os.path.join(ICON_DIR, f"justos-{n}.png")).convert("RGBA") for n in GRID]


def clamp(x, a=0.0, b=1.0):
    return max(a, min(b, x))


def ease_out(t, p=3):
    t = clamp(t)
    return 1 - (1 - t) ** p


def spring(t, damp=7.5, freq=1.55):
    if t <= 0:
        return 0.0
    return 1 - math.exp(-damp * t) * math.cos(2 * math.pi * freq * t)


# timing inside one cycle (seconds)
T0, T_SMALL, T_UP = 0.08, 0.62, 0.70
Z_BIG, Z_SMALL = 4.2, 0.5


def zoom(lt):
    """Grid scale and how far the zoom-in still is (1 = start, 0 = settled)."""
    if lt < T_SMALL:
        p = ease_out((lt - T0) / (T_SMALL - T0), 3)
        return Z_BIG * (Z_SMALL / Z_BIG) ** p, 1 - p
    if lt < T_UP:
        return Z_SMALL, 0.0
    return Z_SMALL + (1 - Z_SMALL) * spring(lt - T_UP), 0.0


def caption_layer():
    layer = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    d = ImageDraw.Draw(layer)
    f = ImageFont.truetype(BOLD, 74)
    y = CY - ROWS * CELL / 2 - 250
    for i, line in enumerate(CAPTION):
        d.text((W / 2, y + i * 88), line, font=f, fill=(0, 0, 0, 255), anchor="mm")
    return layer


CAPTION_IMG = caption_layer()
_cache = {}


def icon_at(i, size):
    key = (i, size)
    if key not in _cache:
        if len(_cache) > 600:
            _cache.clear()
        _cache[key] = ICONS[i].resize((size, size), Image.LANCZOS)
    return _cache[key]


def place(c, im, x, y):
    """Composite with sub-pixel accuracy so slow moves don't jitter."""
    ix, iy = math.floor(x - im.width / 2), math.floor(y - im.height / 2)
    fx, fy = (x - im.width / 2) - ix, (y - im.height / 2) - iy
    if fx > 0.02 or fy > 0.02:
        im = im.transform((im.width + 1, im.height + 1), Image.AFFINE, (1, 0, -fx, 0, 1, -fy), Image.BILINEAR)
    c.alpha_composite(im, (ix, iy)) if 0 <= ix and 0 <= iy and ix + im.width <= W and iy + im.height <= H \
        else _clip_composite(c, im, ix, iy)


def _clip_composite(c, im, ix, iy):
    x0, y0 = max(0, -ix), max(0, -iy)
    x1, y1 = min(im.width, W - ix), min(im.height, H - iy)
    if x1 > x0 and y1 > y0:
        c.alpha_composite(im.crop((x0, y0, x1, y1)), (ix + x0, iy + y0))


def frame(i):
    t = i / FPS
    lt = t % CYCLE
    c = Image.new("RGBA", (W, H), (255, 255, 255, 255))
    z, rest = zoom(lt)
    if lt >= T0:
        for k, im in enumerate(ICONS):
            r, col = divmod(k, COLS)
            dx = (col - (COLS - 1) / 2) * CELL
            dy = (r - (ROWS - 1) / 2) * CELL
            dist = math.hypot(dx / CELL, dy / CELL) / 2.5          # 0 centre .. ~1 corners
            spread = 1 + 0.9 * rest * dist                          # outer icons start further out
            x = CX + dx * z * spread
            y = CY + dy * z * spread
            size = ICON * z * (1 + 0.35 * rest * dist)
            if size < 4 or x + size < 0 or x - size > W or y + size < 0 or y - size > H:
                continue
            alpha = ease_out((lt - T0 - 0.06 * dist) / 0.3, 2)
            blur = (34 * rest ** 1.6 + 10 * rest * dist) * min(z, 2.5) / 2.5
            # a small trail of blur while it springs back up
            if lt >= T_UP:
                blur += 3.0 * max(0.0, 1 - (lt - T_UP) / 0.18)
            pad = int(blur * 2.5) + 2
            s = int(round(size))
            base = icon_at(k, s)
            if blur > 0.4:
                canvas = Image.new("RGBA", (s + 2 * pad, s + 2 * pad), (0, 0, 0, 0))
                canvas.paste(base, (pad, pad))
                base = canvas.filter(ImageFilter.GaussianBlur(blur))
            if alpha < 1:
                base = base.copy()
                base.putalpha(base.getchannel("A").point(lambda v, a=alpha: int(v * a)))
            place(c, base, x, y)
    c.alpha_composite(CAPTION_IMG)
    return c.convert("RGB").tobytes()


def main():
    n = int(CYCLE * CYCLES * FPS)
    if os.environ.get("FRAMES"):
        for t in map(float, os.environ["FRAMES"].split(",")):
            Image.frombytes("RGB", (W, H), frame(int(round(t * FPS)))).save(f"{OUT}.{t:05.2f}.png")
        return
    p = subprocess.Popen(["ffmpeg", "-y", "-loglevel", "error", "-f", "rawvideo", "-pix_fmt", "rgb24",
                          "-s", f"{W}x{H}", "-r", str(FPS), "-i", "-", "-c:v", "libx264", "-preset", "slow",
                          "-crf", "16", "-pix_fmt", "yuv420p", "-movflags", "+faststart", OUT],
                         stdin=subprocess.PIPE)
    with Pool() as pool:
        for b in pool.imap(frame, range(n), chunksize=6):
            p.stdin.write(b)
    p.stdin.close()
    p.wait()
    print("wrote", OUT)


if __name__ == "__main__":
    main()

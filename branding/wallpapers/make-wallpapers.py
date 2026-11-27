#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Render the Lugh wallpaper set: Dawn (default), Tide and Ember, each as a
light and a dark variant of the same scene.

    python3 branding/wallpapers/make-wallpapers.py                  # everything (~5 min)
    python3 branding/wallpapers/make-wallpapers.py --only tide      # one wallpaper
    python3 branding/wallpapers/make-wallpapers.py --only dawn --mode dark
    python3 branding/wallpapers/make-wallpapers.py --preview        # quarter-res PNGs + desktop
                                                                    # mocks in /tmp/lugh-wallpaper-preview/

Original, procedural art: every pixel is computed here from closed-form
functions (sums of sines with fixed phases), so the output is deterministic,
resolution-independent and uses no third-party image, texture or model. Needs
numpy and Pillow only (apt install python3-numpy python3-pil).

Each scene is rendered once at 5120x2880 in linear light, in horizontal strips
(float32, low memory, one wallpaper at a time), with analytic anti-aliasing on
every edge. The master is then scaled to the shipped sizes, film grain is
added (it is what keeps the soft gradients from banding after JPEG) and the
files are written as progressive 4:4:4 JPEGs, plus wallpapers.json.

Composition rules (DESIGN-SYSTEM §1-2, docs/design/lugh-mode.md):
  - the top ~7 % (islands) and bottom ~12 % (dock) stay calm and mid-contrast;
  - overall contrast is moderate so text on glass keeps AA
    (scripts/check-contrast.py samples the *-blur.jpg files);
  - warm neutrals + amber; Tide adds one cool counter-tone (teal / green-grey);
    no purple, indigo or violet; no text, no logo;
  - shapes live in height units centred on the width (x in [-8/9, 8/9],
    y in [0, 1] top to bottom), so the 16:10 file is a plain centre crop.
"""
import argparse
import json
import os
import sys
import time

import numpy as np
from PIL import Image, ImageDraw, ImageFilter

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
from scenes import DAWN, EMBER, F, TIDE, dawn, ember, tide, to_srgb  # noqa: E402

MASTER = (5120, 2880)
SIZES = [(5120, 2880), (3840, 2160), (2560, 1600)]
BLUR_SIZE = (960, 540)
PREVIEW_DIR = "/tmp/lugh-wallpaper-preview"


# ---- pipeline ----------------------------------------------------------------

SCENES = {
    "dawn": dict(title="Dawn", fn=dawn, seed=7,
                 blurb="A low sun behind long silk dunes. The default Lugh wallpaper."),
    "tide": dict(title="Tide", fn=tide, seed=19,
                 blurb="Liquid glass: slow folds of warm light with a deep teal counter-tone."),
    "ember": dict(title="Ember", fn=ember, seed=31,
                  blurb="A quiet sun and its rings. Minimal, made for focus."),
}


def render_master(name, mode, size=MASTER, strip=180):
    """The scene in sRGB-encoded float32 (h, w, 3), rendered strip by strip."""
    w, h = size
    fn = SCENES[name]["fn"]
    xs = ((np.arange(w, dtype=np.float64) + 0.5) / h - (w / h) / 2).astype(F)
    ys_all = ((np.arange(h, dtype=np.float64) + 0.5) / h).astype(F)
    out = np.empty((h, w, 3), F)
    for y0 in range(0, h, strip):
        out[y0:y0 + strip] = to_srgb(fn(xs, ys_all[y0:y0 + strip], 1.0 / h, mode))
    return out


def scaled(master, size):
    """Centre-crop the master to the target aspect, then Lanczos-resize (float)."""
    mh, mw = master.shape[:2]
    w, h = size
    cw = min(mw, int(round(mh * w / h)))
    ch = min(mh, int(round(mw * h / w)))
    x0, y0 = (mw - cw) // 2, (mh - ch) // 2
    crop = master[y0:y0 + ch, x0:x0 + cw]
    if (cw, ch) == (w, h):
        return crop
    return np.stack([np.asarray(Image.fromarray(np.ascontiguousarray(crop[..., c]), "F").resize((w, h), Image.LANCZOS))
                     for c in range(3)], -1)


def grained(arr, amount, seed):
    """sRGB float (0..1) -> 8-bit image with triangular film grain / dither."""
    h, w = arr.shape[:2]
    rng = np.random.default_rng(seed)
    n = (rng.random((h, w, 1), dtype=F) - rng.random((h, w, 1), dtype=F)) * F(amount)
    return Image.fromarray(np.clip(np.round(arr * 255.0 + n), 0, 255).astype(np.uint8), "RGB")


def save_jpeg(im, path, quality=90):
    im.save(path, "JPEG", quality=quality, optimize=True, progressive=True, subsampling=0)
    print(f"  {os.path.basename(path):30s} {im.size[0]}x{im.size[1]}  {os.path.getsize(path) / 1024:7.0f} KiB")


def blurred(arr, seed):
    """Small pre-blurred copy (~30 px blur at 3840 wide) for the lock screen and
    cheap glass backdrops; scaled up smoothly at runtime."""
    small = Image.fromarray(np.clip(np.round(scaled(arr, BLUR_SIZE) * 255.0), 0, 255).astype(np.uint8), "RGB")
    a = np.asarray(small.filter(ImageFilter.GaussianBlur(7.5)), F)
    rng = np.random.default_rng(seed)
    a = a + (rng.random(a.shape[:2] + (1,), dtype=F) - rng.random(a.shape[:2] + (1,), dtype=F)) * 0.8
    return Image.fromarray(np.clip(np.round(a), 0, 255).astype(np.uint8), "RGB")


def mock_desktop(im, mode):
    """The preview with the Lugh-mode islands and dock drawn on it: glass =
    blurred wallpaper + tint (white 72 % / charcoal 82 %), on a 1600x900 screen."""
    W, H = 1600, 900
    base = im.resize((W, H), Image.LANCZOS)
    blur = base.filter(ImageFilter.GaussianBlur(12))
    tint = (255, 255, 255) if mode == "light" else (28, 27, 25)
    glass = Image.blend(blur, Image.new("RGB", (W, H), tint), 0.72 if mode == "light" else 0.82)
    mask = Image.new("L", (W * 2, H * 2), 0)
    d = ImageDraw.Draw(mask)
    caps = [(10, 8, 250, 44), (W // 2 - 85, 8, W // 2 + 85, 44), (W - 170, 8, W - 10, 44),
            (W // 2 - 230, H - 70, W // 2 + 230, H - 10)]
    for x0, y0, x1, y1 in caps:
        d.rounded_rectangle((x0 * 2, y0 * 2, x1 * 2, y1 * 2), radius=(y1 - y0), fill=255)
    out = Image.composite(glass, base, mask.resize((W, H), Image.LANCZOS))
    d = ImageDraw.Draw(out)
    ink, muted = ((28, 27, 25), (95, 91, 84)) if mode == "light" else ((237, 235, 230), (162, 157, 148))
    d.rounded_rectangle((24, 22, 110, 30), 4, fill=ink)
    for k in range(4):
        d.ellipse((150 + k * 20, 21, 160 + k * 20, 31), fill=muted if k else (232, 150, 46))
    d.rounded_rectangle((W // 2 - 60, 22, W // 2 + 60, 30), 4, fill=ink)
    for k in range(4):
        d.rounded_rectangle((W - 150 + k * 34, 18, W - 134 + k * 34, 34), 4, fill=muted)
    for k in range(8):
        x = W // 2 - 214 + k * 54
        d.rounded_rectangle((x, H - 62, x + 44, H - 18), 11, fill=(232, 150, 46) if k == 0 else muted)
    return out


def manifest(out):
    data = {
        "license": "CC-BY-SA-4.0",
        "copyright": "2026 Lugh Developers",
        "default": "dawn",
        "sizes": [f"{w}x{h}" for w, h in SIZES] + ["blur"],
        "pattern": "{name}-{variant}-{size}.jpg",
        "wallpapers": [dict(name=n, title=s["title"], description=s["blurb"], uri=f"lugh://wallpapers/{n}",
                            variants={m: {**{f"{w}x{h}": f"{n}-{m}-{w}x{h}.jpg" for w, h in SIZES},
                                          "blur": f"{n}-{m}-blur.jpg"} for m in ("light", "dark")})
                       for n, s in SCENES.items()
                       if os.path.exists(os.path.join(out, f"{n}-light-{MASTER[0]}x{MASTER[1]}.jpg"))],
    }
    with open(os.path.join(out, "wallpapers.json"), "w", encoding="utf-8") as fh:
        json.dump(data, fh, indent=2)
        fh.write("\n")


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("--out", default=HERE)
    ap.add_argument("--only", choices=list(SCENES), help="render one wallpaper")
    ap.add_argument("--mode", choices=["light", "dark"], help="render one variant")
    ap.add_argument("--preview", action="store_true",
                    help=f"quarter-res PNG + desktop mock in {PREVIEW_DIR}/ instead of the JPEGs")
    a = ap.parse_args()
    os.makedirs(a.out, exist_ok=True)
    for name in ([a.only] if a.only else list(SCENES)):
        for mode in ([a.mode] if a.mode else ["light", "dark"]):
            t0 = time.time()
            seed = SCENES[name]["seed"] + (0 if mode == "light" else 100)
            if a.preview:
                os.makedirs(PREVIEW_DIR, exist_ok=True)
                m = render_master(name, mode, (MASTER[0] // 4, MASTER[1] // 4))
                im = grained(m, DAWN[mode]["grain"] * 0.5, seed)
                im.save(f"{PREVIEW_DIR}/{name}-{mode}.png")
                mock_desktop(im, mode).save(f"{PREVIEW_DIR}/{name}-{mode}-mock.jpg", quality=92)
                print(f"  {PREVIEW_DIR}/{name}-{mode}.png (+ -mock.jpg)  {time.time() - t0:.1f} s")
                continue
            print(f"{SCENES[name]['title']} ({mode})")
            m = render_master(name, mode)
            grain = {"dawn": DAWN, "tide": TIDE, "ember": EMBER}[name][mode]["grain"]
            for i, (w, h) in enumerate(SIZES):
                save_jpeg(grained(scaled(m, (w, h)), grain, seed + i), os.path.join(a.out, f"{name}-{mode}-{w}x{h}.jpg"))
            save_jpeg(blurred(m, seed + 9), os.path.join(a.out, f"{name}-{mode}-blur.jpg"), quality=88)
            del m
            print(f"  {time.time() - t0:.0f} s")
    if not a.preview:
        manifest(a.out)


if __name__ == "__main__":
    main()
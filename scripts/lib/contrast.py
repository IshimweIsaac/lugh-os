# SPDX-License-Identifier: GPL-3.0-or-later
"""Color math, Theme.qml parsing, the qml6 runtime probe and wallpaper sampling
for scripts/check-contrast.py."""
from __future__ import annotations

import json
import os
import re
import shutil
import subprocess
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
WALLPAPERS = ROOT / "branding/wallpapers"
UI = ROOT / "ui/components/Lugh/UI"

RGBA = tuple  # (r, g, b, a), floats 0..1


# ---- color math -------------------------------------------------------------

def hex_rgba(h: str) -> RGBA:
    h = h.strip().lstrip("#")
    if len(h) == 6:
        return (int(h[0:2], 16) / 255, int(h[2:4], 16) / 255, int(h[4:6], 16) / 255, 1.0)
    if len(h) == 8:  # QML #AARRGGBB
        return (int(h[2:4], 16) / 255, int(h[4:6], 16) / 255, int(h[6:8], 16) / 255, int(h[0:2], 16) / 255)
    raise ValueError(f"bad color #{h}")


def to_hex(c: RGBA) -> str:
    rgb = "".join(f"{round(v * 255):02X}" for v in c[:3])
    return f"#{rgb}" if c[3] >= 0.999 else f"#{rgb}@{c[3]:.2f}"


def over(fg: RGBA, bg: RGBA) -> RGBA:
    """Source-over composite of fg on an opaque bg."""
    a = fg[3]
    return tuple(fg[i] * a + bg[i] * (1 - a) for i in range(3)) + (1.0,)


def with_alpha(c: RGBA, a: float) -> RGBA:
    return (c[0], c[1], c[2], a)


def tint(base: RGBA, overlay: RGBA) -> RGBA:
    """Qt.tint(base, overlay): overlay alpha-blended on base."""
    return over(overlay, base)


def luminance(c: RGBA) -> float:
    def ch(v: float) -> float:
        return v / 12.92 if v <= 0.04045 else ((v + 0.055) / 1.055) ** 2.4
    r, g, b = (ch(v) for v in c[:3])
    return 0.2126 * r + 0.7152 * g + 0.0722 * b


def ratio(a: RGBA, b: RGBA) -> float:
    la, lb = luminance(a), luminance(b)
    hi, lo = max(la, lb), min(la, lb)
    return (hi + 0.05) / (lo + 0.05)


# ---- Theme.qml parsing --------------------------------------------------------

_num = r"[-+]?\d*\.?\d+(?:\s*/\s*\d*\.?\d+)?"


def _eval_num(s: str) -> float:
    s = s.strip()
    if not re.fullmatch(r"[-+]?\d*\.?\d+(\s*/\s*\d*\.?\d+)?", s):
        raise ValueError(s)
    if "/" in s:
        a, b = s.split("/")
        return float(a) / float(b)
    return float(s)


def _qt_rgba(args: str) -> RGBA:
    parts = [_eval_num(p) for p in args.split(",")]
    if len(parts) != 4:
        raise ValueError(args)
    return tuple(parts)  # type: ignore[return-value]


def parse_theme(path: Path) -> dict:
    """Returns {'light': {...}, 'dark': {...}, 'accents': {name: {light: [..], dark: [..]}}, 'names': [...]}."""
    src = path.read_text(encoding="utf-8")
    light: dict[str, RGBA] = {}
    dark: dict[str, RGBA] = {}

    # readonly property color NAME: dark ? "#.." : "#.."
    for m in re.finditer(r'property\s+color\s+(\w+)\s*:\s*dark\s*\?\s*"(#[0-9A-Fa-f]{6,8})"\s*:\s*"(#[0-9A-Fa-f]{6,8})"', src):
        dark[m[1]] = hex_rgba(m[2])
        light[m[1]] = hex_rgba(m[3])
    # readonly property color NAME: "#.."
    for m in re.finditer(r'property\s+color\s+(\w+)\s*:\s*"(#[0-9A-Fa-f]{6,8})"\s*$', src, re.M):
        dark[m[1]] = light[m[1]] = hex_rgba(m[2])
    # Binding { target: theme; property: "NAME"; value: [theme.]dark ? "#.." : "#.." }
    for m in re.finditer(r'property\s*:\s*"(\w+)"\s*;\s*value\s*:\s*(?:\w+\.)?dark\s*\?\s*"(#[0-9A-Fa-f]{6,8})"\s*:\s*"(#[0-9A-Fa-f]{6,8})"', src):
        dark[m[1]] = hex_rgba(m[2])
        light[m[1]] = hex_rgba(m[3])
    # readonly property color NAME: dark ? Qt.rgba(..) : Qt.rgba(..)
    for m in re.finditer(r'property\s+color\s+(\w+)\s*:\s*dark\s*\?\s*Qt\.rgba\(([^)]*)\)\s*:\s*Qt\.rgba\(([^)]*)\)', src):
        dark[m[1]] = _qt_rgba(m[2])
        light[m[1]] = _qt_rgba(m[3])
    # glass: `!transparency ? surface : dark ? Qt.rgba(..) : Qt.rgba(..)` (may span lines)
    m = re.search(r'property\s+color\s+glass\s*:[^\n]*\n?\s*:\s*dark\s*\?\s*Qt\.rgba\(([^)]*)\)\s*:\s*Qt\.rgba\(([^)]*)\)', src)
    if m:
        dark["glass"] = _qt_rgba(m[1])
        light["glass"] = _qt_rgba(m[2])
    # selectedBg alpha and the toggle-independent constants
    m = re.search(r'property\s+color\s+selectedBg\s*:\s*Qt\.rgba\(accent\.r,\s*accent\.g,\s*accent\.b,\s*(' + _num + r')\)', src)
    selected_alpha = _eval_num(m[1]) if m else 0.16
    m = re.search(r'property\s+real\s+disabledOpacity\s*:\s*(' + _num + ')', src)
    disabled_opacity = _eval_num(m[1]) if m else 0.4

    accents: dict[str, dict[str, list[RGBA]]] = {}
    for m in re.finditer(r'"(\w+)"\s*:\s*\{\s*light:\s*\[([^\]]*)\]\s*,\s*dark:\s*\[([^\]]*)\]\s*\}', src):
        lv = [hex_rgba(x) for x in re.findall(r'"(#[0-9A-Fa-f]{6,8})"', m[2])]
        dv = [hex_rgba(x) for x in re.findall(r'"(#[0-9A-Fa-f]{6,8})"', m[3])]
        if len(lv) == 3 and len(dv) == 3:
            accents[m[1]] = {"light": lv, "dark": dv}
    m = re.search(r'accentNames\s*:\s*\[([^\]]*)\]', src)
    names = re.findall(r'"(\w+)"', m[1]) if m else list(accents)

    required = ["bg", "surface", "surface2", "surface3", "border", "text", "textMuted",
                "success", "danger", "info", "warning", "onDanger", "glass",
                "hoverOverlay", "pressedOverlay"]
    missing = [k for k in required if k not in light or k not in dark]
    if missing or not accents:
        raise ValueError(f"could not parse tokens: {missing or 'accent presets'}")

    # Lint: QML reads `property color onFoo: …` as a signal handler when a
    # property `foo` exists, so the value never applies (it stays #000000).
    props = set(re.findall(r'property\s+\w+\s+(\w+)\s*:', src))
    shadowed = sorted(p for p in props
                      if re.fullmatch(r"on[A-Z]\w*", p) and (p[2].lower() + p[3:]) in props)

    return {"light": light, "dark": dark, "accents": accents, "names": names,
            "selected_alpha": selected_alpha, "disabled_opacity": disabled_opacity,
            "shadowed": shadowed, "source": src}


def theme_for(t: dict, mode: str, accent: str) -> dict[str, RGBA]:
    v = dict(t[mode])
    a = t["accents"].get(accent, t["accents"].get("amber"))[mode]
    v["accent"], v["onAccent"], v["accentText"] = a
    # Theme.qml: focusRing = dark ? accent : accentText (non-text 3:1 in light).
    v["focusRing"] = v["accent"] if mode == "dark" else v["accentText"]
    v["selectedBg"] = with_alpha(v["accent"], t["selected_alpha"])
    return v


# ---- runtime cross-check (qml6, offscreen) ----------------------------------

RUNTIME_TOKENS = ["bg", "surface", "surface2", "surface3", "border", "text", "textMuted",
                  "accent", "onAccent", "accentText", "success", "danger", "info", "warning",
                  "warningFill", "onDanger", "glass", "selectedBg", "focusRing",
                  "hoverOverlay", "pressedOverlay"]


def runtime_tokens(names: list[str]) -> dict | None:
    qml = shutil.which("qml6") or shutil.which("qml") or ("/usr/lib/qt6/bin/qml" if os.path.exists("/usr/lib/qt6/bin/qml") else None)
    if not qml:
        return None
    probe = """import QtQuick
import Lugh.UI
Item {
    Component.onCompleted: {
        const toks = %s, accents = %s, out = {};
        function hex(c) { return [c.r, c.g, c.b, c.a].map(v => Math.round(v * 255)); }
        for (const mode of ["light", "dark"]) {
            Theme.dark = mode === "dark";
            for (const a of accents) {
                Theme.accentName = a;
                const row = {};
                for (const k of toks) row[k] = hex(Theme[k]);
                out[mode + "/" + a] = row;
            }
        }
        console.log("LUGH_THEME_JSON " + JSON.stringify(out));
        Qt.exit(0);
    }
}
""" % (json.dumps(RUNTIME_TOKENS), json.dumps(names))
    with tempfile.TemporaryDirectory(prefix="lugh-contrast-") as d:
        f = Path(d) / "probe.qml"
        f.write_text(probe)
        env = dict(os.environ, QT_QPA_PLATFORM="offscreen", QT_FORCE_STDERR_LOGGING="1")
        try:
            p = subprocess.run([qml, "-I", str(ROOT / "ui/components"), str(f)], env=env,
                               capture_output=True, text=True, timeout=40)
        except (OSError, subprocess.TimeoutExpired):
            return None
    for line in (p.stdout + p.stderr).splitlines():
        if "LUGH_THEME_JSON " in line:
            raw = json.loads(line.split("LUGH_THEME_JSON ", 1)[1])
            return {k: {t: tuple(x / 255 for x in v) for t, v in row.items()} for k, row in raw.items()}
    return None


# ---- wallpaper sampling -------------------------------------------------------

def wallpaper_regions(mode: str) -> list[tuple[str, RGBA, RGBA]]:
    """[(name, lightest, darkest)] region averages of every bundled blurred
    wallpaper of a mode (branding/wallpapers/<name>-<mode>-blur.jpg)."""
    try:
        from PIL import Image  # type: ignore
    except ImportError:
        return []
    out = []
    for path in sorted(WALLPAPERS.glob(f"*-{mode}-blur.jpg")) if WALLPAPERS.exists() else []:
        try:
            with Image.open(path) as im:
                # 48x30 grid ≈ 53 px regions on a 2560-wide screen: about bar height.
                small = im.convert("RGB").resize((48, 30), Image.BOX)
                px = [tuple(v / 255 for v in small.getpixel((x, y))) + (1.0,)
                      for y in range(small.height) for x in range(small.width)]
        except OSError:
            continue
        px.sort(key=luminance)
        out.append((path.name[:-len("-blur.jpg")], px[-1], px[0]))
    return out


def extremes(regs: list[tuple[str, RGBA, RGBA]]) -> list[tuple[str, RGBA]]:
    """The lightest and the darkest region across a set of wallpapers."""
    if not regs:
        return []
    hi = max(regs, key=lambda r: luminance(r[1]))
    lo = min(regs, key=lambda r: luminance(r[2]))
    return [(f"{hi[0]} lightest", hi[1]), (f"{lo[0]} darkest", lo[2])]


def component_alpha(file: str, default: float, nth: int = 0) -> float:
    """Alpha of the nth `Qt.rgba(Theme.text.r, Theme.text.g, Theme.text.b, A)` in a component."""
    try:
        src = (UI / file).read_text(encoding="utf-8")
    except OSError:
        return default
    found = re.findall(r"Qt\.rgba\(Theme\.text\.r,\s*Theme\.text\.g,\s*Theme\.text\.b,\s*(" + _num + r")\)", src)
    try:
        return _eval_num(found[nth])
    except (IndexError, ValueError):
        return default

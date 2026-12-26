"""Draw the program icon and write it for Windows, macOS, Linux and the web. Needs Pillow.

    python tools/make_icon.py
"""
import math
from pathlib import Path
from PIL import Image, ImageDraw

OUT = Path(__file__).resolve().parent.parent / "assets"
TEAL, WHITE, AMBER = "#0E7490", "#FFFFFF", "#FBBF24"
# in a square of 100: pins of the chip, its body, three orbits, the nucleus
PINS = [28, 42.7, 57.3, 72]


def svg():
    pins = "".join(f'<path d="M{p} 5V95M5 {p}H95"/>' for p in PINS)
    orbits = "".join(f'<ellipse cx="50" cy="50" rx="27" ry="10" transform="rotate({a} 50 50)"/>' for a in (0, 60, 120))
    return (f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100"><g stroke="{AMBER}" stroke-width="5" stroke-linecap="round">{pins}</g>'
            f'<rect x="13" y="13" width="74" height="74" rx="14" fill="{TEAL}"/><g fill="none" stroke="{WHITE}" stroke-width="4">{orbits}</g>'
            f'<circle cx="50" cy="50" r="6.5" fill="{AMBER}"/></svg>\n')


def picture(size):
    k = 8 if size <= 256 else 4
    s = size * k / 100
    im = Image.new("RGBA", (size * k, size * k))
    d = ImageDraw.Draw(im)
    # thin lines vanish in small pictures, so they get thicker there
    pin, line = (5, 4) if size > 32 else (7, 5.5)

    def dot(x, y, r, fill):
        d.ellipse([(x - r) * s, (y - r) * s, (x + r) * s, (y + r) * s], fill=fill)

    for p in PINS if size > 32 else [30, 50, 70]:
        for a, b in (((p, 5), (p, 95)), ((5, p), (95, p))):
            d.line([a[0] * s, a[1] * s, b[0] * s, b[1] * s], fill=AMBER, width=round(pin * s))
            dot(*a, pin / 2, AMBER)
            dot(*b, pin / 2, AMBER)
    d.rounded_rectangle([13 * s, 13 * s, 87 * s, 87 * s], 14 * s, fill=TEAL)
    for turn in (0, 60, 120):
        c, n = math.cos(math.radians(turn)), math.sin(math.radians(turn))
        for i in range(720):
            u, v = 27 * math.cos(math.radians(i / 2)), 10 * math.sin(math.radians(i / 2))
            dot(50 + u * c - v * n, 50 + u * n + v * c, line / 2, WHITE)
    dot(50, 50, 6.5, AMBER)
    return im.resize((size, size), Image.LANCZOS)


if __name__ == "__main__":
    OUT.mkdir(exist_ok=True)
    (OUT / "icon.svg").write_text(svg(), encoding="utf-8", newline="\n")
    big = picture(1024)
    picture(512).save(OUT / "icon.png", optimize=True)
    sizes = [16, 24, 32, 48, 64, 128, 256]
    small = [picture(n) for n in sizes]
    small[-1].save(OUT / "icon.ico", sizes=[(n, n) for n in sizes], append_images=small[:-1])
    big.save(OUT / "icon.icns", append_images=[picture(n) for n in (16, 32, 64, 128, 256, 512)])
    print("wrote icon.svg, icon.png, icon.ico and icon.icns to", OUT)

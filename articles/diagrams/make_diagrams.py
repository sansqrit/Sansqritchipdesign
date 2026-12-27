"""Draw the diagrams for the articles as SVG, and as PNG with a headless Edge or Chrome.

    python articles/diagrams/make_diagrams.py
"""
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
INK, SOFT, LINE, TEAL, PALE, AMBER, SAND, RED = "#15303B", "#4F6872", "#8FA6AF", "#0E7490", "#E3F2F6", "#D97706", "#FDF3DF", "#C2410C"
W = 1400


def esc(s):
    return s.replace("&", "&amp;").replace("<", "&lt;")


def text(x, y, s, size=20, color=INK, weight=400, anchor="start"):
    return f'<text x="{x}" y="{y}" font-size="{size}" fill="{color}" font-weight="{weight}" text-anchor="{anchor}">{esc(s)}</text>'


def box(x, y, w, h, title, lines=(), fill=PALE, stroke=TEAL):
    n = len(lines)
    top = y + h / 2 - (n * 26) / 2 + 8
    out = [f'<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="12" fill="{fill}" stroke="{stroke}" stroke-width="2"/>', text(x + w / 2, top, title, 23, INK, 600, "middle")]
    return "".join(out + [text(x + w / 2, top + 28 + 26 * i, l, 18, SOFT, 400, "middle") for i, l in enumerate(lines)])


def arrow(*p, color=SOFT):
    return f'<path d="M{" L".join(f"{x} {y}" for x, y in p)}" fill="none" stroke="{color}" stroke-width="2.5" marker-end="url(#a)"/>'


def page(height, title, body):
    return (f'<svg xmlns="http://www.w3.org/2000/svg" width="{W}" height="{height}" viewBox="0 0 {W} {height}" font-family="Segoe UI, Helvetica, Arial, sans-serif">'
            f'<defs><marker id="a" viewBox="0 0 10 10" refX="9" refY="5" markerWidth="7" markerHeight="7" orient="auto"><path d="M0 0L10 5L0 10z" fill="{SOFT}"/></marker></defs>'
            f'<rect width="{W}" height="{height}" fill="#FFFFFF"/>{text(60, 66, title, 32, INK, 600)}{body}</svg>')


def architecture():
    b = [box(60, 110, 1280, 96, "Browser interface", ["designer, physics, emulator, tutorials, fabrication: plain JavaScript"], SAND, AMBER),
         arrow((700, 206), (700, 262)), text(716, 241, "JSON over HTTP, only on this computer", 18, SOFT),
         box(60, 266, 1280, 90, "chip-cli", ["web server and command line"]),
         arrow((700, 356), (700, 402)),
         box(60, 406, 1280, 90, "chip-engine", ["analysis, emulator, example chips, release package, saved projects"]),
         arrow((370, 496), (370, 542)), arrow((1030, 496), (1030, 542)),
         box(60, 546, 620, 90, "chip-verify", ["design rules, and does the metal match the circuit?"]),
         box(720, 546, 620, 350, "chip-physics", ["fields, qubits, lines, noise,", "light, cooling, yield"]),
         arrow((370, 636), (370, 662)),
         box(60, 666, 620, 90, "chip-layout", ["parts, wire routing, polygons, GDSII mask file"]),
         arrow((660, 666), (716, 640)),
         arrow((370, 756), (370, 802)),
         box(60, 806, 620, 90, "chip-core", ["design file, process file, units, checksums"])]
    return page(940, "How the program is built", "".join(b))


def pipeline():
    s = [("Design file", ["parts, places,", "frequencies"]), ("Shapes", ["parametric cells,", "real dimensions"]), ("Field solution", ["capacitance of", "each shape"]), ("Junctions, resonators", ["sized to hit the", "target frequency"]),
         ("Routing", ["wires, bends,", "airbridges"]), ("Polygons", ["whole", "nanometres"]), ("Checks", ["rules and", "connections"]), ("Mask file", ["written, read back,", "compared"])]
    b = []
    for i, (t, l) in enumerate(s):
        row, col = divmod(i, 4)
        x, y = 60 + (col if row == 0 else 3 - col) * 330, 120 + row * 220
        b.append(box(x, y, 290, 130, t, l, *((SAND, AMBER) if i in (0, 7) else (PALE, TEAL))))
        if i < 7 and i != 3:
            b.append(arrow((x + 290, y + 65), (x + 326, y + 65)) if row == 0 else arrow((x, y + 65), (x - 36, y + 65)))
    b.append(arrow((1195, 250), (1195, 336)))
    b.append(text(60, 530, "Nothing on this path is stored twice. Change the design file, and everything after it is worked out again.", 21, SOFT))
    return page(580, "From a drawing to a mask", "".join(b))


def anatomy():
    G = "#C9D8DE"
    metal, gap = "#9FB6BF", "#FFFFFF"

    def line(d, w=10, g=7, c=metal):
        return f'<path d="{d}" fill="none" stroke="{gap}" stroke-width="{w + 2 * g}" stroke-linejoin="round"/><path d="{d}" fill="none" stroke="{c}" stroke-width="{w}" stroke-linejoin="round"/>'
    meander = "M460 560 V500 H600 a20 20 0 0 0 0 -40 H420 a20 20 0 0 1 0 -40 H600 a20 20 0 0 0 0 -40 H420 a20 20 0 0 1 0 -40 H600 a20 20 0 0 0 0 -40 H420 a18 18 0 0 1 -18 -18 V265 a18 18 0 0 1 18 -18 H620"
    cross = lambda cx, cy, r, t: f"M{cx - t} {cy - r}H{cx + t}V{cy - t}H{cx + r}V{cy + t}H{cx + t}V{cy + r}H{cx - t}V{cy + t}H{cx - r}V{cy - t}H{cx - t}Z"
    b = [f'<rect x="60" y="110" width="800" height="780" rx="10" fill="{G}"/>',
         line("M60 205 H860", 14, 8, TEAL), line(meander), line("M572 690 H860", 10, 7, AMBER), line("M250 890 V800", 10, 7, RED),
         f'<path d="{cross(430, 690, 142, 44)}" fill="{gap}"/><path d="{cross(430, 690, 118, 20)}" fill="{INK}"/>',
         f'<path d="M460 540 V642" stroke="{metal}" stroke-width="10"/>', f'<path d="M430 806 V834" stroke="{AMBER}" stroke-width="7"/>',
         f'<path d="M416 820 L444 820" stroke="{RED}" stroke-width="5"/>']

    def label(y, x, yy, title, lines):
        return f'<path d="M900 {y - 7} L{x} {yy}" stroke="{LINE}" stroke-width="1.5" fill="none"/><circle cx="{x}" cy="{yy}" r="5" fill="{INK}"/>' + text(912, y, title, 23, INK, 600) + "".join(text(912, y + 28 + 25 * i, l, 18, SOFT) for i, l in enumerate(lines))
    b += [label(150, 780, 205, "Feedline", ["One line reads many qubits."]),
          label(270, 612, 340, "Resonator", ["A folded line, tuned near 7 GHz.", "It shifts a little when the qubit is in 1."]),
          label(430, 535, 690, "Qubit island", ["A metal cross, about 0.3 mm across.", "With the ground it forms a capacitor."]),
          label(590, 790, 690, "Coupler", ["Leads to the neighbouring qubit."]),
          label(710, 430, 820, "Josephson junction", ["About 170 nm wide. It turns", "the circuit into a qubit."]),
          label(850, 250, 850, "Drive line", ["Brings the pulses that turn the qubit."])]
    return page(930, "What sits around one superconducting qubit", "".join(b) + text(60, 916, "Simplified and not to scale. White is where the metal has been etched away.", 17, SOFT))


def fridge():
    s = [("Room temperature", "300 K", "electronics", None), ("First stage", "50 K", "", "0 dB"), ("Second stage", "4 K", "amplifiers", "20 dB"), ("Still", "about 1 K", "", "0 dB"), ("Cold plate", "about 0.1 K", "", "20 dB"), ("Mixing chamber", "0.015 K", "the chip", "20 dB")]
    b = []
    for i, (n, t, what, db) in enumerate(s):
        y, inset = 120 + i * 118, i * 26
        shade = ["#FBE3D2", "#FBEBD8", "#F3F1E4", "#E6F1F1", "#D8EDF2", "#C3E4EC"][i]
        b.append(f'<rect x="{60 + inset}" y="{y}" width="{860 - 2 * inset}" height="78" rx="8" fill="{shade}" stroke="{LINE}" stroke-width="1.5"/>')
        b.append(text(84 + inset, y + 33, n, 22, INK, 600) + text(84 + inset, y + 60, t + (f", {what}" if what else ""), 18, SOFT))
        if i:
            b.append(f'<path d="M640 {y - 40} V{y + 12}" stroke="{RED}" stroke-width="4"/>')
            b.append(f'<rect x="592" y="{y + 12}" width="96" height="42" rx="6" fill="#FFFFFF" stroke="{RED}" stroke-width="2.5"/>' + text(640, y + 40, db, 19, INK, 600, "middle"))
            if i < 5:
                b.append(f'<path d="M640 {y + 54} V{y + 78}" stroke="{RED}" stroke-width="4"/>')
    b.append(f'<path d="M640 160 V198" stroke="{RED}" stroke-width="4"/>')
    for i, (t, l) in enumerate([("The red line carries the pulses.", ["Heat comes down it as noise."]), ("The boxes weaken the signal.", ["60 dB in all: one part in a million", "of the power gets through."]),
                                ("Why not all at the bottom?", ["Weakening a signal makes heat, and", "the coldest plate can remove only", "millionths of a watt."])]):
        b.append(text(970, 190 + i * 200, t, 23, INK, 600) + "".join(text(970, 222 + i * 200 + 27 * k, x, 19, SOFT) for k, x in enumerate(l)))
    return page(850, "The refrigerator assumed in the calculation", "".join(b))


def noise():
    src = [("Dirty surfaces", "energy leaks away"), ("Readout resonator", "energy leaks away"), ("Drive line", "energy leaks away"), ("Broken electron pairs", "energy leaks away"), ("Stray photons, charge, flux", "the phase drifts"), ("Temperature", "0 turns into 1")]
    b = [box(60, 330, 250, 150, "Your design", ["shapes, materials,", "wiring, temperature"], SAND, AMBER)]
    for i, (t, l) in enumerate(src):
        y = 115 + i * 100
        b += [box(400, y, 320, 80, t, [l]), arrow((310, 405), (355, 405), (355, y + 40), (396, y + 40)), f'<path d="M720 {y + 40} H765 V405" fill="none" stroke="{SOFT}" stroke-width="2.5"/>']
    b += [arrow((765, 405), (806, 405)), box(810, 320, 250, 170, "Your program", ["played many times,", "with random errors", "at these rates"]),
          arrow((1060, 405), (1096, 405)), box(1100, 330, 240, 150, "Result", ["what this chip", "would measure"], SAND, AMBER)]
    return page(750, "Where the noise in the emulator comes from", "".join(b))


def browser():
    found = [shutil.which(n) for n in ("msedge", "google-chrome", "chromium", "chrome")]
    found += [r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe", r"C:\Program Files\Microsoft\Edge\Application\msedge.exe", "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"]
    return next((f for f in found if f and Path(f).exists()), None)


if __name__ == "__main__":
    exe = browser() or sys.exit("Edge or Chrome is needed for the PNG files")
    with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as tmp:
        for i, draw in enumerate((architecture, pipeline, anatomy, fridge, noise), 1):
            svg = draw()
            name = f"{i}-{draw.__name__}"
            (HERE / f"{name}.svg").write_text(svg, encoding="utf-8", newline="\n")
            html = Path(tmp) / f"{name}.html"
            html.write_text(f"<!DOCTYPE html><meta charset=utf-8><style>body{{margin:0}}svg{{display:block}}</style>{svg}", encoding="utf-8")
            height = svg.split('height="', 1)[1].split('"', 1)[0]
            subprocess.run([exe, "--headless=new", "--disable-gpu", "--hide-scrollbars", "--force-device-scale-factor=2", f"--user-data-dir={tmp}/profile", f"--window-size={W},{height}",
                            f"--screenshot={HERE / (name + '.png')}", html.as_uri()], check=True, capture_output=True, timeout=60)
            print(name)

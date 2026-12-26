"""Write examples/README.md from the background stored in the .sqc files. Needs only Python.

    python tools/examples_readme.py            write the file
    python tools/examples_readme.py --check    fail when it is out of date
"""
import json
import sys
from pathlib import Path
from urllib.parse import urlparse

HERE = Path(__file__).resolve().parent.parent / "examples"
NAMES = {"superconducting": "Superconducting", "spin": "Spins", "topological": "Topological", "ion": "Trapped ions", "atom": "Neutral atoms",
         "defect": "Diamond", "photonic": "Light", "hybrid": "Hybrid", "control": "Control electronics"}
HEAD = """# Example designs

> **Disclaimer.** These are not the exact chips. Every design named after a company or laboratory is an estimate, rebuilt from public
> papers, announcements and documentation. The real mask files are not public. Qubit counts, arrangement and method follow the sources
> listed below. Shapes, sizes, wiring, frequencies and the process are this project's own, and every predicted figure describes the
> design in the file, not the real device. The companies and laboratories have not reviewed, supplied or endorsed anything here, and
> their names belong to them. Do not use these files to judge a real product. The bundled processes are demonstrations, so no file here is
> approved for fabrication.

## Use them

In the program, choose **Examples**, click a chip and press *Open a copy*. Or import a file on the **Projects** page. On the command line:

```powershell
.\\target\\release\\sansqrit-chip.exe check examples/ibm-canary-5.sqc
```

```powershell
.\\target\\release\\sansqrit-chip.exe emulate examples/ibm-canary-5.sqc bell
```

On Linux and macOS the program is `./target/release/sansqrit-chip`. The format is explained in [SQC_FORMAT.md](../docs/SQC_FORMAT.md).
"""


def cell(s):
    return str(s).replace("|", "\\|").replace("\n", " ")


def text():
    files = {p.stem: json.loads(p.read_text(encoding="utf-8")) for p in sorted(HERE.glob("*.sqc"))}
    kinds = {"reconstruction": [], "concept": [], "": []}
    for i, f in files.items():
        kinds[(f.get("about") or {}).get("origin", "")].append(i)
    out = [HEAD]
    for origin, title, intro in (("reconstruction", "Estimates of real chips", "Rebuilt from publications."), ("concept", "Concepts", "Ideas of this project. No such chip exists.")):
        out.append(f"## {title}\n\n{intro}\n\n| File | Based on | By | Year | Technology |\n|---|---|---|---|---|")
        for i in sorted(kinds[origin], key=lambda i: (list(NAMES).index(files[i]["about"]["modality"]), i)):
            a = files[i]["about"]
            out.append(f"| [{i}.sqc]({i}.sqc) | [{cell(files[i]['design']['name'])}](#{i}) | {cell(a['organization'])} | {a['year']} | {NAMES[a['modality']]} |")
        out.append("")
    out.append("## Small designs of this project\n\nNot based on any chip.\n\n| File | Name | Parts |\n|---|---|---|")
    for i in kinds[""]:
        out.append(f"| [{i}.sqc]({i}.sqc) | {cell(files[i]['design']['name'])} | {len(files[i]['design']['components'])} |")
    out.append("\n## Sources and differences\n")
    for i in kinds["reconstruction"] + kinds["concept"]:
        d, a = files[i]["design"], files[i]["about"]
        o = d["operating"]
        field = f", field {o['magnetic_field_t']:g} T" if o.get("magnetic_field_t") else ""
        out.append(f"### {i}\n\n**{d['name']}**, {a['organization']}, {a['year']}. {a['summary']}\n")
        out.append(f"In the file: parts: {len(d['components'])}, connections: {len(d['wires'])}, die {d['die']['width'] / 1000:g} x {d['die']['height'] / 1000:g} mm, {o['stage_temperature_k']:g} K{field}.\n")
        if a["published"]:
            out.append(f"| {'Published' if a['origin'] == 'reconstruction' else 'Builds on'} | Value | Source |\n|---|---|---|")
            out += [f"| {cell(p['what'])} | {cell(p['value'])} | [{urlparse(p['source']).hostname.removeprefix('www.')}]({p['source']}) |" for p in a["published"]]
            out.append("")
        if a["differences"]:
            out.append("What differs here:\n")
            out += [f"- {x}" for x in a["differences"]]
            out.append("")
    out.append("This page is written by `python tools/examples_readme.py`.")
    return "\n".join(out) + "\n"


if __name__ == "__main__":
    t, p = text(), HERE / "README.md"
    if "--check" in sys.argv:
        sys.exit(0 if p.exists() and p.read_text(encoding="utf-8") == t else "examples/README.md is out of date: run python tools/examples_readme.py")
    p.write_text(t, encoding="utf-8", newline="\n")
    print("wrote", p)

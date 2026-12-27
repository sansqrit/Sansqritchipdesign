"""Build Sansqrit chips from Python.

The package writes `.sqc` files and asks the `sansqrit-chip` program for the layout, the checks and the physics. It needs
nothing beyond the standard library.

    from sansqrit_chip import Chip

    chip = Chip("pair", width=5000, height=5000)
    a = chip.add("xmon", 2000, 2400, f01_ghz=4.9)
    b = chip.add("xmon", 3100, 2400, f01_ghz=5.05)
    chip.connect(a["e"], b["w"])
    print(chip.analyze()["couplings"][0]["j_hz"])
"""
import copy
import functools
import json
import os
import re
import shutil
import subprocess
import tempfile
from pathlib import Path

__version__ = "0.1.0"
__all__ = ["Chip", "ChipError", "Part", "Pin", "library", "program", "sweep"]

PROCESSES = {"superconducting": "sansqrit-demo-al", "hybrid": "sansqrit-demo-hybrid", "flip": "sansqrit-demo-flip"}


class ChipError(Exception):
    """The program refused a design or could not be found."""


def program():
    """Path of the sansqrit-chip program: SANSQRIT_CHIP, then the PATH, then a build in this repository."""
    exe = "sansqrit-chip" + (".exe" if os.name == "nt" else "")
    build = Path(__file__).resolve().parents[2] / "target" / "release" / exe
    for p in (os.environ.get("SANSQRIT_CHIP"), shutil.which("sansqrit-chip"), build):
        if p and Path(p).is_file():
            return str(p)
    raise ChipError("sansqrit-chip was not found; build it with 'cargo build --release -p chip-cli' or set SANSQRIT_CHIP to its path")


def _run(*args, ok=(0,)):
    r = subprocess.run([program(), *map(str, args)], capture_output=True, encoding="utf-8")
    if r.returncode not in ok:
        raise ChipError((r.stderr or r.stdout).strip().removeprefix("error: "))
    return r.stdout


@functools.lru_cache(maxsize=1)
def _library():
    return {e["kind"]: e for e in json.loads(_run("library", "--json"))}


def library():
    """Every kind of part with its parameters, ranges and pins."""
    return copy.deepcopy(_library())


class Pin(tuple):
    """One pin of a part: (part, pin)."""

    def __new__(cls, part, name):
        return super().__new__(cls, (part, name))


class Part:
    """A part of a chip. Parameters read and write like entries: part.params["f01_ghz"] = 5.1"""

    def __init__(self, chip, data):
        self._chip, self._data = chip, data

    id = property(lambda self: self._data["id"])
    kind = property(lambda self: self._data["kind"])
    params = property(lambda self: self._data.setdefault("params", {}))

    @property
    def position(self):
        return self._data["x"], self._data["y"]

    @position.setter
    def position(self, xy):
        self._data["x"], self._data["y"] = map(float, xy)

    @property
    def pins(self):
        if self.kind == "shape":
            return [p["p"] for p in self._chip.design["shapes"][self._data["shape"]]["pins"]]
        return [p[0] for p in _library()[self.kind]["pins"]]

    def __getitem__(self, pin):
        if pin not in self.pins:
            raise ChipError(f"{self.id} has no pin '{pin}'; it has {', '.join(self.pins) or 'none'}")
        return Pin(self.id, pin)

    def __repr__(self):
        return f"<{self.kind} {self.id} at {self.position}>"


class Chip:
    """A design. `chip.design` is the plain dictionary that ends up in the file; see docs/SQC_FORMAT.md."""

    def __init__(self, name, width=5000.0, height=5000.0, process="superconducting", temperature_k=None):
        if process not in PROCESSES:
            raise ChipError(f"process must be one of {', '.join(PROCESSES)}; to use your own, load a file that contains it")
        self.about, self.process = None, None
        self.design = {
            "schema_version": "1.0.0",
            "project_id": re.sub(r"[^a-z0-9]+", "-", name.lower()).strip("-")[:60] or "chip",
            "name": name,
            "technology": "superconducting_transmon" if process == "superconducting" else "hybrid",
            "process": {"id": PROCESSES[process], "revision": "1"},
            "operating": {"stage_temperature_k": temperature_k or 0.01},
            "die": {"width": float(width), "height": float(height)},
            "options": {}, "components": [], "wires": [], "shapes": {},
        }

    @classmethod
    def _of(cls, file):
        c = cls.__new__(cls)
        c.design, c.about, c.process = file["design"], file.get("about"), file.get("process")
        for k, empty in (("options", {}), ("components", []), ("wires", []), ("shapes", {})):
            c.design.setdefault(k, empty)
        return c

    @classmethod
    def load(cls, path):
        """Open a .sqc file."""
        file = json.loads(Path(path).read_text(encoding="utf-8-sig"))
        return cls._of(file if "format" in file else {"design": file})

    @classmethod
    def _made(cls, *args):
        with tempfile.TemporaryDirectory() as t:
            out = Path(t) / "chip.sqc"
            text = _run(*[out if a is ... else a for a in args])
            return cls.load(out), text

    @classmethod
    def lattice(cls, shape, qubits, tunable=False):
        """A complete chip: 'chain', 'grid', 'heavy-square' or 'heavy-hex'."""
        return cls._made("new", ..., "--shape", shape, "-n", qubits, *(["--tunable"] if tunable else []))[0]

    @classmethod
    def for_program(cls, qasm, tunable=False):
        """A chip arranged for an OpenQASM program. Returns (chip, report with swaps and places)."""
        with tempfile.TemporaryDirectory() as t:
            f = Path(t) / "program.qasm"
            f.write_text(qasm, encoding="utf-8")
            chip, text = cls._made("arrange", f, ..., "--json", *(["--tunable"] if tunable else []))
        report = json.loads(text)
        del report["design"]
        return chip, report

    @classmethod
    def example(cls, name):
        """One of the real-world examples; `sansqrit-chip examples` lists them."""
        with tempfile.TemporaryDirectory() as t:
            _run("examples", name, "--out", t)
            files = list(Path(t).glob("*.sqc"))
            if len(files) != 1:
                raise ChipError("name one example")
            return cls.load(files[0])

    def save(self, path):
        """Write a .sqc file."""
        file = {"format": "sansqrit-chip", "sqc_version": "1.0", "created_with": f"sansqrit_chip {__version__} for Python"}
        if self.about:
            file["about"] = self.about
        file["design"] = {k: v for k, v in self.design.items() if v or k != "shapes"}
        if self.process:
            file["process"] = self.process
        Path(path).write_text(json.dumps(file, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")

    # ── building ──
    def __getitem__(self, part):
        for c in self.design["components"]:
            if c["id"] == part:
                return Part(self, c)
        raise ChipError(f"there is no part '{part}'")

    @property
    def parts(self):
        return [Part(self, c) for c in self.design["components"]]

    def _free(self, prefix):
        used = {x["id"] for x in self.design["components"] + self.design["wires"]}
        return next(f"{prefix}{n}" for n in range(1, len(used) + 2) if f"{prefix}{n}" not in used)

    def _name(self, id, prefix):
        if id is None:
            return self._free(prefix)
        if any(x["id"] == id for x in self.design["components"] + self.design["wires"]):
            raise ChipError(f"'{id}' is used already")
        return id

    def add(self, kind, x, y, rot=0, id=None, **params):
        """Place a part with its centre at x, y (um). Parameters that are left out keep their defaults."""
        if kind not in _library():
            raise ChipError(f"there is no kind '{kind}'; see library()")
        if kind == "shape":
            raise ChipError("use add_shape for a shape from a mask file")
        e = _library()[kind]
        known = {p["key"]: p for p in e["params"]}
        for k, v in params.items():
            if k not in known:
                raise ChipError(f"{kind} has no parameter '{k}'; it has {', '.join(known) or 'none'}")
            if not known[k]["min"] <= float(v) <= known[k]["max"]:
                raise ChipError(f"{kind}: {k} must be {known[k]['min']} to {known[k]['max']} {known[k]['unit']}")
        c = {"id": self._name(id, e["prefix"]), "kind": kind, "x": float(x), "y": float(y), "rot": rot, "params": {k: float(v) for k, v in params.items()}}
        self.design["components"].append(c)
        return Part(self, c)

    def add_shape(self, gds, layer, x, y, datatype=0, cell=None, metal=False, id=None):
        """Place a shape from a GDSII file. `metal`: the layer shows metal that stays instead of metal that is removed."""
        id = self._name(id, "S")
        with tempfile.TemporaryDirectory() as t:
            here, out = Path(t) / "in.sqc", Path(t) / "out.sqc"
            self.save(here)
            _run("shape", gds, here, out, "--layer", layer, "--datatype", datatype, "--id", id, "--x", float(x), "--y", float(y), *(["--cell", cell] if cell else []), *(["--metal"] if metal else []))
            self.design = Chip.load(out).design
        return self[id]

    def connect(self, a, b, path=(), id=None):
        """Join two pins, for example chip.connect(q1["e"], q2["w"]). Without a path the program finds the route."""
        self.design["wires"].append({"id": self._name(id, "w"), "a": {"c": a[0], "p": a[1]}, "b": {"c": b[0], "p": b[1]}, "path": [list(map(float, p)) for p in path]})

    def flip_chip(self, gap_um=8.0, margin_um=760.0, bump_pitch_um=300.0):
        """Put a grounded chip face down over this one. Uses the process with indium bumps unless the file has its own."""
        if self.process is None or self.process["id"] in PROCESSES.values():
            self.process = None
            self.design["process"] = {"id": PROCESSES["flip"], "revision": "1"}
            self.design["technology"] = "hybrid"
        self.design["options"]["flip_chip"] = {"gap_um": gap_um, "margin_um": margin_um, "bump_pitch_um": bump_pitch_um}

    # ── results ──
    def _ask(self, command, *args, ok=(0,)):
        with tempfile.TemporaryDirectory() as t:
            f = Path(t) / "chip.sqc"
            self.save(f)
            return _run(command, f, *args, ok=ok)

    def check(self):
        """Rule and connection report."""
        return json.loads(self._ask("check", "--json", ok=(0, 1)))

    def analyze(self):
        """Frequencies, couplings, lifetimes, errors, collisions, cooling."""
        return json.loads(self._ask("analyze", "--json"))

    def circuit(self):
        """Capacitance matrices, junctions, resonators and lines."""
        return json.loads(self._ask("circuit", "--json"))

    def emulate(self, qasm, shots=1000, seed=1, temperature_k=None):
        """Run an OpenQASM program, or a built-in one by name, with the noise predicted for this chip."""
        more = ["--shots", shots, "--seed", seed, "--json"] + (["--temperature", temperature_k] if temperature_k else [])
        if re.fullmatch(r"[A-Za-z0-9_-]+", qasm):
            return json.loads(self._ask("emulate", qasm, *more))
        with tempfile.TemporaryDirectory() as t:
            f = Path(t) / "program.qasm"
            f.write_text(qasm, encoding="utf-8")
            return json.loads(self._ask("emulate", f, *more))

    def export(self, path):
        """Write the review package with the mask file and all reports."""
        self._ask("export", path)

    def netlist(self, path):
        """Write a SPICE netlist."""
        self._ask("circuit", "--spice", path)

    def palace(self, part, path, cell_um=3.0):
        """Write mesh and configuration of one part for the finite-element solver Palace."""
        self._ask("palace", part, path, "--cell", cell_um)

    def copy(self):
        return copy.deepcopy(self)


def sweep(chip, part, parameter, values, result=lambda chip: chip.analyze()):
    """Change one parameter step by step; returns [(value, result), ...]. The chip itself stays as it is."""
    out = []
    for v in values:
        c = chip.copy()
        c[part].params[parameter] = float(v)
        out.append((v, result(c)))
    return out

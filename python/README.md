# Sansqrit Chip for Python

Build, check and analyze quantum chips from scripts and notebooks. The package writes `.sqc` files and runs the `sansqrit-chip` program; it
needs Python 3.9 or later and no other packages.

Build the program first, in the main folder:

```powershell
cargo build --release -p chip-cli
```

```powershell
python -m pip install ./python
```

The program is searched in the variable `SANSQRIT_CHIP`, then the `PATH`, then `target/release`. After installing with pip, set one of the first two.

```python
from sansqrit_chip import Chip, sweep

chip = Chip("pair", width=5000, height=4000)
a = chip.add("xmon", 1900, 2000, f01_ghz=4.9)
b = chip.add("xmon", 3000, 2000, f01_ghz=5.05)
chip.connect(a["e"], b["w"])

print(chip.check()["errors"])
for f, j in sweep(chip, "Q1", "f01_ghz", [4.8, 4.85, 4.9], lambda c: c.analyze()["couplings"][0]["j_hz"]):
    print(f, j)
chip.save("pair.sqc")
```

| Call | Result |
|---|---|
| `Chip(name, width, height, process="superconducting")` | Empty chip; also `"hybrid"` and `"flip"` |
| `Chip.load(file)`, `Chip.example(name)`, `Chip.lattice(shape, qubits)` | A file, an example, a finished lattice |
| `Chip.for_program(qasm)` | A chip arranged for a program, and a report with the swaps |
| `add`, `add_shape`, `connect`, `flip_chip` | Place parts, place a shape from a GDSII file, wire pins, add a facing chip |
| `chip["Q1"].params["f01_ghz"] = 5.1` | Change a part |
| `check`, `analyze`, `circuit`, `emulate` | Results as dictionaries |
| `save`, `export`, `netlist`, `palace` | Write `.sqc`, release package, SPICE netlist, finite-element mesh |
| `sweep(chip, part, parameter, values, result)` | Change one parameter step by step |
| `library()` | All kinds with parameters, ranges and pins |

Mistakes raise `ChipError` with the message of the program.

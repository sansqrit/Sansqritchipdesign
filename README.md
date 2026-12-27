<img src="assets/icon.png" alt="Sansqrit Chip icon" width="96">

# Sansqrit Chip

Design quantum chips of any common kind by drag and drop, run them in an emulator with the noise their physics predicts, and export
mask data with the evidence a foundry needs. Written in Rust; one program, everything stays on your computer.

![A chip in the designer](docs/images/designer.jpg)

**What you get**

- **Parts for eight technologies**, freely mixed on one chip: superconducting, spins in silicon, topological, trapped ions, neutral atoms,
  diamond, photonics with a quantum LED, and control electronics with a RISC-V processor
- **31 real chips and concepts to open and change**: IBM, Google, Microsoft, Intel, Amazon, Quantinuum, QuEra, PsiQuantum, IQM, USTC,
  QuTech and others, from 2 qubits to a plan for 100,000
- **Your own shapes**: import a GDSII mask, and the program finds the pins and computes the capacitances
- **Flip chip**: a grounded chip face down over yours, with indium bumps, included in the field solution
- **A chip for your program**: give an OpenQASM program and get an arrangement that needs few swaps
- **An emulator**: run OpenQASM programs, lab measurements and RISC-V control programs on your design, change the temperature, switch
  noise sources on and off, and watch the qubits step by step
- **Physics from the drawing**: frequency, couplings, readout, T1, T2, gate errors, heat, superconductors, light
- **Cooling**: which method reaches your temperature, what each cable brings in, how long the cool-down takes
- **13 tutorials** inside the program, each with a real chip and checks that tell you when a step is done
- **Rule and connection checks** on the finished polygons, and a release package with GDSII masks, junction and pad lists, wafer map,
  process traveler, reports and digests
- **One file format**, [`.sqc`](docs/SQC_FORMAT.md): plain JSON, easy to read for people, programs and AI assistants

**Before you fabricate, know this.** The program prepares a tape-out, but no program alone makes a chip "approved for fabrication".
The bundled processes are demonstrations made from published values. No foundry has approved them, so the tool refuses to mark a
chip built on them as a submission. For a real run you need a foundry's process file and rule deck, a full-wave check of the package, and the
foundry's own sign-off. See [From design to foundry](#from-design-to-foundry).

**The example chips are estimates, not exact copies.** Companies do not publish their mask files. The examples are rebuilt from public papers
and documentation: they follow the published qubit count, arrangement and method; shapes, wiring and process are this program's own. The
companies have not reviewed or endorsed them. [examples/README.md](examples/README.md) lists the sources and differences of each one.

## Contents

[Quick start](#quick-start) · [First steps](#first-steps) · [The pages](#the-pages) · [Components](#components) · [Examples](#examples) ·
[Emulator](#emulator) · [Files](#files-sqc) · [Command line](#command-line) · [Python](#python) · [From design to foundry](#from-design-to-foundry) ·
[Your own process](#using-your-own-process) · [Architecture](#architecture) · [HTTP interface](#http-interface) · [Accuracy](#accuracy) ·
[Limits](#limits) · [Development](#development) · [Roadmap](#roadmap) · [Sources](#sources)

For AI assistants: start with [llms.txt](llms.txt) and [AGENTS.md](AGENTS.md). [docs/QUESTIONS.md](docs/QUESTIONS.md) answers common questions about chip design. Questions, designs and documents are also a
[Hugging Face dataset](https://huggingface.co/datasets/sansqrit/sansqrit-chip-design); `datasets/huggingface/upload_to_hf.py` renews it.

## Quick start

You need a current stable [Rust](https://rustup.rs) (tested with 1.100) and a current browser. On Windows, Rust also needs the Visual Studio C++ build tools.

```powershell
git clone https://github.com/sansqrit/Sansqritchipdesign.git
```

Then one file in the new folder starts everything. It builds the program when needed (a few minutes the first time) and opens the browser:

| System | Start | Add an icon |
|---|---|---|
| Windows | double-click `start.cmd` | `start.cmd icon` puts one on the desktop |
| macOS | double-click `start.command`, or `sh start.sh` | `sh start.sh icon` puts an app in `~/Applications` |
| Linux | `sh start.sh` | `sh start.sh icon` puts one in the applications menu |

Keep the window open while you work; closing it stops the program. Starting it twice only opens the browser again. Options are passed on, for
example `sh start.sh --port 9000`. The program has been built and tested on Windows 11 only. The scripts for Linux and macOS were tested in
an Ubuntu shell with a stand-in for the program, not on a Mac.

By hand, without the starter:

```powershell
cargo build --release -p chip-cli
```

```powershell
.\target\release\sansqrit-chip.exe serve --open
```

On Linux and macOS the program is `./target/release/sansqrit-chip`.

The address is <http://127.0.0.1:8787>. Choose **Tutorials**, or **Examples** to open a finished chip. The first build of a new qubit shape takes a
few seconds because the field equations are solved; after that, results are reused.

## First steps

The **Tutorials** page teaches everything step by step. In short, a two-qubit chip by hand:

1. **New chip**, start from *Empty chip, superconducting*. For parts of other technologies take *Empty chip, any technology*.
2. Drag **Xmon qubit** from the left onto the chip, twice, about 1.5 mm apart. The scale bar is at the bottom left.
3. Zoom in with the wheel if you like. Small circles mark the pins. Drag from the right pin of Q1 to the left pin of Q2. That is the coupler.
4. Click Q1. In the panel on the right press **Add readout**, then **Add drive line**. Do the same for Q2.
5. Drag from the right end of the first feedline to the left end of the second one.
6. Drag two **Launch pads** to the left and right of the feedline. Press `R` twice to turn the right one around. Connect them to the feedline ends.
7. Press **Assign frequencies** and accept 5 GHz.
8. The bar at the bottom shows *All checks pass*. Open **Device physics** for the predictions and **Fabrication** to export the package.

### Mouse and keyboard

| Action | How |
|---|---|
| Move the view | right or middle button, or Space and drag |
| Zoom, fit the chip | wheel or `+` `-`, `F` |
| Select several | Shift+click, or drag a box |
| Rotate, delete | `R`, `Del` |
| Nudge | arrow keys; Shift moves 100 µm |
| Undo, redo | Ctrl+Z, Ctrl+Y |
| Copy, paste | Ctrl+C, Ctrl+V |

A resonator snaps to a feedline when you drop it near one. Dragging a feedline takes its resonators along. Wires are routed again whenever
something moves; *Edit waypoints* fixes a route by hand.

### Import a shape, cover the chip, start from a program

- **Own shape.** Double-click *Own shape* and choose a GDSII file. Pick the cell, the layer, and whether it shows metal or gaps. Lines that reach the
  edge of the drawing become pins `p1` to `p8`. The drawing is stored in the design, so the `.sqc` file is complete.
- **Flip chip.** Click the empty chip and switch on *Flip chip*. Bond pads must stay in the uncovered rim. Lines then cross over the facing
  chip instead of on airbridges, and all capacitances and line impedances include the ground above.
- **From a program.** *New chip*, start from *Arrangement for my program*, paste OpenQASM. Up to 200 qubits. Program qubit *k* is chip qubit *Q(k+1)*.
- **Circuit.** *Device physics*, tab *Circuit*, shows every capacitance and inductance and writes a SPICE netlist.
- **Palace.** A qubit, coupler, capacitor or own shape has *Export for Palace*: mesh and configuration for that finite-element solver.

## The pages

| Page | What it is for |
|---|---|
| Projects | Create, open and delete chips; import and export `.sqc`; restore saved revisions |
| Examples | 31 chips from around the world with their published figures and sources |
| Tutorials | 13 lessons on real chips, with live checks |
| Designer | Drag and drop, wiring, parameters, live summary |
| Device physics | Every qubit and device with what limits it; pulse simulator; flux tuning; couplings; frequency collisions and yield; feedline spectrum; equivalent circuit |
| Emulator | Programs, lab measurements, temperature sweep, RISC-V controller, light, superconductor |
| Cooling | Cooling methods, refrigerator stages and wiring, cool-down |
| Whole machine | Chips, lines, heat, refrigerators and error-corrected qubits for a large machine |
| Checks | All findings and rules; click a finding to see it on the chip |
| Fabrication | Release conditions, wafer map, package export, check of a received package |
| Components, Process | Reference of all parts; materials, design rules, layers and steps, and import of your own process |

Work is saved automatically. If the same chip is open in two windows, the older copy cannot overwrite the newer one.

![A program on the IBM-style 5-qubit chip](docs/images/emulator.jpg)

![Example chips](docs/images/examples.jpg)

![Predictions for one qubit](docs/images/physics.jpg)

![A flip-chip design arranged for a program; the violet area is the facing chip](docs/images/flip-chip.jpg)

![The chip as an electrical circuit](docs/images/circuit.jpg)

![A heavy-hexagon chip with 100 qubits, dark theme](docs/images/heavy-hex-100.jpg)

## Components

| Technology | Parts |
|---|---|
| Superconducting | Xmon, pocket and concentric transmon, finger capacitor, own shape from a mask file, fluxonium, cat qubit, tunable coupler, readout resonator, feedline, junction test array |
| Spins in silicon | Spin qubit array (silicon or germanium), phosphorus donors |
| Topological | Majorana tetron |
| Trapped ions, neutral atoms, diamond | Surface ion trap, atom array, NV centre |
| Photonic | Quantum LED, photon pair source, interferometer, single-photon detector, grating coupler, microwave-optical transducer |
| Control electronics | RISC-V control processor, pulse driver, readout digitizer |
| Everywhere | Launch pad, bump pad, alignment mark |

[docs/COMPONENTS.md](docs/COMPONENTS.md) lists every parameter with its range, every pin, and the temperature and field each part tolerates.

You set the target frequency of a transmon. The tool computes the capacitance of the shape and sizes the junction to match. Pins only connect
when both carry the same thing: current, light or ions. A chip gets a warning when a part cannot work at its temperature or field.

**Control processor: RISC-V, not Arm.** Arm cores need a licence, so this program emulates the open RISC-V instruction set with a few
extra pulse instructions. The block on the chip is an outline with power, clock and pads for a die you supply, not a synthesised processor.

## Examples

| Technology | Chips |
|---|---|
| Superconducting | IBM 5-qubit, Falcon, Eagle, Heron, Nighthawk; Google Sycamore, Willow; Zuchongzhi 3.0; IQM Garnet; ten-qubit processor of 2017; fluxonium pair (MIT); AWS Ocelot; tunable coupler pair |
| Spin | Intel Tunnel Falls; QuTech six-qubit silicon, four-qubit germanium, spins linked by a resonator; hot silicon qubits; UNSW donors |
| Topological | Microsoft Majorana 1 (the physics behind it is disputed; the program says so) |
| Ions and atoms | Quantinuum H2 and Helios; QuEra Aquila; Caltech 6100-atom array |
| Diamond and light | QuTech ten-qubit register; Quandela Ascella; PsiQuantum Omega; entangled-light LED; qubit-to-light converter |
| Concepts | RISC-V hybrid module; 100,000-qubit system |

All are in [examples/](examples/README.md) as `.sqc` files, with four small designs of this project. They are estimates from public documents, not the exact chips. Open one, change it, rebuild it, test it and export it like your own.

## Emulator

| Tab | What it does |
|---|---|
| Programs | OpenQASM 2 or 3 on up to 14 qubits of your chip. Histogram with and without noise, Bloch spheres step by step, list of where the errors come from |
| Lab measurements | T1, Ramsey, echo, Rabi, readout, randomised benchmarking, GHZ states, with fits next to the predicted values |
| Temperature | The finished chip measured from cold to warm: entanglement, lifetimes, excited population, readout |
| Controller | RISC-V programs that read qubits and react, with timing |
| Light | Photon losses from source to detector, two-photon interference, rates |
| Superconductor | Gap, broken pairs, resonator quality and frequency, and critical field of a film |

The noise is not typed in. It follows from the shapes, materials, temperature and wiring of the design. Results can be saved as CSV.

## Files: .sqc

A `.sqc` file holds the design, the process it was made for, and its background, as JSON. Export and import it on the Projects page.
[docs/SQC_FORMAT.md](docs/SQC_FORMAT.md) explains the format; [docs/sqc.schema.json](docs/sqc.schema.json) is a JSON Schema for
validation and editors. A minimal file, two coupled qubits still without readout:

```json
{
  "format": "sansqrit-chip",
  "sqc_version": "1.0",
  "design": {
    "schema_version": "1.0.0",
    "project_id": "demo",
    "name": "Demo",
    "technology": "superconducting_transmon",
    "process": { "id": "sansqrit-demo-al", "revision": "1" },
    "operating": { "stage_temperature_k": 0.015 },
    "die": { "width": 5000, "height": 5000 },
    "components": [
      { "id": "Q1", "kind": "xmon", "x": 1500, "y": 2500, "params": { "f01_ghz": 5.0 } },
      { "id": "Q2", "kind": "xmon", "x": 2600, "y": 2500, "params": { "f01_ghz": 5.12 } }
    ],
    "wires": [
      { "id": "w1", "a": { "c": "Q1", "p": "e" }, "b": { "c": "Q2", "p": "w" } }
    ]
  }
}
```

## Command line

The same engine works without the browser.

| Command | Purpose |
|---|---|
| `serve [--port 8787] [--data projects] [--open]` | Start the designer; `--open` also opens the browser |
| `new OUT.sqc --shape chain\|grid\|heavy-square\|heavy-hex -n N [--tunable] [--name NAME]` | Write a complete design |
| `examples [ID\|all] [--out FOLDER]` | List the examples, or write them |
| `check DESIGN [--process FILE] [--json]` | Run all rule and connection checks |
| `analyze DESIGN [--process FILE] [--json]` | Predict the device |
| `emulate DESIGN [PROGRAM.qasm\|bell\|ghz ...] [--shots N] [--temperature K] [--json]` | Run a program on the chip |
| `arrange PROGRAM.qasm OUT.sqc [--tunable] [--name NAME] [--json]` | Write a chip arranged for a program |
| `shape FILE.gds [DESIGN OUT --layer N --datatype N --cell NAME --metal --id ID --x X --y Y]` | List the layers of a mask file, or place one as a part |
| `circuit DESIGN [--json] [--spice FILE]` | Capacitances, junctions, resonators and lines; SPICE netlist |
| `palace DESIGN PART OUT.zip [--cell 3]` | Mesh and configuration of one part for Palace |
| `export DESIGN OUT.zip [--process FILE] [--stage ...]` | Write the release package |
| `verify-package ZIP` | Check digests and rebuild the layout from the design inside |
| `convert IN OUT` | Convert between `.sqc` and a bare design in `.json` |
| `library [--json] [--schema]` | List all components, or print the JSON Schema |
| `process FILE` | Check a process file and print its digest |

Exit codes: 0 success, 1 rule errors, 2 invalid input or refused release. An example:

```powershell
.\target\release\sansqrit-chip.exe new my-chip.sqc --shape heavy-hex -n 23
```

```powershell
.\target\release\sansqrit-chip.exe check my-chip.sqc
```

```powershell
.\target\release\sansqrit-chip.exe emulate my-chip.sqc ghz --shots 5000
```

```powershell
.\target\release\sansqrit-chip.exe export my-chip.sqc my-chip.zip
```

```powershell
.\target\release\sansqrit-chip.exe verify-package my-chip.zip
```

## Python

The package in [python/](python/README.md) builds chips from scripts and notebooks. It needs Python 3.9 or later, no other packages, and the built program.

```python
from sansqrit_chip import Chip, sweep

chip = Chip("pair", width=5000, height=4000)
a = chip.add("xmon", 1900, 2000, f01_ghz=4.9)
b = chip.add("xmon", 3000, 2000, f01_ghz=5.05)
chip.connect(a["e"], b["w"])
print(chip.analyze()["couplings"][0]["j_hz"])
chip.save("pair.sqc")
```

## From design to foundry

A release has one of three stages. Each one demands more than the one before.

| Stage | Conditions |
|---|---|
| `review` | Design matches the process revision; the mask file reads back identical to the drawing |
| `submission-approved` | No rule errors; process authorized by a foundry; SHA-256 of the foundry rule deck; run ID; approval reference |
| `foundry-accepted` | All of the above and the foundry's receipt |

What to do for a real run:

1. Choose a foundry and sign its agreement. Its design kit, rule deck and layer numbers are confidential, so none is included here.
2. Write them into a [process file](#using-your-own-process) and import it. Rebuild and fix every finding.
3. Simulate the chip in its package with a full-wave solver (for example Palace, HFSS or Sonnet). Box modes and carrier chips are not in this tool.
4. Export a review package, and have a second person check `layout.gds` in KLayout with the included `layers.lyp`.
5. Run the foundry's rule deck on `layout.gds`. Enter its digest, the run ID and the approval, and export as `submission-approved`.
6. Send the package. When the foundry confirms, export as `foundry-accepted` with the receipt number.

The tool records these references; it cannot verify them, and it never contacts a foundry.

### Contents of a package

| File | Content |
|---|---|
| `layout.gds` | Masks with a 1 nm grid |
| `layers.lyp`, `layer_map.csv` | KLayout colours; layer numbers and whether drawn shapes are removed or remain |
| `junctions.csv` | Size, critical current and expected room-temperature resistance of each junction |
| `pads.csv`, `wafer_map.csv`, `traveler.md` | Bond or bump list, die positions, process steps |
| `chip.sqc` | The design with its process, to open again in this program |
| `circuit.cir` | Lumped circuit as a SPICE netlist |
| `netlist.json`, `design.json`, `process.json` | Connections, and everything needed to rebuild the layout |
| `device_profile.json`, `sparameters/*.s2p` | Predicted device for circuit simulators and for the network analyser |
| `reports/` | Rule checks, device analysis, release conditions |
| `manifest.json` | Stage, process, and SHA-256 of every file |

## Using your own process

Copy [pdk/sansqrit-demo-al.json](pdk/sansqrit-demo-al.json) (superconducting),
[pdk/sansqrit-demo-hybrid.json](pdk/sansqrit-demo-hybrid.json) (with layers for all technologies) or
[pdk/sansqrit-demo-flip.json](pdk/sansqrit-demo-flip.json) (also with indium bumps and a facing chip), change it, check it, and import it on the Process page.

```powershell
.\target\release\sansqrit-chip.exe process pdk/sansqrit-demo-al.json
```

| Part | Content |
|---|---|
| `id`, `revision`, `kind` | Name. `synthetic` can only be reviewed; `authorized` needs `authorization` with foundry, agreement reference and rule deck digest |
| `stack` | Substrate, film, junction critical current density and capacitance, resistance spread, loss values |
| `rules` | Smallest widths and gaps, junction overlap, bridges, bends, exposure field |
| `layers` | Layer numbers, purpose, polarity |
| `wafer`, `steps` | Diameter, edge exclusion, dicing street; process sequence |

An installed revision never changes: importing different content under the same name and revision is refused. `authorized` is your own
declaration. Loss values decide T1 and T2, so replace the typical ones with your measurements.

## Architecture

```text
 Browser: designer, physics, emulator, tutorials, fabrication      ui/   (plain JavaScript, Sansqrit design system)
        |  JSON over HTTP, 127.0.0.1 only
 chip-cli       server and command line
        |
 chip-engine    analysis, emulator, examples, lattices, release package, project store
        |                     |
 chip-verify    rules, connectivity          chip-physics   fields, qubits of all kinds, lines, light, noise, cooling, yield
        |                     |
 chip-layout    cells, router, airbridges, polygons, GDSII
        |
 chip-core      design and process formats, units, digests
```

One path leads from drawing to mask:

```text
design.json -> parametric cells -> field solution -> junction size and resonator length -> routing -> polygons
            -> rule and connection checks -> device analysis -> GDSII -> read back and compare -> package
```

Principles:

- **The design file is the only source.** Masks, reports and the picture on screen are derived from it and can be rebuilt byte for byte.
- **Integer geometry.** All polygons are in nanometres. Screen, checks and mask use the same ones.
- **Checks do not trust the drawing.** Connectivity is extracted from the polygons and compared with the intended netlist.
- **Physics follows the shape.** Capacitances come from a field solver, not from a table.
- **Local and closed.** The server accepts only connections from this computer, checks the Host and Origin headers, demands a custom
  header for every change, and sends nothing to the internet.

| Folder | Content |
|---|---|
| `crates/` | The six Rust crates above |
| `ui/` | The interface; compiled into the program |
| `pdk/` | Demonstration processes |
| `examples/` | Example designs, with sources and disclaimer |
| `start.cmd`, `start.sh`, `start.command` | Starters for Windows, Linux and macOS |
| `assets/`, `tools/` | Icon; scripts that draw it and write `examples/README.md` |
| `python/` | Python package |
| `verification/` | Independent comparison in Python |
| `docs/` | [Physics](docs/PHYSICS.md), [validation](docs/VALIDATION.md), [file format](docs/SQC_FORMAT.md), [components](docs/COMPONENTS.md), [plan](docs/PLAN.md) |
| `projects/` | Your chips (not in git): `design.json`, `revisions/`, installed processes in `_pdk/`, deleted chips in `_trash/` |

## HTTP interface

For scripts. Changes need the header `X-Sansqrit: 1`. Errors come back as `{"error": "..."}`.

| Address | Method | Purpose |
|---|---|---|
| `/api/library` | GET | Components, parameters, processes |
| `/api/build` `/api/check` `/api/analyze` | POST `{design}` | Polygons, findings, predictions |
| `/api/tuning` `/api/pulse` | POST `{design, qubit, pulse}` | Flux curve, driven qubit |
| `/api/assign` `/api/template` | POST | Choose frequencies, create a lattice, or an arrangement when `program` is given |
| `/api/circuit` `/api/netlist` | POST `{design}` | Equivalent circuit, SPICE netlist |
| `/api/palace` | POST `{design, qubit, cell_um}` | Mesh and configuration of one part |
| `/api/mask` | POST, GDSII file | Cells and layers; `/api/mask/CELL/LAYER/DATATYPE/etch` (or `metal`) returns one as a drawing |
| `/api/gates` `/api/export` `/api/gds` | POST `{design, release}` | Release conditions, package, mask file |
| `/api/check-package` `/api/process` | POST | Check a package, install a process |
| `/api/projects`, `/api/projects/ID`, `/api/projects/ID/revisions` | GET, PUT, POST, DELETE | Stored chips |
| `/api/projects/ID/sqc`, `/api/import` | GET, POST | A chip as `.sqc`; open a `.sqc` file |
| `/api/catalogue`, `/api/catalogue/ID` | GET, POST | List, read and open examples |
| `/api/emulate` | POST `{design, job: {text, shots, seed}, temperature_k}` | Run a program |
| `/api/qubits` `/api/experiment` `/api/warm` | POST | Qubits with their noise, lab measurements, temperature sweep |
| `/api/control` | POST `{design, text, shots, clock_hz}` | Run a RISC-V program |
| `/api/optics` `/api/cooldown` `/api/superconductor` | POST | Light path, cool-down curve, film properties |

## Accuracy

The results were compared with KLayout, gdstk, scqubits, QuTiP, three separate field solvers and published yields. A selection:

| Quantity | Difference |
|---|---|
| Mask areas and connections (KLayout, gdstk) | none |
| Qubit frequency (scqubits) | below 1e-13 |
| Qubit capacitance (3D finite differences) | 0.2 % |
| Capacitances of Xmon, concentric transmon and finger capacitor, open and under a facing chip (finite elements) | up to 3.6 % |
| Finger capacitors of Göppl et al. (published simulation) | 1 to 12 % too small |
| Readout shift (exact diagonalisation in QuTiP) | 1.3 % |
| Collision-free heavy-hexagon chips (Hertzberg et al.) | 69, 34, 10 % here; 70, 33, 8 % published |
| Fluxonium frequency (scqubits) | below 1e-11 |
| Emulator results with loss, dephasing and heat (QuTiP) | within the scatter of 100,000 runs |
| Masks of ten chips of other technologies (KLayout rule check) | no violations |

The method, and what the model leaves out, is in [docs/VALIDATION.md](docs/VALIDATION.md). These comparisons test the
calculation. They do not replace measurements: no chip made with this tool has been measured yet.

**Two levels of detail.** Transmons, resonators and lines are computed from the drawn shape with a field solver. The other technologies use
compact models with constants from publications. They are planning estimates that show trends and limits; [docs/PHYSICS.md](docs/PHYSICS.md)
says which is which.

Speed on a four-core laptop: a 100-qubit heavy-hexagon chip shows a changed layout after about 1 second and all checks and physics after
about 3 seconds. A first complete check of that chip from the command line takes about 8 seconds.

## Limits

- Technologies other than transmons use compact models, not field or device simulation. Processes for them differ so much between
  foundries that the bundled hybrid process only shows which layers are needed. No single foundry offers all of them together today.
- The emulator uses up to 14 qubits at a time, and of a large array only the first 64 can be chosen. It has no crosstalk between gates that run at once and no leakage to higher levels.
- In the reconstructions of large IBM, Google and USTC chips, tunable couplers between qubits are replaced by fixed lines.
- The plan for a whole machine counts chips, heat and lines. It does not model the links between chips.
- Control processor, driver and digitizer are outlines for dies you supply.
- Field solutions are quasi-static. No package modes, no coupling between distant lines.
- The facing chip of a flip-chip design is a plain grounded plane: nothing can be drawn on it, and bumps are not part of the field solution.
- An own shape gives capacitances only. It has no junction, so it is not a qubit in the analysis.
- The export for Palace was checked with a small finite-element program in `verification/`, not with Palace itself.
- One die must fit one exposure field. With the demonstration rules that is a chain of about 30 qubits, or a lattice of about 240
  (heavy hexagon) to 350 (grid). Larger designs can be drawn, and the size check reports them.
- Yield counts frequency collisions of transmons only. Broken junctions and other defects are not included.
- With the default qubit shape (−255 MHz anharmonicity), large fixed-frequency lattices have almost no collision-free chips even after laser tuning. The tool says so and
  names the remedies.
- Single user, no login. Do not expose the port to a network.

## Development

```powershell
cargo test --workspace
```

To change the interface without rebuilding, serve it from the folder and reload the browser:

```powershell
cargo run --release -p chip-cli -- serve --ui ui
```

Tools for developers, in `crates/chip-engine/examples`: `sweep` builds lattices of many sizes and lists any findings, `yields` prints
collision-free yields, `converge` shows mesh convergence, `reference` writes the numbers for the Python comparison.

```powershell
cargo run --release -p chip-engine --example yields
```

To add a component, follow the steps in [AGENTS.md](AGENTS.md). The palette, the inspector, the schema and the command line pick it up.

The Python package has its own tests: `python -m unittest discover python/tests`.

The suite takes several minutes. `docs/COMPONENTS.md` and `docs/sqc.schema.json` are written by the program, and a test fails when they are out of date.

`.gitignore` leaves out build results, your chips in `projects/`, and ZIP packages. Never commit a foundry's process file to a public repository.

## Roadmap

1. Import of measured data, to replace the typical loss values and compare prediction with device
2. Import of results from full-wave solvers, and export of whole chips to them
3. Circuits on the facing chip, and through-silicon vias
4. Tunable couplers in the large lattices, and crosstalk and leakage in the emulator
5. OASIS output and foundry rule decks run directly in KLayout

## Sources

Models and numbers: [Göppl et al.](https://arxiv.org/abs/0807.4094) (coplanar lines), [Koch et al.](https://arxiv.org/abs/cond-mat/0703002) (transmon),
[Hertzberg et al.](https://arxiv.org/abs/2009.00781) (frequency collisions), [Krinner et al.](https://arxiv.org/abs/1806.07862) (cryostat),
[Qiao et al.](https://arxiv.org/abs/2604.11379) (design rules), [SQuADDS](https://arxiv.org/abs/2312.13483) (measured designs),
[Wong et al.](https://arxiv.org/abs/2611.40118) (worked example), [Kosen et al.](https://arxiv.org/abs/2112.02717) (flip chip).

Each example names the publications behind it, and [docs/PHYSICS.md](docs/PHYSICS.md) lists the source of each model. Company and product names belong
to their owners, who have not reviewed or endorsed this project.

Related tools worth knowing: [Quantum Metal](https://pypi.org/project/quantum-metal), [KQCircuits](https://github.com/iqm-finland/KQCircuits),
[EDA-Q](https://github.com/Q-transmon-xmon/EDA-Q) ([compared here](docs/COMPARISON_EDA-Q.md); several features were added after that comparison, written anew),
[KLayout](https://www.klayout.de), [scqubits](https://github.com/scqubits/scqubits), [Palace](https://github.com/awslabs/palace).

License: Apache-2.0, see [LICENSE](LICENSE).

# Validation

What was compared with an independent source, how, and with what result. "Independent" means a different program or a
published number, not a second run of the same code. No device made from this tool has been measured yet.

## Results

| Quantity | Compared with | Result |
|---|---|---|
| Area of all ten mask layers, tool vs file | KLayout 0.30 and gdstk 1.0 reading `layout.gds` | equal to 1e-13 |
| Smallest metal width, etched gap, edge distance | KLayout rule checks on the file | both find 0 violations; at a deliberately tight limit of 7 µm KLayout reports 10127 and 69, so the comparison is not empty |
| Connectivity | KLayout net extraction | 52 nets including ground, 21 separate pad signals, no pad on ground, in both |
| Qubit frequency (9 qubits) | scqubits | 2e-14 relative |
| Anharmonicity (9 qubits) | scqubits | 5e-13 relative |
| Readout shift 2χ (9 qubits) | exact diagonalisation of qubit and resonator in QuTiP | within 1.3 % |
| Residual ZZ | QuTiP | 1e-9 relative |
| Populations during a 20 ns pulse with loss | QuTiP master equation | within 5e-8 |
| Capacitance of an Xmon, 81.02 fF | separate 3D finite-difference solver, extrapolated: 81.21 fF | 0.23 % |
| Capacitances of the Xmon, concentric transmon and finger capacitor, open and with a facing chip at 8 µm | trilinear finite elements written for this check, reading the export for Palace | largest difference of any element above 1 % of the largest: 2.1 and 2.4 %, 2.7 and 3.6 %, 2.0 and 2.1 %. The reference itself still moves by 4 to 6 % between its last two meshes, before extrapolation |
| Finger capacitors with 1+1 to 8+8 fingers | Göppl et al. 2008, table II, simulated: 3.98, 11.3, 26.4, 42.9, 56.4 fF | 3.94, 10.44, 24.00, 37.77, 51.61 fF: 1 to 12 % too small. The paper does not state the distance to ground; the oxide on its substrate was replaced by an equivalent permittivity of 6.6 |
| Coupling of resonator and feedline | separate 2D finite-difference solver, ground strip 5, 10, 20 µm | 0.0921, 0.0598, 0.0321 vs 0.0909, 0.0589, 0.0316: within 1.6 % |
| Collision-free heavy-hexagon chips at 14 MHz scatter | Hertzberg et al., Table 2: 70 %, 33 %, 8 % for 23, 65, 127 qubits | 69 %, 34 %, 10 % |
| Fluxonium frequency at half flux (2 qubits of `fluxonium-pair`) | scqubits | 1e-11 relative |
| Emulator: two qubits, Bell state, 8 us of idling, second round of gates, at 15 mK and at 120 mK, with loss, heat and dephasing | exact master equation in QuTiP | all four outcomes within 0.8 standard deviations of 100,000 runs |
| Masks of ten chips of other technologies, width and space of every layer | KLayout | 0 violations. The first run found cracks where curved waveguides and gate leads met other shapes. They were fixed, and the built-in check now finds such corners |

The tool also meets closed-form results in its unit tests: impedance of the coplanar line, capacitance of a disc, transmon
asymptotics, the coupled-line quality factor against a full network calculation, and Rabi oscillation.

## What was not compared

The compact models of section 10 of [PHYSICS.md](PHYSICS.md) are tested against single published values or closed forms, not against device
simulators. Expect them to show trends and orders of magnitude. The example chips are not expected to reproduce the measured figures of
the originals, because their shapes and materials are not public.

## Numerical error of the field solver

Every run solves two meshes and extrapolates. Refining the mesh from 4 µm to 1.5 µm changes the total capacitance by about
0.4 % and coupling capacitances by about 1 %. The two-mesh difference of every qubit is in `mesh_change` of the analysis.

## What the field model leaves out

| Simplification | Size of the effect |
|---|---|
| Substrate of infinite depth instead of 500 µm with vacuum below | under 0.1 % of the capacitance (conformal mapping) |
| Metal of zero thickness instead of 200 nm | an estimated 0.1 % to 0.4 % for gaps of 24 µm, up to 0.8 % for gaps of 6 µm |
| Over-etching of the substrate, airbridge capacitance, bumps, metal above the die other than the plain facing chip | not included |
| Waves inside components, box and package modes, coupling between distant lines | not included; needs a full-wave solver |

Lifetimes depend mostly on material losses that no layout program can predict. The demonstration process uses typical values.
Treat T1 and T2 as a comparison between designs until your own measurements are in the process file.

The first comparison with finite elements found a real error: fingers of 4 µm were one panel wide, and the capacitor came out 20 % too small. The mesh now
follows the width of metal and gaps. The same comparison showed that the export for Palace drew curves in steps too coarse for narrow spacings;
the steps now shrink with the cell size.

## Test suites

`cargo test --workspace` covers: units and schema, geometry, GDSII round trip, router, physics against closed forms, rule checks
on seeded defects (cut wire, sharp cracks, short, thin metal, missing junction and others must each trigger the right rule), all lattices,
loose parts in all rotations, package tampering, blocked submissions, and the running server including refusal of foreign sites. Also every component wired on all pins, all 31 example chips (build, checks,
finite results, round trip through `.sqc`), the RISC-V core, the emulator against closed forms, and agreement of the generated documents.

The template sweep builds every lattice in many sizes and lists any that is not clean:

```powershell
cargo run --release -p chip-engine --example sweep -- 100 5
```

Result: 160 designs, none with findings. Larger designs fail only the die size rule, once the die exceeds the 26 x 33 mm
exposure field: chains above 31 qubits, heavy hexagons between 240 and 300.

## Repeating the comparison with KLayout, gdstk, scqubits and QuTiP

```powershell
python -m venv venv
.\venv\Scripts\python.exe -m pip install klayout gdstk numpy scipy scqubits qutip
cargo run --release -p chip-cli -- export examples/grid-9-tunable.sqc grid9.zip
cargo run --release -p chip-engine --example reference -- reference.json
.\venv\Scripts\python.exe verification/referee.py grid9.zip reference.json
.\venv\Scripts\python.exe verification/coupling_fd.py
.\venv\Scripts\python.exe verification/xmon_fd.py reference.json
```

`referee.py` ends with `ALL AGREE` or a list of the differences.

The comparison with finite elements takes a design and the name of one part; choose a cell size of about a third of the narrowest gap or less:

```powershell
.\venv\Scripts\python.exe verification/palace_fem.py target/release/sansqrit-chip.exe examples/two-qubits-by-hand.sqc Q1 4
```

Palace itself was not installed or run.

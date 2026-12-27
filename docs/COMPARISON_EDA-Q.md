# Sansqrit Chip and EDA-Q compared

[EDA-Q](https://github.com/Q-transmon-xmon/EDA-Q) is an open-source design tool for quantum chips. Its README lists the Institute of Physics
of the Chinese Academy of Sciences, Zhejiang University, Nanjing University, Origin Quantum and others as contributors.
The first version of Sansqrit Chip was built without knowledge of it. After this comparison, seven ideas were taken up: more shapes, own shapes from GDS files,
flip chip, arrangement from a program, a circuit view, export to a field solver, and a Python package. They were written anew in Rust and Python;
Sansqrit Chip contains none of EDA-Q's code. The table shows the state after these additions.

**How this was done.** On 26 December 2026 the documentation and Python source of EDA-Q were read at commit
[`8bbab1a`](https://github.com/Q-transmon-xmon/EDA-Q/tree/8bbab1a99c75b147a747c5244955057ed418cf0b) (20 September 2026). The program was not run.
Notebooks, pictures and the packaged downloads were not examined, and a download may contain more than the public source. "Not found" means
not found in that source. This comparison was written on the Sansqrit side, so check anything that matters to you.

## In short

- **EDA-Q is stronger** in the variety of superconducting shapes, circuits on both chips of a flip-chip stack, an editable circuit, links to Ansys field simulators and ready-made downloads.
- **Sansqrit Chip is stronger** in checking the finished masks, predicting lifetimes and errors from the drawn shapes, running programs with that noise,
  cooling, and the number of qubit technologies.
- They fit together: EDA-Q leads towards detailed field simulation, Sansqrit Chip towards quick estimates and checks.

## Feature by feature

| Area | EDA-Q | Sansqrit Chip |
|---|---|---|
| Form | Python library and PyQt5 desktop program | Rust program with a browser interface and command line |
| Installing | Packaged downloads (v3.1.0: 854 MB), or a conda environment | Built from source; needs Rust. No packaged download |
| Scripting | Python API | Python package around the program; command line, HTTP and JSON |
| Superconducting shapes | Large library: about 20 qubit shapes, many resonators, couplers and capacitors, some in a folder named after Qiskit Metal | 11 parts, among them three transmon shapes, a finger capacitor, a tunable coupler, fluxonium and cat qubit, plus pads and marks |
| Own shapes | Turns a GDS file into a component | Turns one layer of a GDS file into a part, finds its pins and computes its capacitances. No junctions in it |
| Trapped ions | 3D trap geometry, exported as STEP. No trapping calculation found | Surface trap with mask layers and an estimate of the trap |
| Photonics | Separate program: A* waveguide routing, reads and writes GDS | Source, interferometer, detector, coupler, LED and transducer with simple models |
| Spins, neutral atoms, diamond, topological | Not found | Parts with simple models |
| Arrangement | Square, hexagonal, random, or found from a quantum program by a genetic algorithm | Chain, grid, heavy square, heavy hexagon, or found from a quantum program by simulated annealing |
| Wiring, superconducting | Constructed for fixed styles: flip-chip, IBM-style flip-chip, off-chip control | A* search around obstacles, right-angle crossings with airbridges or over the facing chip |
| Flip-chip | Two-chip layouts, indium bumps, tunnel bridges | A grounded facing chip with indium bumps, included in all capacitances and lines. No circuits on the facing chip |
| Equivalent circuit | Editable circuit, calculated with QuCAT: frequencies, anharmonicity, Kerr, loss | Table of capacitances, junctions and resonators, SPICE netlist; no circuit editor |
| Capacitance | Ansys Q3D or HFSS through scripts; needs an Ansys licence | Built-in field solver, 0.23 % from a separate 3D solver for an Xmon and up to 3.6 % for other shapes; export for the free solver Palace, not yet run there |
| Resonators and transmission | HFSS, needs an Ansys licence | Formulas for the line; no full-wave simulation |
| Lifetimes | Calls scqubits with values that the user gives | Calculated from shapes, materials, lines and temperature, listed by cause |
| Frequency collisions | Frequency allocation as an optimisation problem; module not connected to the rest | Assigned automatically, with an estimate of the share of good chips |
| Programs with noise | Noise models for Qiskit from T1 and T2 values; module not connected to the rest | Emulator up to 14 qubits, noise taken from the design |
| Design rules on masks | Not found for superconducting chips. The process check reports that width and spacing need a separate check | Width, spacing, die, junction and airbridge rules on the finished polygons |
| Connection check | Not found | Opens, shorts, missing junctions, floating metal |
| Processes | Versioned packages with project overrides. The published rules are redacted to 0.0 | Versioned process files with digests; demonstration values only |
| Cooling | Not found | Refrigerator, line attenuation, heat load |
| Output | GDSII, STEP, pictures | GDSII and a package with netlist, junction list, reports and digests |
| Automated tests | Not found | 96, of them 5 for the Python package |
| Examples | Notebooks and demonstrations | 31 chips with sources, 13 tutorials |
| Licence | Apache 2.0; the photonic part states GPL-3.0 | Apache 2.0 |

Neither project documents a chip that was made and measured with it, as far as the material read shows.

## Things to know before using parts of EDA-Q

1. **The photonic part is marked GPL-3.0** in its
   [README](https://github.com/Q-transmon-xmon/EDA-Q/blob/8bbab1a99c75b147a747c5244955057ed418cf0b/photonic_quantum_chip/README.md),
   although the repository as a whole is Apache 2.0. Do not copy that code into this Apache-licensed project without permission from its authors.
2. **The process framework is not connected in the public source.** Its
   [README](https://github.com/Q-transmon-xmon/EDA-Q/blob/8bbab1a99c75b147a747c5244955057ed418cf0b/pdk/README.md) describes methods of `Design`, but
   [`api/design.py`](https://github.com/Q-transmon-xmon/EDA-Q/blob/8bbab1a99c75b147a747c5244955057ed418cf0b/api/design.py) does not contain them and `api/pdk.py` is absent.
3. **One formula seems to mix units.** `calculate_qubits_parms` in
   [`api/equivalent_circuit.py`](https://github.com/Q-transmon-xmon/EDA-Q/blob/8bbab1a99c75b147a747c5244955057ed418cf0b/api/equivalent_circuit.py) multiplies Ec
   by 2π but not the frequency. For 5 GHz and Ec = 250 MHz it gives Ej = 3.4 GHz; with the same units throughout, the formula gives 13.8 GHz.
   This was calculated by hand from the code and not confirmed with the authors.

## What is still missing in Sansqrit Chip

| | Addition | Why |
|---|---|---|
| 1 | **Ready-made downloads** for Windows, Linux and macOS | EDA-Q can be tried without installing a toolchain; this program needs Rust |
| 2 | **Circuits on both chips** of a flip-chip stack | The facing chip is only a grounded plane so far |
| 3 | **Junctions in own shapes** | An imported shape gives capacitances but cannot be a qubit |
| 4 | **A run in Palace itself**, and import of its results | The export was checked only with a small separate finite-element program |
| 5 | **More superconducting shapes**, among them a lumped resonator | EDA-Q still has the larger library |

**Not worth copying now:** frequency allocation with a quantum algorithm, because the present method is simpler and already covers every lattice; and a
built-in chat assistant, because `llms.txt`, the `.sqc` format and the question collection already let other assistants work with this project.

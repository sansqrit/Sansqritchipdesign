# Sansqrit Chip: implementation plan

Baseline: `Sansqrit_Quantum_Chip_Rust_Opus_Handoff.md` and the 88-requirement register (QCH-001 to QCH-088) in the
implementation package (the project's internal brief, not in this repository). This plan says what this build delivers, in what order, and what it deliberately leaves out.

## Goal

A person drags qubits, resonators, feedlines and pads onto a die, for any number of qubits. The tool turns that into
exact mask geometry, computes the physics from that geometry, checks it, and assembles a reviewable package for a foundry.

## Decisions

| # | Decision | Why |
|---|---|---|
| D1 | Planar superconducting transmons first | The brief's first technology; the best documented process family |
| D2 | Rust workspace, one binary, browser UI served on 127.0.0.1 | Nothing to install for the user; the Sansqrit design system is reused unchanged |
| D3 | Integer geometry, 1 nm database unit | No float drift between editor, checks and mask |
| D4 | Native quasi-static field solver (method of moments) | Capacitance comes from the drawn shapes, not from a lookup. Exact Green's function for thin metal on a deep substrate |
| D5 | Dark-field etch layer is the primary mask layer | Usual for CPW chips; keeps files small |
| D6 | GDSII reader and writer are our own, checked against KLayout and gdstk | `gds21` is a pre-release; the format subset is small |
| D7 | The bundled process is synthetic and can never be released | A public tool cannot grant itself foundry authorization |
| D8 | Full-wave EM (Palace, HFSS) stays external | A validated 3D solver is a project of its own; the UI labels what is quasi-static |

## Phases

| Phase | Scope | Exit evidence |
|---|---|---|
| 1 Core | Design schema, PDK, units, digests | Round trip, unknown major version rejected |
| 2 Physics | CPW, 2D and 3D field solver, transmon spectrum, readout, coupling, ZZ, loss, cryostat, yield, pulses | Tests against closed forms and published data |
| 3 Layout | Parametric cells, router, crossovers, airbridges, junctions, flux holes, GDSII | Independent readback |
| 4 Verification | DRC, LVS, ERC, frequency collisions | Seeded defects are caught; clean designs pass; KLayout agrees |
| 5 Release | Gates, manifest, layer map, junction table, bond map, wafer map, device profile | Synthetic process blocked; tampering detected |
| 6 UI | Drag and drop editor, live physics, cryostat, checks, fabrication wizard | Driven in a real browser |
| 7 Docs | README, physics notes, validation report | Every command in it was run |

## Second stage: every technology

| Phase | Scope | Exit evidence |
|---|---|---|
| 8 Parts | 18 more components: fluxonium, cat qubit, tunable coupler, spins, donors, tetron, ions, atoms, NV, photonics, RISC-V and pulse electronics; hybrid process | Every part wired on all pins without findings; KLayout agrees |
| 9 Emulator | Programs, lab measurements, temperature, controller, light, films, cooling, whole machine | QuTiP and scqubits agree; closed forms |
| 10 Examples | 31 chips with published figures and sources; `.sqc` format | All build, pass and round-trip |
| 11 Tutorials | 13 lessons with live checks | Every button and check driven in a real browser |
| 12 Documents | README, format, schema, component reference, files for AI assistants | Generated files compared by a test |

## Third stage: more versatile

Ideas taken from a [comparison with EDA-Q](COMPARISON_EDA-Q.md) and written anew.

| Phase | Scope | Exit evidence |
|---|---|---|
| 13 Shapes | Concentric transmon, finger capacitor, own shapes from GDSII files | Finite elements within 3.6 %; published finger capacitors within 12 % |
| 14 Flip chip | Facing ground, indium bumps, covered lines, third demonstration process | Finite elements within 3.6 %; KLayout finds no violation |
| 15 Tools around the design | Arrangement from a program, circuit view and SPICE netlist, export for Palace, Python package | Tests; driven in a real browser. Palace itself was not run |

Decision D9: control processors use RISC-V, because Arm designs need a licence. Decision D10: other technologies get compact models with named
sources, not device simulators.

## Not in this build

Full-wave EM, package modes, FEM thermal and stress, device simulation of semiconductors and optics, circuits on the facing chip of a flip-chip stack, OASIS, multi-user
hosting, measurement import. See the roadmap in the README.

## Sources used for numbers

| Topic | Source |
|---|---|
| CPW formulas, measured resonators | Göppl et al., arXiv:0807.4094 |
| Flip-chip gap | Kosen et al., arXiv:2112.02717 |
| Frequency collision bounds, junction spread | Hertzberg et al., arXiv:2009.00781, Table I |
| Refrigerator stages, line heat loads, attenuation | Krinner et al., arXiv:1806.07862, Tables 1 and 2 |
| Design rules, process stack | Qiao et al., arXiv:2604.11379, Tables I to III (including its comparison with the CMC white paper) |
| Measured qubit and resonator parameters, chi and g formulas | SQuADDS, arXiv:2312.13483 |
| Worked single-qubit example | Wong et al., arXiv:2611.40118 |

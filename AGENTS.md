# Guide for coding agents

Read [README.md](README.md) for the purpose and the commands. This file tells you how to work here.

## Commands

| Task | Command |
|---|---|
| Build | `cargo build --release -p chip-cli` |
| All tests | `cargo test --workspace --release` (several minutes; lattices are the slowest) |
| Python package | `python -m unittest discover python/tests` (needs a built program) |
| One crate | `cargo test --release -p chip-physics` |
| Run | `target/release/sansqrit-chip serve`, then http://127.0.0.1:8787. For people: `start.cmd`, `start.sh`, `start.command` |
| Run with UI from disk | `target/release/sansqrit-chip serve --ui ui` (reload the browser after an edit) |
| Renew generated documents | `sansqrit-chip library > docs/COMPONENTS.md`, `sansqrit-chip library --schema > docs/sqc.schema.json`, both in UTF-8; `python tools/examples_readme.py` for `examples/README.md` |

The files in `ui/`, `pdk/` and the icon in `assets/` are compiled into the program. Rebuild after changing them.

## Where things are

| Crate or file | Content |
|---|---|
| `crates/chip-core` | Design and process types, validation, digests; `sqc.rs` is the file format |
| `crates/chip-physics` | Models with SI inputs. `modal.rs`: technologies other than transmons. `field.rs`: capacitances, also under a facing chip. `emulate.rs`: noisy circuit simulation. `cryo.rs`: cooling |
| `crates/chip-layout` | `cells.rs`: component library and superconducting shapes. `shapes.rs`: curved parts and own drawings. `import.rs`: GDSII reader. `blocks.rs`: other shapes, media, operating limits. `route.rs`, `gds.rs`, `geom.rs` |
| `crates/chip-verify` | Rule and connection checks on finished polygons |
| `crates/chip-engine` | `analysis.rs`, `devices.rs`, `emulator.rs`, `cpu.rs` (RISC-V), `catalogue.rs` (examples), `templates.rs`, `arrange.rs` (chip for a program), `circuit.rs` (equivalent circuit, SPICE), `palace.rs` (finite-element export), `release.rs`, `store.rs` |
| `crates/chip-cli` | `server.rs`: HTTP. `main.rs`: command line. `tests/program.rs`: runs the real program |
| `python/` | Python package, standard library only; talks to the program |
| `ui/` | Plain JavaScript modules, no build step. `state.js` holds the open design; all changes go through `edit()` |

Dependencies point downwards only: core, then physics and layout, verify, engine, cli.

## Rules

- Units: SI in `chip-physics`; micrometres in designs; integer nanometres in polygons. Names carry the unit (`_hz`, `_um`, `_k`).
- Every number shown to a user needs a model or a source. Put the source into `docs/PHYSICS.md` or the catalogue entry. Do not invent figures.
- A design is the only source of truth. Never store derived data in it.
- Same input, same bytes: exports must stay reproducible. No timestamps, no unseeded random numbers.
- `synthetic` processes must never pass the submission gate.
- The server stays on 127.0.0.1 with its Host, Origin and header checks.
- Do not commit foundry process files, or anything in `projects/`.

## Add a component

1. `chip-core/src/lib.rs`: add the kind and its `modality`.
2. `chip-layout/src/cells.rs`: add an entry to `LIBRARY` with parameters, ranges and pins.
3. Draw it in `cells.rs` or `blocks.rs`; set what its pins carry and its operating limits in `blocks.rs`.
4. `chip-physics/src/modal.rs`: model with a test against a published value; connect it in `chip-engine/src/devices.rs`.
5. `ui/state.js`: icon, short name and qubit count if needed.
6. Renew the generated documents and run the tests. `blocks.rs` in `chip-engine/tests` connects every pin of every part and must find no errors.

## Add an example chip

Add an entry in `chip-engine/src/catalogue.rs` with published facts, a source for each, and an honest list of differences. The test
`chip-engine/tests/catalogue.rs` builds, checks and round-trips all of them. Then write the file with `sansqrit-chip examples ID --out examples` and renew `examples/README.md`.

## Write a design that passes the checks

1. Copy the closest example, or run `sansqrit-chip new chip.sqc --shape grid -n 9`.
2. Neighbouring transmons: about 1.1 mm apart, frequencies at least 50 MHz apart, between 4.5 and 5.5 GHz.
3. A readout chain is: qubit pin `ro` to resonator pin `q`; the resonator sits against a `feedline`; both feedline ends go to a `launchpad` or `bump`.
   In the program, *Add readout* does this for you.
4. Keep parts 200 um from the die edge and give wires room to turn (40 um radius).
5. Parts other than superconducting ones need `"technology": "hybrid"` and process `sansqrit-demo-hybrid`. Spins need a field of about 0.3 to 1.5 T.
6. For a facing chip set `options.flip_chip` and process `sansqrit-demo-flip`; keep bond pads outside `margin_um`.
7. For a given program, `sansqrit-chip arrange PROGRAM.qasm OUT.sqc` is a better start than a lattice.
8. Run `check --json`, fix each finding, then `analyze --json` and read `advice`.

Exit codes: 0 fine, 1 rule errors, 2 invalid input. Error messages name the part and the rule.

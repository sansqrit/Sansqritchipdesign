# The .sqc file format, version 1.0

A `.sqc` file holds one quantum chip design. It is a JSON document in UTF-8. The machine-readable definition is
[sqc.schema.json](sqc.schema.json); all parts and their parameters are in [COMPONENTS.md](COMPONENTS.md).

## Smallest useful file

Two coupled transmons. This file opens as it is. They have no readout yet, so the checks give warnings and an emulated measurement is
random; press *Add readout* in the Designer, or see `examples/two-qubits-by-hand.sqc` for the complete version.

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

## Top level

| Key | Required | Meaning |
|---|---|---|
| `format` | yes | Always `"sansqrit-chip"` |
| `sqc_version` | yes | `"1.0"`. Programs read every `1.x` |
| `design` | yes | The chip, see below |
| `process` | no | The complete process file. Exported files carry it, so they open on any computer. Leave it out to use a bundled process |
| `about` | no | Background for people: `summary`, `organization`, `year`, `modality`, `origin` (`reconstruction`, `concept` or empty), `published` (list of `what`, `value`, `source`), `differences` |
| `created_with` | no | Program and version |
| `design_sha256` | no | Checksum of the design. **Leave it out when you write or edit a file by hand**; a wrong one is refused |

Unknown keys are errors, so that a typing mistake cannot pass unnoticed.

## design

| Key | Meaning |
|---|---|
| `schema_version` | `"1.0.0"` |
| `project_id` | Letters, digits, `-` and `_`, 64 at most |
| `name` | Any text |
| `technology` | `"superconducting_transmon"` (superconducting parts only, 1 K at most) or `"hybrid"` (every part, 400 K at most) |
| `process` | `{ "id", "revision" }`. Bundled: `sansqrit-demo-al` for the first technology, `sansqrit-demo-hybrid` or `sansqrit-demo-flip` (indium bumps) for the second, all revision `"1"` |
| `operating` | `stage_temperature_k` in kelvin (not millikelvin), optional `magnetic_field_t` in tesla |
| `die` | `width`, `height` in micrometres, 1000 to 300000 |
| `options` | Optional: `ground_bridges`, `flux_holes`, `corner_marks` (true or false), `cpw_width`, `cpw_gap`, `bend_radius` in micrometres; `flip_chip` with `gap_um`, `margin_um`, `bump_pitch_um` for a grounded chip face down over this one |
| `components` | List of parts |
| `wires` | List of connections |
| `shapes` | Optional drawings for parts of kind `shape`, by name; see below |
| `system` | Optional plan of a machine made of many such chips: `physical_qubits`, `wiring` (`direct`, `multiplexed`, `cryo_cmos`), `gate_error`, `logical_error` |

### Component

`{ "id": "Q1", "kind": "xmon", "x": 1500, "y": 2500, "rot": 0, "params": { "f01_ghz": 5.0 } }`

- Lengths are micrometres. The origin is the lower left corner of the die, y points up. `x`, `y` is the centre of most parts.
- `rot` is 0, 90, 180 or 270 degrees, counterclockwise.
- `params` holds numbers only; switches are 0 or 1. A missing parameter has its default. Unknown parameters are errors.
- Qubits inside a part are called `ID` for a single qubit and `ID.1`, `ID.2` and so on for an array.

### Own shape

`{ "id": "S1", "kind": "shape", "shape": "S1", "x": 2500, "y": 2500 }` uses the drawing `design.shapes.S1`:

```json
{
  "source": "gap.gds, cell GAP, layer 7/0",
  "etch": [[[-150, -11], [150, -11], [150, 11], [-150, 11]]],
  "pins": [{ "p": "p1", "x": -150, "y": 0, "dir": 180 }]
}
```

- `etch` lists polygons where the base metal is removed, in micrometres around the middle of the part. Metal inside them is what they leave out.
- A pin sits where a line of the chip's width meets the edge of the drawing. `dir` points outwards: 0, 90, 180 or 270.
- `sansqrit-chip shape FILE.gds DESIGN.sqc OUT.sqc --layer N` writes both entries for you.

### Wire

`{ "id": "w1", "a": { "c": "Q1", "p": "e" }, "b": { "c": "Q2", "p": "w" } }`

- `c` is a component, `p` one of its pins. Each pin takes one wire.
- The route is found automatically. `path` can fix waypoints: `[[x, y], ...]` between the two pins.
- Both pins must carry the same thing. Electrical pins, light and ions do not mix.

## Reading and writing

| Task | How |
|---|---|
| Import, export | Projects page, or `GET /api/projects/ID/sqc` and `POST /api/import` |
| Check a file | `sansqrit-chip check FILE.sqc` |
| Bare design without the envelope | `sansqrit-chip convert FILE.sqc FILE.json`, and back |

Older design files (`.json`, starting with `schema_version`) still open. On import a chip gets a new name if one with the same `project_id` exists, and an installed
process is never replaced by a different one of the same name and revision.

## Compatibility

`shapes`, `flip_chip` and the kinds `concentric`, `capacitor` and `shape` were added in December 2026; earlier builds of this program refuse files that use them.
A new `1.x` version may add optional keys. A change that breaks old readers raises the first number, and this program refuses versions it does not know.

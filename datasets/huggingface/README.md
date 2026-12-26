---
license: apache-2.0
language:
  - en
pretty_name: Sansqrit Chip designs
tags:
  - quantum-computing
  - chip-design
  - superconducting-qubits
  - spin-qubits
  - photonics
  - hardware
size_categories:
  - n<1K
viewer: false
---

# Sansqrit Chip: quantum chip designs and reference

Quantum chip designs as `.sqc` files (JSON), with the definition of the format, a reference of all parts, and the physics behind the
predictions. The files come from the open-source program [Sansqrit Chip](https://github.com/sansqrit/Sansqritchipdesign), which opens,
checks, emulates and exports them.

> **Disclaimer.** These are not the exact chips. Every design named after a company or laboratory is an estimate, rebuilt from public
> papers, announcements and documentation. The real mask files are not public. Shapes, sizes, wiring, frequencies and the process are this
> project's own. The companies and laboratories have not reviewed, supplied or endorsed anything here, and their names belong to them.
> The bundled processes are demonstrations, so no file here is approved for fabrication.

## Contents

| Path | Content |
|---|---|
| `examples/*.sqc` | 35 designs: 27 estimates of real chips, 4 concepts, 4 small designs of this project |
| `examples/README.md` | Sources of each design and how it differs from the real chip |
| `docs/SQC_FORMAT.md` | The file format explained, with a minimal file |
| `docs/sqc.schema.json` | JSON Schema with all kinds of parts and parameter ranges |
| `docs/COMPONENTS.md` | Every part: parameters, ranges, pins, operating limits |
| `docs/PHYSICS.md` | Models and their sources |

This is reference material: documents and designs, not question-and-answer pairs, and without training and validation splits.

## Read a design

```python
import json
from huggingface_hub import hf_hub_download

path = hf_hub_download("sansqrit/sansqrit-chip-design", "examples/ibm-canary-5.sqc", repo_type="dataset")
chip = json.load(open(path, encoding="utf-8"))

print(chip["about"]["summary"])
for part in chip["design"]["components"]:
    print(part["id"], part["kind"], part["x"], part["y"], part["params"])
```

`design` holds the chip: lengths in micrometres, temperature in kelvin, y pointing up. `process` holds the demonstration process, and
`about` the published facts, their sources and the differences. The four small designs have no `about`.

## Limits

- No chip in this dataset has been made or measured with this tool.
- In the designs of large IBM, Google and USTC chips, tunable couplers are replaced by fixed lines.
- Parts other than transmons, resonators and lines use compact planning models.
- The physics behind the Majorana design is disputed.

License: Apache-2.0.

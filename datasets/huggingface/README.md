---
license: apache-2.0
language:
  - en
pretty_name: Sansqrit Chip designs
task_categories:
  - question-answering
  - text-generation
tags:
  - quantum-computing
  - chip-design
  - superconducting-qubits
  - spin-qubits
  - photonics
  - hardware
size_categories:
  - n<1K
configs:
  - config_name: qa
    data_files: qa.jsonl
---

# Sansqrit Chip: questions, designs and reference

135 questions and answers about quantum chip design, and quantum chip designs as `.sqc` files (JSON), with the definition of the format, a reference of all parts, and the physics behind the
predictions. The files come from the open-source program [Sansqrit Chip](https://github.com/sansqrit/Sansqritchipdesign), which opens,
checks, emulates and exports them.

> **Disclaimer.** These are not the exact chips. Every design named after a company or laboratory is an estimate, rebuilt from public
> papers, announcements and documentation. The real mask files are not public. Shapes, sizes, wiring, frequencies and the process are this
> project's own. The companies and laboratories have not reviewed, supplied or endorsed anything here, and their names belong to them.
> The bundled processes are demonstrations, so no file here is approved for fabrication.

## Contents

| Path | Content |
|---|---|
| `qa.jsonl` | 135 questions and answers in 13 topics: `topic`, `question`, `answer`, `source` |
| `docs/QUESTIONS.md` | The same, to read |
| `examples/*.sqc` | 35 designs: 27 estimates of real chips, 4 concepts, 4 small designs of this project |
| `examples/README.md` | Sources of each design and how it differs from the real chip |
| `docs/SQC_FORMAT.md` | The file format explained, with a minimal file |
| `docs/sqc.schema.json` | JSON Schema with all kinds of parts and parameter ranges |
| `docs/COMPONENTS.md` | Every part: parameters, ranges, pins, operating limits |
| `docs/PHYSICS.md` | Models and their sources |

The questions were written by an AI assistant from the documents of this project and the publications they cite, not by a chip designer, and
no expert has reviewed them. Each names its source. The two complete designs in the answers pass the checks of the program. All rows are
in one split, `train`; there is no separate test set.

## Load the questions

```python
from datasets import load_dataset

qa = load_dataset("sansqrit/sansqrit-chip-design", "qa", split="train")
print(qa[0]["question"], qa[0]["answer"], sep="\n")
```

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

- Answers simplify. Figures described as predictions or assumptions of the program are not measurements.
- No chip in this dataset has been made or measured with this tool.
- In the designs of large IBM, Google and USTC chips, tunable couplers are replaced by fixed lines.
- Parts other than transmons, resonators and lines use compact planning models.
- The physics behind the Majorana design is disputed.

License: Apache-2.0.

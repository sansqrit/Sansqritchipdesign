# Example designs

> **Disclaimer.** These are not the exact chips. Every design named after a company or laboratory is an estimate, rebuilt from public
> papers, announcements and documentation. The real mask files are not public. Qubit counts, arrangement and method follow the sources
> listed below. Shapes, sizes, wiring, frequencies and the process are this project's own, and every predicted figure describes the
> design in the file, not the real device. The companies and laboratories have not reviewed, supplied or endorsed anything here, and
> their names belong to them. Do not use these files to judge a real product. The bundled processes are demonstrations, so no file here is
> approved for fabrication.

## Use them

In the program, choose **Examples**, click a chip and press *Open a copy*. Or import a file on the **Projects** page. On the command line:

```powershell
.\target\release\sansqrit-chip.exe check examples/ibm-canary-5.sqc
```

```powershell
.\target\release\sansqrit-chip.exe emulate examples/ibm-canary-5.sqc bell
```

On Linux and macOS the program is `./target/release/sansqrit-chip`. The format is explained in [SQC_FORMAT.md](../docs/SQC_FORMAT.md).

## Estimates of real chips

Rebuilt from publications.

| File | Based on | By | Year | Technology |
|---|---|---|---|---|
| [aws-ocelot.sqc](aws-ocelot.sqc) | [AWS Ocelot](#aws-ocelot) | Amazon Web Services | 2025 | Superconducting |
| [fluxonium-pair.sqc](fluxonium-pair.sqc) | [Fluxonium-transmon-fluxonium](#fluxonium-pair) | MIT | 2023 | Superconducting |
| [google-sycamore-54.sqc](google-sycamore-54.sqc) | [Google Sycamore](#google-sycamore-54) | Google | 2019 | Superconducting |
| [google-willow-105.sqc](google-willow-105.sqc) | [Google Willow](#google-willow-105) | Google | 2024 | Superconducting |
| [ibm-canary-5.sqc](ibm-canary-5.sqc) | [IBM 5-qubit chip](#ibm-canary-5) | IBM | 2016 | Superconducting |
| [ibm-eagle-127.sqc](ibm-eagle-127.sqc) | [IBM Eagle](#ibm-eagle-127) | IBM | 2021 | Superconducting |
| [ibm-falcon-27.sqc](ibm-falcon-27.sqc) | [IBM Falcon](#ibm-falcon-27) | IBM | 2019 | Superconducting |
| [ibm-heron-156.sqc](ibm-heron-156.sqc) | [IBM Heron](#ibm-heron-156) | IBM | 2024 | Superconducting |
| [ibm-nighthawk-120.sqc](ibm-nighthawk-120.sqc) | [IBM Nighthawk](#ibm-nighthawk-120) | IBM | 2025 | Superconducting |
| [iqm-garnet-20.sqc](iqm-garnet-20.sqc) | [IQM Garnet](#iqm-garnet-20) | IQM, Finland | 2024 | Superconducting |
| [ten-qubits.sqc](ten-qubits.sqc) | [10-qubit processor](#ten-qubits) | USTC and Zhejiang University, China | 2017 | Superconducting |
| [zuchongzhi-3.sqc](zuchongzhi-3.sqc) | [Zuchongzhi 3.0](#zuchongzhi-3) | USTC, China | 2024 | Superconducting |
| [donor-pair.sqc](donor-pair.sqc) | [Phosphorus donor processor](#donor-pair) | UNSW, Australia | 2022 | Spins |
| [germanium-four.sqc](germanium-four.sqc) | [Four-qubit germanium processor](#germanium-four) | QuTech, Netherlands | 2021 | Spins |
| [intel-tunnel-falls.sqc](intel-tunnel-falls.sqc) | [Intel Tunnel Falls](#intel-tunnel-falls) | Intel | 2023 | Spins |
| [qutech-six-spin.sqc](qutech-six-spin.sqc) | [Six-qubit silicon processor](#qutech-six-spin) | QuTech, Netherlands | 2022 | Spins |
| [spin-resonator-link.sqc](spin-resonator-link.sqc) | [Spins linked by a resonator](#spin-resonator-link) | QuTech, Netherlands | 2023 | Spins |
| [microsoft-majorana-1.sqc](microsoft-majorana-1.sqc) | [Microsoft Majorana 1](#microsoft-majorana-1) | Microsoft | 2025 | Topological |
| [quantinuum-h2.sqc](quantinuum-h2.sqc) | [Quantinuum H2](#quantinuum-h2) | Quantinuum | 2023 | Trapped ions |
| [quantinuum-helios.sqc](quantinuum-helios.sqc) | [Quantinuum Helios](#quantinuum-helios) | Quantinuum | 2025 | Trapped ions |
| [caltech-6100.sqc](caltech-6100.sqc) | [6100-atom array](#caltech-6100) | Caltech | 2024 | Neutral atoms |
| [quera-aquila.sqc](quera-aquila.sqc) | [QuEra Aquila](#quera-aquila) | QuEra | 2022 | Neutral atoms |
| [diamond-register.sqc](diamond-register.sqc) | [10-qubit diamond register](#diamond-register) | QuTech, Netherlands | 2019 | Diamond |
| [microwave-optical-link.sqc](microwave-optical-link.sqc) | [Qubit-to-light converter](#microwave-optical-link) | Caltech | 2020 | Light |
| [psiquantum-omega.sqc](psiquantum-omega.sqc) | [PsiQuantum Omega](#psiquantum-omega) | PsiQuantum | 2025 | Light |
| [quandela-ascella.sqc](quandela-ascella.sqc) | [Quandela Ascella](#quandela-ascella) | Quandela, France | 2023 | Light |
| [quantum-led.sqc](quantum-led.sqc) | [Entangled-light LED](#quantum-led) | Toshiba and Cambridge, UK | 2018 | Light |

## Concepts

Ideas of this project. No such chip exists.

| File | Based on | By | Year | Technology |
|---|---|---|---|---|
| [hundred-thousand.sqc](hundred-thousand.sqc) | [100,000-qubit system](#hundred-thousand) | Concept | 2033 | Superconducting |
| [tunable-coupler-pair.sqc](tunable-coupler-pair.sqc) | [Tunable coupler pair](#tunable-coupler-pair) | Concept after Google, IBM and others | 2018 | Superconducting |
| [hot-spins.sqc](hot-spins.sqc) | [Hot silicon qubits](#hot-spins) | Concept after UNSW and QuTech | 2020 | Spins |
| [riscv-hybrid-module.sqc](riscv-hybrid-module.sqc) | [RISC-V hybrid module](#riscv-hybrid-module) | Concept | 2025 | Hybrid |

## Small designs of this project

Not based on any chip.

| File | Name | Parts |
|---|---|---|
| [chain-5.sqc](chain-5.sqc) | Five-qubit chain | 18 |
| [grid-9-tunable.sqc](grid-9-tunable.sqc) | Tunable 3 x 3 grid | 45 |
| [heavy-hex-23.sqc](heavy-hex-23.sqc) | Heavy hexagon, 23 qubits | 84 |
| [two-qubits-by-hand.sqc](two-qubits-by-hand.sqc) | My quantum chip | 10 |

## Sources and differences

### aws-ocelot

**AWS Ocelot**, Amazon Web Services, 2025. Five cat qubits store data and four transmons check them. Bit flips are suppressed inside each cat, so a simple line of qubits corrects the rest.

In the file: parts: 54, connections: 44, die 13 x 4 mm, 0.015 K.

| Published | Value | Source |
|---|---|---|
| Qubits | 5 cat data qubits, 4 ancilla transmons | [eurekalert.org](https://www.eurekalert.org/news-releases/1075254) |
| Bit-flip time | about 1 s | [eurekalert.org](https://www.eurekalert.org/news-releases/1075254) |
| Logical error per cycle | 1.72 % at distance 3, 1.65 % at distance 5 | [eurekalert.org](https://www.eurekalert.org/news-releases/1075254) |

What differs here:

- Qubit shapes, wiring, readout and process are this program's own. The original mask data is not public.
- The original stacks two chips and has separate buffer circuits; here each cat is one block with its measured lifetime as input.

### caltech-6100

**6100-atom array**, Caltech, 2024. The largest array of coherent atoms so far.

In the file: parts: 1, connections: 0, die 5 x 5 mm, 295 K, field 0.0008 T.

| Published | Value | Source |
|---|---|---|
| Atoms | more than 6100 in about 12000 sites | [arxiv.org](https://arxiv.org/abs/2403.12021) |
| Coherence time | 12.6 s | [arxiv.org](https://arxiv.org/abs/2403.12021) |

What differs here:

- A square of 78 by 78 occupied sites. The model uses rubidium values; the experiment used caesium.

### diamond-register

**10-qubit diamond register**, QuTech, Netherlands, 2019. One electron spin of a diamond defect controls nine nuclear spins around it.

In the file: parts: 3, connections: 2, die 3 x 3 mm, 3.7 K, field 0.04 T.

| Published | Value | Source |
|---|---|---|
| Qubits | 10: one electron and nine nuclei | [arxiv.org](https://arxiv.org/abs/1905.02094) |
| Single-qubit coherence | up to 63 s | [arxiv.org](https://arxiv.org/abs/1905.02094) |

What differs here:

- Qubit shapes, wiring, readout and process are this program's own. The original mask data is not public.
- The original collects light with a lens in the diamond, not with a waveguide.

### donor-pair

**Phosphorus donor processor**, UNSW, Australia, 2022. Two phosphorus nuclei implanted in silicon that share one electron.

In the file: parts: 6, connections: 4, die 4 x 3.5 mm, 0.05 K, field 1.33 T.

| Published | Value | Source |
|---|---|---|
| Fidelities | 99.95 % one-qubit, 99.37 % two-qubit, 98.95 % preparation and measurement | [arxiv.org](https://arxiv.org/abs/2106.03082) |

What differs here:

- Qubit shapes, wiring, readout and process are this program's own. The original mask data is not public.

### fluxonium-pair

**Fluxonium-transmon-fluxonium**, MIT, 2023. Two fluxonium qubits with a transmon between them as coupler.

In the file: parts: 14, connections: 11, die 5.5 x 4 mm, 0.015 K.

| Published | Value | Source |
|---|---|---|
| CZ gate fidelity | 99.922 % | [arxiv.org](https://arxiv.org/abs/2304.06087) |

What differs here:

- Qubit shapes, wiring, readout and process are this program's own. The original mask data is not public.
- The transmon is fixed in frequency and wired through bus lines.

### germanium-four

**Four-qubit germanium processor**, QuTech, Netherlands, 2021. Four hole spins in germanium. No magnet is needed because the holes respond to electric signals directly.

In the file: parts: 6, connections: 4, die 4 x 3.5 mm, 0.02 K, field 0.65 T.

| Published | Value | Source |
|---|---|---|
| Qubits | 2 by 2 hole spins, four-qubit GHZ state | [arxiv.org](https://arxiv.org/abs/2009.04268) |

What differs here:

- Qubit shapes, wiring, readout and process are this program's own. The original mask data is not public.
- Drawn as a row; the original is a square. The model is for electrons in silicon: the magnet gradient stands in for the spin-orbit drive.

### google-sycamore-54

**Google Sycamore**, Google, 2019. The diamond-shaped 54-qubit chip of the 2019 quantum supremacy experiment, of which 53 qubits worked.

In the file: parts: 252, connections: 274, die 11.45 x 17.4 mm, 0.015 K.

| Published | Value | Source |
|---|---|---|
| Qubits | 54, of which 53 used; 86 couplers | [nature.com](https://www.nature.com/articles/s41586-019-1666-5) |

What differs here:

- Qubit shapes, wiring, readout and process are this program's own. The original mask data is not public.
- The tunable couplers between qubits are replaced by fixed bus lines. The example "Tunable coupler pair" shows a real coupler.

### google-willow-105

**Google Willow**, Google, 2024. 105 qubits. The first chip on which a larger error-correcting code made fewer mistakes than a smaller one.

In the file: parts: 462, connections: 531, die 16.45 x 12.42 mm, 0.015 K.

| Published | Value | Source |
|---|---|---|
| Qubits | 105, 3.47 neighbours on average | [quantumai.google](https://quantumai.google/static/site-assets/downloads/willow-spec-sheet.pdf) |
| T1 | 68 us (error correction chip), 98 us (random circuit chip) | [quantumai.google](https://quantumai.google/static/site-assets/downloads/willow-spec-sheet.pdf) |
| Single-qubit gate error | 0.035 % | [quantumai.google](https://quantumai.google/static/site-assets/downloads/willow-spec-sheet.pdf) |
| CZ gate error | 0.33 % | [quantumai.google](https://quantumai.google/static/site-assets/downloads/willow-spec-sheet.pdf) |
| Measurement error | 0.77 % | [quantumai.google](https://quantumai.google/static/site-assets/downloads/willow-spec-sheet.pdf) |
| Error suppression per code step | 2.14 | [quantumai.google](https://quantumai.google/static/site-assets/downloads/willow-spec-sheet.pdf) |
| Correction cycle | 1.1 us | [quantumai.google](https://quantumai.google/static/site-assets/downloads/willow-spec-sheet.pdf) |

What differs here:

- Qubit shapes, wiring, readout and process are this program's own. The original mask data is not public.
- The tunable couplers between qubits are replaced by fixed bus lines. The example "Tunable coupler pair" shows a real coupler.
- Drawn as 7 rows of 15 (188 couplings). The real outline is a diamond with about 182.

### ibm-canary-5

**IBM 5-qubit chip**, IBM, 2016. The first kind of quantum chip offered over the cloud: one qubit in the centre, coupled to four neighbours. A good first chip to take apart.

In the file: parts: 24, connections: 20, die 4.45 x 5.78 mm, 0.015 K.

| Published | Value | Source |
|---|---|---|
| Processor family | Canary, 5 to 16 qubits | [quantum.cloud.ibm.com](https://quantum.cloud.ibm.com/docs/en/guides/retired-qpus) |

What differs here:

- Qubit shapes, wiring, readout and process are this program's own. The original mask data is not public.
- Fixed-frequency qubits in a plus-shaped layout.

### ibm-eagle-127

**IBM Eagle**, IBM, 2021. The first gate-based processor above 100 qubits. Seven rows of qubits, joined by single qubits.

In the file: parts: 441, connections: 438, die 16.45 x 22.38 mm, 0.015 K.

| Published | Value | Source |
|---|---|---|
| Qubits | 127, heavy-hex | [quantum.cloud.ibm.com](https://quantum.cloud.ibm.com/docs/en/guides/retired-qpus) |

What differs here:

- Qubit shapes, wiring, readout and process are this program's own. The original mask data is not public.
- IBM routes the control wiring on several stacked layers; here every line ends in a bump.

### ibm-falcon-27

**IBM Falcon**, IBM, 2019. 27 fixed-frequency qubits on two heavy hexagons. Few neighbours per qubit keep frequency collisions rare.

In the file: parts: 102, connections: 96, die 10.45 x 9.1 mm, 0.015 K.

| Published | Value | Source |
|---|---|---|
| Qubits | 27, heavy-hex | [quantum.cloud.ibm.com](https://quantum.cloud.ibm.com/docs/en/guides/retired-qpus) |

What differs here:

- Qubit shapes, wiring, readout and process are this program's own. The original mask data is not public.

### ibm-heron-156

**IBM Heron**, IBM, 2024. 156 qubits on a heavy-hex lattice with 176 couplings and tunable couplers.

In the file: parts: 693, connections: 690, die 17.45 x 25.7 mm, 0.015 K.

| Published | Value | Source |
|---|---|---|
| Qubits | 156, heavy-hex | [quantum.cloud.ibm.com](https://quantum.cloud.ibm.com/docs/en/guides/processor-types) |
| Couplers | 176 | [newsroom.ibm.com](https://newsroom.ibm.com/2025-11-12-ibm-delivers-new-quantum-processors,-software,-and-algorithm-breakthroughs-on-path-to-advantage-and-fault-tolerance) |

What differs here:

- Qubit shapes, wiring, readout and process are this program's own. The original mask data is not public.
- The tunable couplers between qubits are replaced by fixed bus lines. The example "Tunable coupler pair" shows a real coupler.
- Qubits are flux-tunable here so that gates can be switched without couplers.

### ibm-nighthawk-120

**IBM Nighthawk**, IBM, 2025. 120 qubits on a square lattice, 10 by 12, with 218 couplings.

In the file: parts: 540, connections: 618, die 13.45 x 17.4 mm, 0.015 K.

| Published | Value | Source |
|---|---|---|
| Qubits | 120, square lattice | [quantum.cloud.ibm.com](https://quantum.cloud.ibm.com/docs/en/guides/processor-types) |
| Couplers | 218 | [newsroom.ibm.com](https://newsroom.ibm.com/2025-11-12-ibm-delivers-new-quantum-processors,-software,-and-algorithm-breakthroughs-on-path-to-advantage-and-fault-tolerance) |

What differs here:

- Qubit shapes, wiring, readout and process are this program's own. The original mask data is not public.
- The tunable couplers between qubits are replaced by fixed bus lines. The example "Tunable coupler pair" shows a real coupler.

### intel-tunnel-falls

**Intel Tunnel Falls**, Intel, 2023. Twelve quantum dots in a row, made in an industrial 300 mm transistor line.

In the file: parts: 6, connections: 4, die 4 x 3.5 mm, 0.02 K, field 0.4 T.

| Published | Value | Source |
|---|---|---|
| Dots | 12, made on 300 mm wafers with EUV | [arxiv.org](https://arxiv.org/abs/2410.16583) |

What differs here:

- Qubit shapes, wiring, readout and process are this program's own. The original mask data is not public.
- One charge sensor instead of four.

### iqm-garnet-20

**IQM Garnet**, IQM, Finland, 2024. 20 tunable qubits on a square lattice with tunable couplers.

In the file: parts: 92, connections: 99, die 6.45 x 7.44 mm, 0.015 K.

| Published | Value | Source |
|---|---|---|
| Qubits | 20, square lattice | [arxiv.org](https://arxiv.org/abs/2408.12433) |
| Median two-qubit fidelity | 99.5 % | [arxiv.org](https://arxiv.org/abs/2408.12433) |

What differs here:

- Qubit shapes, wiring, readout and process are this program's own. The original mask data is not public.
- The tunable couplers between qubits are replaced by fixed bus lines. The example "Tunable coupler pair" shows a real coupler.
- Drawn as a 4 by 5 rectangle; the real outline is a diamond.

### microsoft-majorana-1

**Microsoft Majorana 1**, Microsoft, 2025. Eight tetrons: pairs of superconducting wires meant to hold Majorana states, with a plan for a million qubits. The physics is disputed and no working topological qubit has been shown.

In the file: parts: 40, connections: 30, die 9 x 6.5 mm, 0.05 K, field 2 T.

| Published | Value | Source |
|---|---|---|
| Topological gap | 20 to 60 ueV | [arxiv.org](https://arxiv.org/abs/2207.02472) |
| Parity readout | 1 % error, signal up to 1 fF | [arxiv.org](https://arxiv.org/abs/2401.09549) |
| Lifetimes of a tetron | 14.5 us and 12.4 ms | [arxiv.org](https://arxiv.org/abs/2507.08795) |

What differs here:

- Qubit shapes, wiring, readout and process are this program's own. The original mask data is not public.
- Eight tetrons in two rows. The numbers assume that the topological model holds.

### microwave-optical-link

**Qubit-to-light converter**, Caltech, 2020. A transmon whose excitation is turned into a photon in an optical fibre, through a vibrating beam.

In the file: parts: 8, connections: 6, die 4 x 4 mm, 0.015 K.

| Published | Value | Source |
|---|---|---|
| Conversion from a transmon | shown with single excitations | [arxiv.org](https://arxiv.org/abs/2004.04838) |

What differs here:

- Qubit shapes, wiring, readout and process are this program's own. The original mask data is not public.

### psiquantum-omega

**PsiQuantum Omega**, PsiQuantum, 2025. Photon pair sources, interferometers and nanowire detectors made in a commercial silicon line, cooled to about 2 to 4 K.

In the file: parts: 20, connections: 20, die 5.5 x 4 mm, 2.5 K.

| Published | Value | Source |
|---|---|---|
| Preparation and measurement | 99.98 % | [psiquantum.com](https://www.psiquantum.com/technology) |
| Two-qubit fusion fidelity | above 99 % | [psiquantum.com](https://www.psiquantum.com/technology) |
| Temperature | 2 to 4 K | [psiquantum.com](https://www.psiquantum.com/technology) |

What differs here:

- Qubit shapes, wiring, readout and process are this program's own. The original mask data is not public.
- The original shifts phases with barium titanate, which the demonstration process does not have. The model assumes such a film; the mask shows ordinary electrodes.

### quandela-ascella

**Quandela Ascella**, Quandela, France, 2023. Single photons from quantum dots pass through a mesh of interferometers into superconducting detectors.

In the file: parts: 24, connections: 30, die 6 x 4.5 mm, 4 K.

| Published | Value | Source |
|---|---|---|
| Gate fidelities | 99.6 % one-qubit, 93.8 % two-qubit, 86 % three-qubit | [arxiv.org](https://arxiv.org/abs/2306.00874) |
| Largest run | 6 photons | [arxiv.org](https://arxiv.org/abs/2306.00874) |

What differs here:

- Qubit shapes, wiring, readout and process are this program's own. The original mask data is not public.
- The original uses one source, a photon router and separate detectors. Here three sources and all detectors share the chip, and neighbouring rows are not mixed.

### quantinuum-h2

**Quantinuum H2**, Quantinuum, 2023. 32 ytterbium ions that are carried between zones, so that any two can meet.

In the file: parts: 8, connections: 7, die 6 x 3 mm, 12.6 K, field 0.0004 T.

| Published | Value | Source |
|---|---|---|
| Qubits | 32 in a racetrack trap | [arxiv.org](https://arxiv.org/abs/2305.03828) |
| Two-qubit error | 0.184 % | [arxiv.org](https://arxiv.org/abs/2305.03828) |
| Single-qubit error | 0.0025 % | [arxiv.org](https://arxiv.org/abs/2305.03828) |

What differs here:

- Qubit shapes, wiring, readout and process are this program's own. The original mask data is not public.
- A straight row of four trap sections instead of a closed ring. Real chips have several metal layers to feed the inner electrodes.

### quantinuum-helios

**Quantinuum Helios**, Quantinuum, 2025. 98 barium ions, stored in a ring and brought through a junction to eight gate zones.

In the file: parts: 14, connections: 13, die 9.6 x 3 mm, 40 K, field 0.0004 T.

| Published | Value | Source |
|---|---|---|
| Qubits | 98 barium-137 ions | [arxiv.org](https://arxiv.org/abs/2511.05465) |
| Two-qubit error | 0.079 % | [arxiv.org](https://arxiv.org/abs/2511.05465) |
| Preparation and measurement error | 0.048 % | [arxiv.org](https://arxiv.org/abs/2511.05465) |

What differs here:

- Qubit shapes, wiring, readout and process are this program's own. The original mask data is not public.
- A straight row of seven sections; ring and junction are not drawn.

### quantum-led

**Entangled-light LED**, Toshiba and Cambridge, UK, 2018. A light-emitting diode whose quantum dot sends out pairs of entangled photons at a telecom wavelength.

In the file: parts: 3, connections: 2, die 3 x 3 mm, 20 K.

| Published | Value | Source |
|---|---|---|
| Entanglement fidelity | 87 % | [pmc.ncbi.nlm.nih.gov](https://pmc.ncbi.nlm.nih.gov/articles/PMC5830408) |
| g2(0) | 0.11 | [pmc.ncbi.nlm.nih.gov](https://pmc.ncbi.nlm.nih.gov/articles/PMC5830408) |
| Highest temperature | 93 K | [pmc.ncbi.nlm.nih.gov](https://pmc.ncbi.nlm.nih.gov/articles/PMC5830408) |

What differs here:

- Qubit shapes, wiring, readout and process are this program's own. The original mask data is not public.
- The splitting of 0.3 µeV is chosen so that the model gives the published fidelity; dots vary widely.

### quera-aquila

**QuEra Aquila**, QuEra, 2022. 256 rubidium atoms held by laser beams. The atoms can be placed in any pattern.

In the file: parts: 1, connections: 0, die 5 x 5 mm, 295 K, field 0.0008 T.

| Published | Value | Source |
|---|---|---|
| Atoms | 256, at least 4 um apart | [arxiv.org](https://arxiv.org/abs/2306.11727) |
| Rabi frequency | 2.5 MHz | [arxiv.org](https://arxiv.org/abs/2306.11727) |
| C6 / h | 862.69 GHz um^6 | [arxiv.org](https://arxiv.org/abs/2306.11727) |

What differs here:

- The atoms need lasers, optics and a vacuum cell. The chip here is only a window with a matching trap pattern.

### qutech-six-spin

**Six-qubit silicon processor**, QuTech, Netherlands, 2022. Six electron spins in silicon with a micromagnet for electrical control.

In the file: parts: 6, connections: 4, die 4 x 3.5 mm, 0.02 K, field 0.4 T.

| Published | Value | Source |
|---|---|---|
| Qubits | 6 in Si/SiGe | [arxiv.org](https://arxiv.org/abs/2202.09252) |

What differs here:

- Qubit shapes, wiring, readout and process are this program's own. The original mask data is not public.

### spin-resonator-link

**Spins linked by a resonator**, QuTech, Netherlands, 2023. Two silicon spin modules that talk through a superconducting line: a hybrid of two technologies.

In the file: parts: 12, connections: 9, die 5 x 3.5 mm, 0.02 K, field 0.3 T.

| Published | Value | Source |
|---|---|---|
| Distance | 250 um | [arxiv.org](https://arxiv.org/abs/2310.16805) |
| Entangling time | about 10 ns | [arxiv.org](https://arxiv.org/abs/2310.16805) |

What differs here:

- Qubit shapes, wiring, readout and process are this program's own. The original mask data is not public.
- The modules sit 1.4 mm apart here.

### ten-qubits

**10-qubit processor**, USTC and Zhejiang University, China, 2017. Ten tunable qubits, as in the 2017 record for entangled superconducting qubits. Small enough to understand every wire.

In the file: parts: 46, connections: 43, die 11.45 x 3 mm, 0.015 K.

| Published | Value | Source |
|---|---|---|
| Qubits | 10 around a bus resonator | [arxiv.org](https://arxiv.org/abs/1703.10302) |
| Ten-qubit GHZ fidelity | 0.668 | [arxiv.org](https://arxiv.org/abs/1703.10302) |

What differs here:

- Qubit shapes, wiring, readout and process are this program's own. The original mask data is not public.
- The real chip couples all ten qubits through one central resonator. Here each qubit couples to its neighbours in a row.

### zuchongzhi-3

**Zuchongzhi 3.0**, USTC, China, 2024. 105 qubits in 15 rows and 7 columns with 182 couplers, used for random circuit sampling.

In the file: parts: 462, connections: 531, die 16.45 x 12.42 mm, 0.015 K.

| Published | Value | Source |
|---|---|---|
| Qubits | 105, 182 couplers | [arxiv.org](https://arxiv.org/abs/2412.11924) |
| T1 / T2 | 72 us / 58 us | [arxiv.org](https://arxiv.org/abs/2412.11924) |
| Fidelities | 99.90 % single-qubit, 99.62 % two-qubit, 99.18 % readout | [arxiv.org](https://arxiv.org/abs/2412.11924) |

What differs here:

- Qubit shapes, wiring, readout and process are this program's own. The original mask data is not public.
- The tunable couplers between qubits are replaced by fixed bus lines. The example "Tunable coupler pair" shows a real coupler.
- Drawn as an upright grid with 188 couplings; the real grid is turned by 45 degrees.

### hot-spins

**Hot silicon qubits**, Concept after UNSW and QuTech, 2020. Two spins at 1.1 K, where a simple helium refrigerator removes a thousand times more heat than at 20 mK.

In the file: parts: 6, connections: 4, die 4 x 3.5 mm, 1.1 K, field 0.7 T.

| Builds on | Value | Source |
|---|---|---|
| Operation above 1 K | Yang et al. 2020 | [arxiv.org](https://arxiv.org/abs/1902.09126) |

### hundred-thousand

**100,000-qubit system**, Concept, 2033. One 120-qubit tile and the plan for the 834 chips around it: wiring, heat, refrigerators, error correction and logical qubits.

In the file: parts: 540, connections: 618, die 13.45 x 17.4 mm, 0.015 K.

| Builds on | Value | Source |
|---|---|---|
| Goal of 100,000 qubits by 2033 | IBM with the Universities of Tokyo and Chicago | [newsroom.ibm.com](https://newsroom.ibm.com/2023-05-21-IBM-Launches-100-Million-Partnership-with-Global-Universities-to-Develop-Novel-Technologies-Towards-a-100,000-Qubit-Quantum-Centric-Supercomputer) |

What differs here:

- No such machine exists. The links between chips are not modelled.

### riscv-hybrid-module

**RISC-V hybrid module**, Concept, 2025. Everything in one package at 1.1 K: eight silicon spins, a RISC-V processor, pulse driver and digitizer, and a light link to the next module.

In the file: parts: 15, connections: 14, die 11 x 8.5 mm, 1.1 K, field 0.5 T.

| Builds on | Value | Source |
|---|---|---|
| First RISC-V processor at 4.2 K | 40 nm logic cells that run up to 740 MHz | [repository.tudelft.nl](https://repository.tudelft.nl/record/uuid:850b5202-cc33-4008-8996-b5f93a522381) |
| Cryogenic driver | below 2 mW per qubit | [spectrum.ieee.org](https://spectrum.ieee.org/google-team-builds-circuit-to-solve-one-of-quantum-computings-biggest-problems) |

What differs here:

- No published device combines all of these parts.

### tunable-coupler-pair

**Tunable coupler pair**, Concept after Google, IBM and others, 2018. Two qubits, a tunable coupler between them and a direct wire. At one coupler setting both paths cancel and the qubits no longer feel each other.

In the file: parts: 16, connections: 14, die 5 x 4 mm, 0.015 K.

| Builds on | Value | Source |
|---|---|---|
| Coupling scheme | Yan et al. 2018 | [arxiv.org](https://arxiv.org/abs/1803.09813) |

This page is written by `python tools/examples_readme.py`.

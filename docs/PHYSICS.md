# Physics

How each number is computed, and from which source. Sections 1 to 9: superconducting circuits from their shape. From section 10: other
technologies, emulator and cooling. SI units unless stated. Code: `crates/chip-physics`, combined into a chip
analysis in `crates/chip-engine/src/analysis.rs`. How well it works: [VALIDATION.md](VALIDATION.md).

## 1. From drawn shape to capacitance (`field.rs`)

Charge on the boundary between vacuum and a dielectric half-space makes, on that plane, the potential
`q / (4 pi eps r)` with `eps = eps0 (1 + er) / 2`. So thin metal on a deep substrate needs no volume mesh, only a mesh of the metal.
The solver divides the metal of a qubit and its surroundings into rectangles that shrink toward edges, integrates the
potential of each rectangle in closed form, and solves for the charges with conjugate gradients. Two meshes give an
extrapolated value and an error indication. Identical shapes are solved once and reused.

- Panels start at 4 µm on metal edges, and at a quarter of the metal width or two thirds of the gap where that is smaller, down to 1 µm.
  Parts too large for 8000 panels are solved on a coarser mesh; `mesh_change` then shows the larger uncertainty.
- Curved shapes enter as horizontal slabs, about 6 µm high and more for large parts, each as wide as the shape at half its height.
- **Facing chip.** A grounded plane at height h above the metal adds image charges. In the Fourier domain the potential of a charge on the
  surface is `1 / (eps0 k (er + coth kh))`; expanded in `exp(-2kh)` this gives images at the distances 2nh with the strength
  `a^(n-1) (a - 1)`, `a = (er - 1) / (er + 1)`. Metal at the facing chip's own potential other than ground is not modelled.
- Kosen et al. 2021 use a gap of 8 µm between the chips and report that resonators shift by about 2 % and qubits by about 2.6 % per µm. The default gap is theirs.
  Bump size and pitch in `sansqrit-demo-flip` are demonstration values.

## 2. Transmon (`qubit.rs`)

- `EC = e^2 / 2C`, `EJ = Phi0 Ic / 2 pi`. The levels come from diagonalising `4 EC (n - ng)^2 - EJ cos(phi)` in the charge basis.
- The target f01 fixes EJ. Critical current, then junction area through the critical current density, follow. The junction's
  own capacitance changes EC, so the calculation repeats until it is consistent.
- Room-temperature resistance, for wafer probing: Ambegaokar-Baratoff, `Rn = pi Delta / (2 e Ic)`.
- Tunable qubits: `EJ(phi) = EJ cos(pi phi) sqrt(1 + d^2 tan^2(pi phi))` with asymmetry d.

## 3. Lines and resonators (`line.rs`)

- Under a facing chip, impedance and speed use the conformal mapping of the covered coplanar line (Simons, *Coplanar Waveguide Circuits, Components, and Systems*, 2001, section 2.2.3).
- Impedance and speed of the coplanar line from conformal mapping with elliptic integrals (Göppl et al. 2008), plus kinetic
  inductance of the film at the operating temperature.
- A quarter-wave resonator is loaded by the capacitance of the qubit's readout pad. The meander length is trimmed until the
  loaded frequency equals the target.
- Coupling to the feedline: two parallel lines with coupling factor k (2D field solution) over the length l give
  `Qc = pi / (2 k^2 sin^2(theta))`, `theta = 2 pi f l / v`. This formula was derived for this tool and is tested against a full
  coupled-line network calculation.
- Internal quality factor: two-level-system loss with its `tanh(hf / 2kT)` saturation, and conductor loss of the
  superconductor (Mattis-Bardeen).

**Equivalent circuit** (`circuit.rs`). Parts keep the capacitances of the field solver and `L = Phi0 / (2 pi Ic)` for each junction. The table shows a
quarter-wave resonator as a parallel circuit at its loaded frequency; its capacitance is half the slope of the susceptance at the open end. The SPICE
netlist keeps resonators as transmission lines and treats junctions as linear inductors, so it shows neither anharmonicity nor loss.

**Arrangement** (`arrange.rs`). Qubits that share many two-qubit gates are moved next to each other on a square lattice by simulated annealing
with a fixed seed; the report counts the swaps still needed by a simple router. A better arrangement may exist.

## 4. Readout (`system.rs`, `qubit.rs`)

- `g = (1/2) Cg / sqrt(Cq Cr) sqrt(fq fr)`.
- `2 chi` by second-order perturbation theory over six transmon levels with the true charge matrix elements, including
  counter-rotating terms. The short textbook formula was 25 % too small for these devices.
- Assignment error: 600 ns measurement, detection efficiency 0.125, photon number one fifth of the critical number and at
  most 50, plus decay during the measurement. These assumptions are constants at the top of `analysis.rs`.

## 5. Couplers

Exchange coupling J from the transfer admittance of "capacitor, line, capacitor". Residual ZZ from exact diagonalisation of two
coupled oscillators with five levels each.

## 6. Lifetimes

| Channel | Model |
|---|---|
| Dielectric and surface loss | `2 pi f tan(delta) tanh(hf / 2kT)`; surface part scales with 10 µm / gap |
| Quasiparticles | Catelani et al., density from the process file |
| Drive line | `(2 pi f Cd)^2 Z0 / C` |
| Flux line | Koch et al. 2007, current noise through the mutual inductance on an asymmetric SQUID |
| Decay through the resonator | single-mode Purcell |
| Charge noise | pure dephasing from the charge dispersion |
| Flux noise | 1/f noise, second order at the sweet spot, first order elsewhere |
| Photons in the resonator | thermal photons after the attenuators |

`1/T2 = 1/(2 T1) + sum of the dephasing rates`. The gate error is the average error of a 30 ns pulse from T1 and T2 plus leakage from
the pulse simulation.

## 7. Temperature

The plate temperature enters every loss and population. Lines are warmer than the plate: noise photons pass the attenuators at
50 K, 4 K, still, cold plate and mixing chamber (0, 20, 0, 20, 20 dB), each adding its own thermal noise. The qubit's excited
population follows from the average of its baths, weighted by coupling rate. Stage powers and heat loads per line are the
measurements of Krinner et al. 2019. Loads of output lines above the cold plate were not published; the drive-line value stands
in. One amplifier per readout line is assumed to dissipate 10 mW at 4 K.

## 8. Frequency collisions and yield

The seven conditions and bounds of Hertzberg et al. 2021, Table I, for cross-resonance gates. The higher qubit of a pair is the control.
Yield repeats the chip 500 to 10000 times (fewer for large chips) with random frequencies: the scatter is half the resistance spread of the process as
made, or 14 MHz after laser tuning.

"Assign frequencies" first shares few frequencies among the qubits. In lattices with two sides, such as heavy hexagons, one side
becomes all controls, and only targets with a common control must differ. It then moves the frequencies to the point
furthest from every condition, measured in units of the scatter each condition feels.

## 9. Pulses (`pulse.rs`)

Lindblad master equation of a four-level transmon in the rotating frame, with thermal relaxation and dephasing, Gaussian or square
envelope, and DRAG correction.

## 10. Other technologies (`modal.rs`)

Sections 1 to 9 compute transmons from the drawn shape. The models below are compact: a formula or a small numerical solution, with
constants from publications or typical values. They are planning estimates. Terms marked *fixed* are assumptions in the code, not
results.

| Device | Model | Reference point |
|---|---|---|
| Fluxonium | Diagonalisation of `4 EC n^2 + EL phi^2 / 2 - EJ cos(phi - phi_ext)` with 90 oscillator states, at half a flux quantum. Dielectric loss through the phase matrix element, quasiparticles, second-order flux noise. Gate times 30 and 100 ns *fixed* | [Ding et al.](https://arxiv.org/abs/2304.06087) |
| Cat qubit | Bit flips fall as `exp(-2n)`, phase flips grow with the photon number n | [AWS Ocelot](https://www.eurekalert.org/news-releases/1075254) |
| Spins in silicon | Zeeman splitting; T2* from residual silicon-29 and charge noise in the magnet gradient; relaxation by one phonon and by two (`T^9`); Rabi frequency from the gradient; readout limited by valley splitting | [Philips et al.](https://arxiv.org/abs/2202.09252), [Yang et al.](https://arxiv.org/abs/1902.09126) |
| Donor spins | Nuclear spins with a shared electron; coherence scaled with the purity of the silicon | [Madzik et al.](https://arxiv.org/abs/2106.03082) |
| Spins and resonator | Links between different parts carry a *fixed* error of 2 % plus decoherence | [Dijkema et al.](https://arxiv.org/abs/2310.16805) |
| Majorana tetron | Splitting `gap exp(-L / xi)`, quasiparticle poisoning `exp(-gap / kT)`, readout time from the capacitance signal | [gap](https://arxiv.org/abs/2207.02472), [readout](https://arxiv.org/abs/2401.09549), [lifetimes](https://arxiv.org/abs/2507.08795). **The existence of Majorana states in these devices is disputed** |
| Ion trap | Field of the drawn electrode strips in closed form, pseudopotential, Mathieu q, trap depth; heating from surface noise as `d^-4`, falling when cold | [Moses et al.](https://arxiv.org/abs/2305.03828), [heating measurements](https://arxiv.org/abs/1708.03147) |
| Neutral atoms | Blockade radius `(C6 / Omega)^(1/6)`, Rydberg lifetime shortened by thermal light, atom temperature | [Aquila](https://arxiv.org/abs/2306.11727), [6100 atoms](https://arxiv.org/abs/2403.12021) |
| NV centre | Relaxation with resonant phonons and `T^5`; carbon-13 noise; photons per readout | [Bradley et al.](https://arxiv.org/abs/1905.02094), Jarmola et al. 2012 |

Rate of error of a gate of length t on n qubits, `d = 2^n`: `d / (2 (d + 1)) n t (1/T1 + 1/Tphi)`, first order in t
([Abad et al.](https://arxiv.org/abs/2110.15883)), plus the part that calibration leaves.

### Light

- **Quantum LED.** Photon purity from the background; indistinguishability from lifetime and phonon dephasing; entanglement fidelity
  `(1 + s + 2 s / (1 + x^2)) / 4` with `x = splitting x lifetime / hbar` (Hudson et al. 2007). The device follows
  [Salter et al. 2010](https://dx.doi.org/10.1038/nature09078) and [Mueller et al. 2018](https://pmc.ncbi.nlm.nih.gov/articles/PMC5830408).
- **Pair source.** Four-wave mixing in a ring with its loaded quality factor (Azzini et al. 2012).
- **Interferometer.** Loss of the arms, imperfect splitters, and the shifter. Heaters lose their effect in the cold because the thermo-optic
  coefficient vanishes; electro-optic shifters do not, but need a special film.
- **Detector.** Absorption along the wire, a plateau in the bias current, dark counts, recovery from the kinetic inductance.
- **Transducer.** `4 Ce Co / (1 + Ce + Co)^2` times the port losses, with heating by the light ([Mirhosseini et al.](https://arxiv.org/abs/2004.04838)).

### Control electronics

Processor power is `C V^2 f` plus leakage that freezes out. The driver adds amplitude and jitter errors to every gate; the digitizer's noise sets the
quantum efficiency. Published pulse controllers need 2 to 25 mW per qubit; the machine plan uses 4 mW.

## 11. Tunable coupler (`devices.rs`)

Both paths between two qubits are added: the direct line and the exchange through the coupler, counter-rotating terms included
([Yan et al.](https://arxiv.org/abs/1803.09813)). The curve against flux stops where the coupler comes closer to a qubit than three coupling
strengths, because the formula fails there.

## 12. Emulator (`emulate.rs`, `emulator.rs`)

A state vector of up to 14 qubits is played many times. Between gates each qubit jumps at random with the rates of its T1, its thermal population
and its fast dephasing. A slow random frequency offset per run accounts for the difference between T2* and T2. Gates add random Pauli errors for the part of their error
that is not already decoherence; preparation and readout add bit flips. Averaged over runs this is the solution of the master equation for these channels.

- Two-qubit gates: cross resonance for fixed transmons (40 MHz drive *fixed*), a full |11>-|02> period for tunable ones, exchange for spins,
  and the published kind for the rest. Transmon gates keep an extra error of 0.1 % *fixed* for calibration.
- A swap costs three two-qubit gates.
- **At another temperature** the finished chip stays as it was made. Losses, populations and broken pairs are computed again. Above roughly 200 mK
  thermal quasiparticles in aluminium junctions excite and relax the qubit at rates that approach each other, so the population approaches one half.
- Not included: crosstalk between simultaneous gates, leakage to higher levels, drift.

The controller tab runs a small RISC-V core (32-bit integer instructions without byte access, plus multiplication) against the same noise.
Most instructions take one clock cycle, loads two and jumps three; a measurement stops the core until its result is there.

## 13. Superconducting films

Gap from the BCS temperature dependence, thermal quasiparticle density, conductivity after Mattis and Bardeen, kinetic inductance with the film
thickness, critical field `Hc (1 - (T/Tc)^2)`. Material values in the menu are typical and differ between films by tens of percent.

## 14. Cooling and whole machines

- Dilution refrigerator: as in section 7. The other methods use typical catalogue powers, scaled linearly above their lowest temperature.
- Cool-down: heat capacity of copper from Debye lattice and electrons, a pulse tube of 0.36 W per kelvin up to 40 W, a dilution unit below 4 K.
- Machine: lines and heat per stage scale with the number of qubits. The surface code uses `0.1 (p / 1 %)^((d+1)/2)` for the logical error per
  round and `2 d^2 - 1` physical qubits each. Refrigerators are of the size of Krinner et al.; [larger plants exist](https://www.ibm.com/quantum/blog/modular-cryogenics).

## Sources

Of sections 1 to 9; later sections name theirs in place.

Göppl et al., [arXiv:0807.4094](https://arxiv.org/abs/0807.4094) ·
Koch et al., [arXiv:cond-mat/0703002](https://arxiv.org/abs/cond-mat/0703002) ·
Kosen et al., [arXiv:2112.02717](https://arxiv.org/abs/2112.02717) (flip chip) ·
Hertzberg et al., [arXiv:2009.00781](https://arxiv.org/abs/2009.00781) ·
Krinner et al., [arXiv:1806.07862](https://arxiv.org/abs/1806.07862) ·
Qiao et al., [arXiv:2604.11379](https://arxiv.org/abs/2604.11379) ·
SQuADDS, [arXiv:2312.13483](https://arxiv.org/abs/2312.13483) ·
Wong et al., [arXiv:2611.40118](https://arxiv.org/abs/2611.40118)

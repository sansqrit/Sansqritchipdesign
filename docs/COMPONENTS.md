# Components

Written by `sansqrit-chip library`. Every parameter is optional in a file; the default is used when it is missing.

## Xmon qubit

`kind`: `xmon`, technology: superconducting

Grounded cross-shaped transmon with four coupler arms, readout, drive and optional flux line.

Works up to 0.1 K, in fields of 0 to 0.01 T.

Pins: `n` (Coupler north), `e` (Coupler east), `s` (Coupler south), `w` (Coupler west), `ro` (Readout), `drive` (XY drive), `flux` (Flux line (tunable only))

| Parameter | Meaning | Unit | Default | Range |
|---|---|---|---|---|
| `f01_ghz` | Target f01. Qubit frequency. The junction size is computed from this and the capacitance of the drawn shape. | GHz | 5 | 2 to 9 |
| `tunable` | Flux tunable. Two junctions in a loop instead of one, so a flux line can lower the frequency. |  | 0 | 0 to 1 |
| `asymmetry` | SQUID asymmetry. Relative difference of the two junctions. Only used when tunable. |  | 0.1 | 0 to 0.9 |
| `arm_length` | Arm length. From the centre to the end of each arm. Longer arms add capacitance and lower the anharmonicity. | um | 150 | 60 to 500 |
| `arm_width` | Arm width | um | 24 | 6 to 100 |
| `arm_gap` | Arm gap. Distance from the cross to ground. A wider gap lowers surface loss. | um | 24 | 6 to 100 |
| `claw_length` | Coupler claw length. How far each coupler reaches along its arm. Longer means stronger qubit-qubit coupling. | um | 10 | 0 to 300 |
| `claw_spacing` | Coupler claw spacing | um | 12 | 3 to 50 |
| `readout_length` | Readout pad length. Longer means stronger coupling to the readout resonator. | um | 30 | 15 to 300 |
| `readout_spacing` | Readout pad spacing | um | 16 | 3 to 50 |
| `drive_distance` | Drive line distance. Ground left between the cross and the drive line tip. Closer means faster gates and more decay into the line. | um | 70 | 5 to 300 |

## Pocket transmon

`kind`: `pocket`, technology: superconducting

Two floating pads in a pocket, fixed frequency.

Works up to 0.1 K, in fields of 0 to 0.01 T.

Pins: `ro` (Readout), `nw` (Coupler north-west), `se` (Coupler south-east), `sw` (Coupler south-west), `drive` (XY drive)

| Parameter | Meaning | Unit | Default | Range |
|---|---|---|---|---|
| `f01_ghz` | Target f01. Qubit frequency. The junction size is computed from this and the capacitance of the drawn shape. | GHz | 5 | 2 to 9 |
| `pad_width` | Pad width | um | 400 | 100 to 1000 |
| `pad_height` | Pad height | um | 90 | 20 to 400 |
| `pad_gap` | Gap between pads | um | 30 | 15 to 200 |
| `pocket_margin` | Pocket margin. Distance from the pads to the pocket wall at the sides. | um | 80 | 30 to 400 |
| `coupler_width` | Coupling pad width. Wider means stronger coupling. | um | 100 | 20 to 400 |
| `coupler_spacing` | Coupling pad spacing | um | 15 | 3 to 100 |
| `drive_distance` | Drive line distance | um | 15 | 5 to 300 |

## Readout resonator

`kind`: `resonator`, technology: superconducting

Quarter-wave meander. Its length is solved for the target frequency, including the connecting wire and the qubit pad.

Works up to 5.2 K, in fields of 0 to 6 T.

Pins: `q` (Qubit side)

| Parameter | Meaning | Unit | Default | Range |
|---|---|---|---|---|
| `f_ghz` | Target frequency | GHz | 7 | 3 to 12 |
| `coupler_length` | Feedline coupler length. Length that runs beside the feedline. Longer means a faster, broader resonator. | um | 420 | 60 to 1500 |
| `coupler_web` | Ground strip to feedline. Ground metal left between the resonator and the feedline. | um | 5 | 4 to 100 |
| `width` | Meander width | um | 560 | 200 to 3000 |
| `pitch` | Meander pitch | um | 64 | 40 to 300 |

## Feedline

`kind`: `feedline`, technology: superconducting

Straight readout bus that resonators snap to.

Works up to 5.2 K, in fields of 0 to 6 T.

Pins: `a` (End A), `b` (End B)

| Parameter | Meaning | Unit | Default | Range |
|---|---|---|---|---|
| `length` | Length | um | 2000 | 100 to 100000 |

## Launch pad

`kind`: `launchpad`, technology: support

Wire-bond pad with an impedance-matched taper.

Works up to 400 K, in fields of 0 to 20 T.

Pins: `c` (Line)

| Parameter | Meaning | Unit | Default | Range |
|---|---|---|---|---|
| `pad` | Pad size | um | 160 | 60 to 500 |
| `taper` | Taper length | um | 160 | 20 to 1000 |

## Bump pad

`kind`: `bump`, technology: support

Vertical connection for chips too large to wire from the edge.

Works up to 400 K, in fields of 0 to 20 T.

Pins: `c` (Line)

| Parameter | Meaning | Unit | Default | Range |
|---|---|---|---|---|
| `pad` | Pad size | um | 60 | 30 to 300 |
| `gap` | Pad gap | um | 30 | 6 to 200 |

## Junction test array

`kind`: `jj_test`, technology: superconducting

Probe pads with junctions of stepped size, for room-temperature resistance.

Works up to 0.1 K, in fields of 0 to 0.01 T.

| Parameter | Meaning | Unit | Default | Range |
|---|---|---|---|---|
| `count` | Junctions |  | 5 | 1 to 20 |
| `width_nm` | Nominal junction side. The array steps from 80 % to 120 % of this. | nm | 170 | 50 to 2000 |
| `pad` | Pad size | um | 100 | 40 to 300 |

## Alignment mark

`kind`: `mark`, technology: support

Cross for lithography registration.

Works up to 400 K, in fields of 0 to 20 T.

| Parameter | Meaning | Unit | Default | Range |
|---|---|---|---|---|
| `size` | Size | um | 100 | 20 to 500 |
| `line` | Line width | um | 10 | 2 to 50 |

## Own shape

`kind`: `shape`, technology: superconducting

A shape from your own mask file. Its capacitances are computed from the drawing.

Works up to 5.2 K, in fields of 0 to 6 T.

Pins: `p1` (Pin 1), `p2` (Pin 2), `p3` (Pin 3), `p4` (Pin 4), `p5` (Pin 5), `p6` (Pin 6), `p7` (Pin 7), `p8` (Pin 8)

## Concentric transmon

`kind`: `concentric`, technology: superconducting

Disc and ring joined by a junction, fixed frequency. The round shape keeps its field close.

Works up to 0.1 K, in fields of 0 to 0.01 T.

Pins: `ro` (Readout), `e` (Coupler east), `s` (Coupler south), `w` (Coupler west), `drive` (XY drive)

| Parameter | Meaning | Unit | Default | Range |
|---|---|---|---|---|
| `f01_ghz` | Target f01. Qubit frequency. The junction size is computed from this and the capacitance of the drawn shape. | GHz | 5 | 2 to 9 |
| `island_diameter` | Disc diameter. Larger means more capacitance and less anharmonicity. | um | 240 | 80 to 400 |
| `ring_gap` | Gap between disc and ring. The junction bridges this gap. A wider gap lowers surface loss. | um | 30 | 15 to 100 |
| `ring_width` | Ring width | um | 50 | 15 to 200 |
| `pocket_margin` | Pocket margin. Distance from the ring to the ground plane. | um | 70 | 30 to 400 |
| `coupler_angle` | Coupling pad angle. Part of the circle that each coupling pad follows. Wider means stronger coupling. | deg | 40 | 10 to 75 |
| `coupler_spacing` | Coupling pad spacing | um | 15 | 4 to 100 |
| `drive_distance` | Drive line distance | um | 15 | 5 to 300 |

## Finger capacitor

`kind`: `capacitor`, technology: superconducting

Two interlocking combs: a capacitor in series with a line, for input couplers and filters.

Works up to 5.2 K, in fields of 0 to 6 T.

Pins: `a` (Side A), `b` (Side B)

| Parameter | Meaning | Unit | Default | Range |
|---|---|---|---|---|
| `fingers` | Fingers. Both sides together. |  | 6 | 2 to 40 |
| `finger_length` | Finger length. Length over which neighbouring fingers face each other. | um | 100 | 10 to 500 |
| `finger_width` | Finger width | um | 4 | 4 to 50 |
| `finger_gap` | Gap between fingers | um | 4 | 3 to 50 |
| `ground_gap` | Distance to ground | um | 20 | 6 to 100 |

## Tunable coupler

`kind`: `coupler`, technology: superconducting

Flux-tunable transmon between two qubits. Its frequency sets how strongly they interact.

Works up to 0.1 K, in fields of 0 to 0.01 T.

Pins: `n` (North arm), `e` (East arm), `s` (South arm), `w` (West arm), `flux` (Flux line)

| Parameter | Meaning | Unit | Default | Range |
|---|---|---|---|---|
| `f01_ghz` | Highest frequency. Frequency at zero flux. It sits above the qubits and is lowered to switch the interaction on. | GHz | 7 | 3 to 12 |
| `asymmetry` | SQUID asymmetry. Relative difference of the two junctions. Sets the lowest reachable frequency. |  | 0.1 | 0 to 0.9 |
| `arm_length` | Arm length | um | 150 | 60 to 500 |
| `arm_width` | Arm width | um | 24 | 6 to 100 |
| `arm_gap` | Arm gap | um | 24 | 6 to 100 |
| `claw_length` | Coupler claw length. Longer means stronger coupling to the qubits. | um | 50 | 0 to 300 |
| `claw_spacing` | Coupler claw spacing | um | 6 | 3 to 50 |

## Fluxonium qubit

`kind`: `fluxonium`, technology: superconducting

Small junction shunted by a long junction array. Low frequency, large anharmonicity, long life.

Works up to 0.1 K, in fields of 0 to 0.01 T.

Pins: `ro` (Readout), `nw` (Coupler north-west), `se` (Coupler south-east), `sw` (Coupler south-west), `drive` (Drive and flux)

| Parameter | Meaning | Unit | Default | Range |
|---|---|---|---|---|
| `ej_ghz` | EJ of the small junction. Josephson energy divided by h. | GHz | 5.5 | 1 to 20 |
| `el_ghz` | EL of the array. Inductive energy divided by h. The array junction size follows from it. | GHz | 0.8 | 0.1 to 3 |
| `array` | Junctions in the array |  | 100 | 40 to 200 |
| `pad_width` | Pad width. Pad size sets the charging energy. | um | 220 | 100 to 1000 |
| `pad_height` | Pad height | um | 60 | 20 to 400 |
| `pad_gap` | Gap between pads | um | 40 | 25 to 200 |
| `pocket_margin` | Pocket margin | um | 80 | 30 to 400 |
| `coupler_width` | Coupling pad width | um | 70 | 20 to 400 |
| `coupler_spacing` | Coupling pad spacing | um | 15 | 3 to 100 |
| `drive_distance` | Drive line distance | um | 15 | 5 to 300 |

## Cat qubit

`kind`: `cat_qubit`, technology: superconducting

Oscillator held in two opposite states by two-photon loss, which suppresses bit flips.

Works up to 0.1 K, in fields of 0 to 0.01 T.

Pins: `ro` (Readout), `drive` (Pump and drive), `e` (Coupler east), `w` (Coupler west)

| Parameter | Meaning | Unit | Default | Range |
|---|---|---|---|---|
| `f_ghz` | Storage frequency | GHz | 5.5 | 3 to 9 |
| `photons` | Mean photons. Bit flips fall exponentially with this, phase flips rise in proportion. |  | 6 | 1 to 20 |
| `t1_us` | Storage lifetime. Single-photon lifetime of the storage mode. Enter your measured value. | us | 60 | 1 to 2000 |
| `kappa2_khz` | Two-photon loss rate. Rate at which the engineered loss pulls the state back. | kHz | 300 | 1 to 5000 |
| `ats_ic_na` | Junction critical current. Of each junction in the mixing element. | nA | 100 | 20 to 2000 |
| `size_um` | Island width | um | 300 | 180 to 1000 |

## Spin qubit array

`kind`: `spin_array`, technology: spin

Row of gate-defined quantum dots in silicon, one electron spin each. Works in a magnetic field, up to about 1 K.

Works up to 1.5 K, in fields of 0.02 to 3 T.

Pins: `ro` (Charge sensor), `drive` (Microwave drive), `e` (Link east), `w` (Link west)

| Parameter | Meaning | Unit | Default | Range |
|---|---|---|---|---|
| `dots` | Dots. Number of quantum dots, one qubit each. |  | 6 | 1 to 12 |
| `pitch_nm` | Dot pitch. Distance between neighbouring plunger gates. | nm | 90 | 60 to 200 |
| `si29_ppm` | Residual silicon-29. Nuclear spins that disturb the qubits. Natural silicon has 46700 ppm. | ppm | 800 | 1 to 46700 |
| `gradient_mt_nm` | Magnet gradient. Field gradient of the micromagnet, which lets an electric signal drive the spin. 0 leaves the magnet out. | mT/nm | 1 | 0 to 3 |
| `drive_mv` | Drive amplitude | mV | 3 | 0.1 to 20 |
| `exchange_mhz` | Exchange when on. Interaction between neighbours during a two-qubit gate. | MHz | 5 | 0.1 to 100 |
| `valley_uev` | Valley splitting. Must stay well above the thermal energy for readout to work. | ueV | 200 | 10 to 1000 |

## Donor spin qubits

`kind`: `donor`, technology: spin

Implanted phosphorus nuclei that share an electron. Very long memory, atom-size qubits.

Works up to 1 K, in fields of 0.1 to 5 T.

Pins: `ro` (Charge sensor), `drive` (Microwave drive)

| Parameter | Meaning | Unit | Default | Range |
|---|---|---|---|---|
| `donors` | Donors |  | 2 | 1 to 4 |
| `pitch_nm` | Donor spacing | nm | 25 | 21 to 100 |
| `si29_ppm` | Residual silicon-29 | ppm | 730 | 1 to 46700 |
| `gate_us` | Nuclear gate time | us | 12 | 1 to 200 |

## Majorana tetron

`kind`: `tetron`, technology: topological

Two topological wires joined by a backbone. The research goal is a qubit protected by its shape; still unproven.

Works up to 0.1 K, in fields of 1 to 4 T.

Pins: `ro` (Loop readout), `e` (Link east), `w` (Link west)

| Parameter | Meaning | Unit | Default | Range |
|---|---|---|---|---|
| `wire_um` | Topological segment. Length of each segment. Longer protects better. | um | 3 | 1 to 10 |
| `gap_uev` | Topological gap. Published devices reach 20 to 60. | ueV | 25 | 5 to 200 |
| `xi_um` | Coherence length. How far the end states reach into the wire. | um | 0.5 | 0.05 to 3 |
| `dcq_ff` | Capacitance signal. Quantum capacitance difference between the two parities. | fF | 1 | 0.05 to 5 |

## Surface ion trap

`kind`: `ion_trap`, technology: ion

Electrodes that hold a row of ions above the chip in vacuum and move them between zones.

Works up to 320 K, in fields of 0 to 6 T, uses light, needs vacuum.

Pins: `rf` (RF supply), `a` (Channel A), `b` (Channel B)

| Parameter | Meaning | Unit | Default | Range |
|---|---|---|---|---|
| `zones` | Zones. Each zone holds one ion crystal. |  | 4 | 1 to 64 |
| `ions` | Qubits per zone |  | 2 | 1 to 4 |
| `ion_height_um` | Ion height. Set by the electrode widths. Lower traps harder but heats the ions much faster. | um | 70 | 30 to 200 |
| `mass_u` | Ion mass. Barium 137, ytterbium 171, calcium 40, beryllium 9. | u | 137 | 9 to 226 |
| `qubit_ghz` | Qubit frequency. Hyperfine splitting: barium-137 8.038, ytterbium-171 12.643. | GHz | 8.038 | 0.1 to 50 |
| `rf_v` | RF amplitude | V | 150 | 5 to 1000 |
| `rf_mhz` | RF frequency | MHz | 45 | 5 to 200 |
| `gate_us` | Two-qubit gate time | us | 70 | 1 to 1000 |
| `slot` | Slot for laser light. Etched opening under the ions instead of a centre electrode. |  | 0 | 0 to 1 |

## Neutral atom array

`kind`: `atom_array`, technology: atom

Window and trap pattern for atoms held in optical tweezers. Atoms interact when excited to Rydberg states.

Works up to 320 K, in fields of 0 to 0.5 T, uses light, needs vacuum.

| Parameter | Meaning | Unit | Default | Range |
|---|---|---|---|---|
| `columns` | Columns |  | 8 | 1 to 80 |
| `rows` | Rows |  | 8 | 1 to 80 |
| `spacing_um` | Atom spacing. Below the blockade radius neighbours interact strongly. | um | 5 | 2 to 20 |
| `rabi_mhz` | Rydberg Rabi frequency | MHz | 2.5 | 0.1 to 20 |
| `atom_uk` | Atom temperature | uK | 10 | 0.1 to 200 |
| `c6_ghz_um6` | C6 / h. Interaction strength. 862.7 is rubidium in the 70S state. | GHz um^6 | 862.7 | 1 to 100000 |

## Diamond NV centre

`kind`: `color_center`, technology: defect

Electron spin of a defect in diamond with nearby carbon nuclei as memory. Works even at room temperature.

Works up to 320 K, in fields of 0 to 3 T, uses light.

Pins: `drive` (Microwave drive), `opt` (Light)

| Parameter | Meaning | Unit | Default | Range |
|---|---|---|---|---|
| `nuclei` | Nuclear memory spins |  | 4 | 0 to 10 |
| `c13_pct` | Carbon-13. Natural diamond has 1.1 %. | % | 1.1 | 0.001 to 1.1 |
| `collection` | Light collected. Share of the emitted light that reaches the guide. |  | 0.1 | 0.0001 to 0.9 |

## Quantum LED

`kind`: `photon_source`, technology: photonic

Quantum dot in a diode: a voltage makes it emit single or entangled photons into a waveguide.

Works up to 100 K, in fields of 0 to 10 T.

Pins: `bias` (Bias voltage), `opt` (Light out)

| Parameter | Meaning | Unit | Default | Range |
|---|---|---|---|---|
| `wavelength_nm` | Wavelength | nm | 1550 | 600 to 1700 |
| `lifetime_ns` | Emitter lifetime. Without a cavity. | ns | 1 | 0.1 to 10 |
| `purcell` | Purcell factor. How much the cavity speeds up the emission. |  | 5 | 1 to 50 |
| `coupling` | Light into the guide |  | 0.7 | 0.01 to 0.99 |
| `splitting_uev` | Fine structure splitting. Must be small for entangled pairs. | ueV | 3 | 0 to 50 |
| `background` | Background light. Share of the light that does not come from the dot. |  | 0.02 | 0 to 0.5 |
| `rate_mhz` | Pulse rate | MHz | 100 | 0.1 to 2000 |

## Photon pair source

`kind`: `pair_source`, technology: photonic

Ring resonator that turns two laser photons into a pair of single photons.

Works up to 320 K, in fields of 0 to 10 T, uses light.

Pins: `in` (Pump in), `opt` (Light out)

| Parameter | Meaning | Unit | Default | Range |
|---|---|---|---|---|
| `radius_um` | Ring radius | um | 60 | 20 to 500 |
| `loss_db_m` | Guide loss. Sets how sharp the ring resonance is. | dB/m | 10 | 0.1 to 1000 |
| `pump_mw` | Pump power | mW | 1 | 0.001 to 100 |
| `wavelength_nm` | Wavelength | nm | 1550 | 600 to 1700 |

## Interferometer

`kind`: `mzi`, technology: photonic

Two couplers and a phase shifter. A mesh of these performs any operation on light.

Works up to 320 K, in fields of 0 to 10 T.

Pins: `in1` (Input 1), `in2` (Input 2), `out1` (Output 1), `out2` (Output 2)

| Parameter | Meaning | Unit | Default | Range |
|---|---|---|---|---|
| `arm_um` | Phase shifter length | um | 200 | 50 to 2000 |
| `phase_deg` | Phase setting | deg | 90 | 0 to 360 |
| `loss_db_m` | Guide loss | dB/m | 10 | 0.1 to 1000 |
| `split_error` | Coupler error. Deviation of each coupler from an even split. |  | 0.01 | 0 to 0.2 |
| `electro_optic` | Electro-optic shifter. Shifts the phase with an electric field instead of heat. Needed in a refrigerator, where glass no longer responds to a heater. |  | 0 | 0 to 1 |
| `p_pi_mw` | Heater power for half a wave. At room temperature, without an electro-optic film. | mW | 20 | 0.01 to 200 |

## Single-photon detector

`kind`: `snspd`, technology: photonic

Superconducting nanowire on a waveguide. One photon breaks the superconductivity and gives a pulse.

Works up to 4.5 K, in fields of 0 to 0.5 T.

Pins: `opt` (Light in), `ro` (Readout)

| Parameter | Meaning | Unit | Default | Range |
|---|---|---|---|---|
| `length_um` | Wire length on the guide. Longer absorbs more light but recovers more slowly. | um | 60 | 20 to 200 |
| `width_nm` | Wire width | nm | 80 | 60 to 200 |
| `tc_k` | Film critical temperature | K | 10 | 2 to 16 |
| `bias` | Bias / switching current |  | 0.9 | 0.3 to 0.99 |
| `absorption_db_um` | Absorption | dB/um | 0.4 | 0.01 to 2 |

## Grating coupler

`kind`: `grating`, technology: photonic

Connects a waveguide to an optical fibre above the chip.

Works up to 320 K, in fields of 0 to 10 T.

Pins: `opt` (Guide)

| Parameter | Meaning | Unit | Default | Range |
|---|---|---|---|---|
| `wavelength_nm` | Wavelength | nm | 1550 | 600 to 1700 |
| `loss_db` | Coupling loss | dB | 2 | 0.05 to 10 |

## Microwave-optical transducer

`kind`: `transducer`, technology: photonic

Turns a microwave photon into a light photon and back, to link chips by fibre.

Works up to 1 K, in fields of 0 to 0.5 T, uses light.

Pins: `mw` (Microwave), `opt` (Light)

| Parameter | Meaning | Unit | Default | Range |
|---|---|---|---|---|
| `c_em` | Electromechanical cooperativity. Best when both cooperativities are equal and large. |  | 1 | 0.0001 to 100 |
| `c_om` | Optomechanical cooperativity. Grows with laser power. |  | 0.1 | 0.0001 to 100 |
| `extraction` | Port efficiency |  | 0.5 | 0.001 to 1 |
| `mech_ghz` | Mechanical frequency | GHz | 5 | 1 to 12 |

## Control processor (RISC-V)

`kind`: `control_cpu`, technology: control

Processor chiplet of the RISC-V or Arm Cortex-M class that times pulses and reacts to measurements.

Works up to 400 K, in fields of 0 to 5 T.

Pins: `p1` (Port 1), `p2` (Port 2), `p3` (Port 3), `p4` (Port 4), `bus` (Bus to drivers), `host` (Host link)

| Parameter | Meaning | Unit | Default | Range |
|---|---|---|---|---|
| `side_um` | Chiplet side | um | 1500 | 600 to 10000 |
| `cores` | Cores |  | 1 | 1 to 64 |
| `clock_mhz` | Clock | MHz | 200 | 1 to 2000 |
| `supply_v` | Supply voltage | V | 0.6 | 0.3 to 1.2 |
| `cap_pf` | Switched capacitance per core. Energy per cycle is this times the voltage squared. | pF | 40 | 1 to 1000 |
| `leak_uw` | Leakage at room temperature. Per core. It almost vanishes when cold. | uW | 50 | 0 to 100000 |

## Pulse driver

`kind`: `pulse_driver`, technology: control

Digital-to-analogue converters and mixers that make the qubit pulses close to the chip.

Works up to 400 K, in fields of 0 to 5 T.

Pins: `p1` (Output 1), `p2` (Output 2), `p3` (Output 3), `p4` (Output 4), `bus` (Bus from processor)

| Parameter | Meaning | Unit | Default | Range |
|---|---|---|---|---|
| `side_um` | Chiplet side | um | 1200 | 600 to 10000 |
| `bits` | Resolution | bit | 12 | 4 to 16 |
| `rate_gsps` | Sample rate | GS/s | 2 | 0.1 to 20 |
| `power_mw` | Power per output. Published cryogenic controllers use 2 to 25 mW per qubit. | mW | 4 | 0.001 to 500 |
| `jitter_fs` | Clock jitter | fs | 100 | 1 to 10000 |

## Readout digitizer

`kind`: `digitizer`, technology: control

Amplifier and analogue-to-digital converter for the readout signal.

Works up to 400 K, in fields of 0 to 5 T.

Pins: `in` (Signal in), `bus` (Bus to processor)

| Parameter | Meaning | Unit | Default | Range |
|---|---|---|---|---|
| `side_um` | Chiplet side | um | 1200 | 600 to 10000 |
| `bits` | Resolution | bit | 8 | 1 to 14 |
| `rate_gsps` | Sample rate | GS/s | 1 | 0.1 to 20 |
| `noise_k` | Noise temperature | K | 4 | 0.05 to 300 |
| `power_mw` | Power | mW | 10 | 0.001 to 1000 |


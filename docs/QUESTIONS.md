# Questions and answers about quantum chip design

Written by an AI assistant from the documents of this project and the publications they cite; no expert has reviewed them. Figures called "in this program" are predictions or
assumptions of Sansqrit Chip, not measurements. Company chips in the examples are estimates from public documents, not the exact designs.

## Basics

### What is a quantum chip?

A chip that holds qubits together with the structures that control, couple and read them. For superconducting qubits it is a thin metal film on silicon with grooves etched into it, plus tiny Josephson junctions. For other technologies the chip can be a row of transistor-like gates, electrodes that hold ions, or light guides.

*Source: README.md*

### Which qubit technologies can be put on a chip?

Common ones are superconducting circuits, electron or nuclear spins in silicon, trapped ions above surface electrodes, neutral atoms held by light above a window, defects in diamond, and photons in waveguides. Topological qubits are a research goal. Control electronics can share the package.

*Source: docs/COMPONENTS.md*

### In what order should I design a superconducting chip?

Choose the process and its design rules first. Then place the qubits, choose their frequencies, connect neighbours, add a readout resonator and a drive line to each, bring every line to a pad, and check the rules. Then look at the predicted physics, change the shapes, and repeat. Simulate the package with a full-wave solver before you order.

*Source: README.md*

### Why do most superconducting qubits work near 5 GHz?

The frequency has to be high enough that heat does not excite the qubit in a refrigerator, and low enough for affordable microwave electronics and low loss. A 5 GHz photon has the energy of a temperature of about 0.24 K, about 16 times the thermal energy at 15 mK.

*Source: Calculated from h f / k*

### What is the difference between T1 and T2?

T1 is how long a qubit keeps its energy: after this time an excited qubit has decayed with a probability of about 63 %. T2 is how long a superposition keeps its phase. They are linked by 1/T2 = 1/(2 T1) + the pure dephasing rate, so T2 can be at most twice T1.

*Source: docs/PHYSICS.md section 6*

### T1 is 25 us and pure dephasing takes 100 us. What is T2?

1/T2 = 1/(2 x 25 us) + 1/(100 us) = 0.02 + 0.01 = 0.03 per us, so T2 is about 33 us.

*Source: Calculated with docs/PHYSICS.md section 6*

### How do T1 and T2 limit the error of a single-qubit gate?

To first order the average error is t/3 x (1/T1 + 1/Tphi) for a gate of length t. With a 30 ns gate, T1 = 25 us and T2 = 32 us, 1/Tphi is 0.011 per us and the error is about 5e-4. Shorter gates help until leakage to higher levels takes over.

*Source: docs/PHYSICS.md section 10, https://arxiv.org/abs/2110.15883*

### Is a chip that passes all design checks ready for fabrication?

No. Passing checks means the drawing follows the rules in the process file. You still need the foundry's own process file and rule deck, a full-wave simulation of the chip in its package, a second person's review, and the foundry's sign-off.

*Source: README.md*

## Transmons

### What is a transmon?

A metal island connected to ground, or to a second island, through a Josephson junction. The island forms a capacitor, and the junction acts as a nonlinear inductor. Its Josephson energy EJ is much larger than its charging energy EC, which makes it insensitive to stray charge.

*Source: docs/PHYSICS.md section 2, https://arxiv.org/abs/cond-mat/0703002*

### Why does a qubit need a Josephson junction and not an ordinary coil?

A coil and a capacitor form a harmonic oscillator whose levels are evenly spaced, so a pulse that drives 0 to 1 also drives 1 to 2 and higher. The junction makes the inductance depend on the current. The second step then has a different frequency, and the lowest two levels can be used as a qubit.

*Source: https://arxiv.org/abs/cond-mat/0703002*

### How do I estimate the frequency of a transmon from EJ and EC?

Use f01 = sqrt(8 EJ EC) - EC, with both energies divided by h. For EJ = 14.68 GHz and EC = 0.230 GHz this gives 4.97 GHz. The exact value from diagonalising the circuit is 4.955 GHz, so the formula is good for a first estimate only.

*Source: Calculated; exact value from examples/two-qubits-by-hand.sqc*

### How does the capacitance set the charging energy?

EC = e^2 / (2 C). Divided by h this is 19.37 GHz divided by the capacitance in femtofarads. An island of 84.2 fF has EC/h = 0.230 GHz.

*Source: docs/PHYSICS.md section 2*

### What is anharmonicity and what value is usual?

It is the difference between the 1-to-2 and 0-to-1 frequencies. For a transmon it is negative and about as large as EC. The default qubit shape of this program has about -255 MHz. A small value forces slower pulses, because a fast pulse has a wide spectrum and reaches the third level.

*Source: README.md, docs/PHYSICS.md section 2*

### What EJ/EC ratio should a transmon have?

Large enough that charge noise no longer matters, which is usually 50 or more. The sensitivity to charge falls exponentially with sqrt(EJ/EC), while the anharmonicity falls only slowly. The qubits of the IBM-style 5-qubit example have a ratio of 66 to 67.

*Source: https://arxiv.org/abs/cond-mat/0703002, examples/ibm-canary-5.sqc*

### How is the size of the junction found?

The wanted frequency and the capacitance of the shape fix EJ. EJ gives the critical current, Ic = 2 pi EJ / Phi0, and dividing it by the critical current density of the process gives the area. With 29.6 nA and 1 uA/um^2 the area is 0.0296 um^2, a square of 172 nm.

*Source: docs/PHYSICS.md section 2, examples/two-qubits-by-hand.sqc*

### How can I test a junction before cooling the chip?

Measure its resistance at room temperature. The Ambegaokar-Baratoff relation Rn = pi Delta / (2 e Ic) links it to the critical current. An aluminium junction of 29.6 nA should show about 9.7 kOhm. A wrong resistance means a wrong frequency.

*Source: docs/PHYSICS.md section 2*

### What does a junction test array do?

It has probe pads with junctions of stepped size next to the real chip. In this program the sizes run from 80 % to 120 % of the nominal side. Measuring their resistances shows the critical current density actually reached, without touching the qubits.

*Source: docs/COMPONENTS.md*

### What is the difference between an Xmon and a pocket transmon?

An Xmon is a grounded cross with four arms, so it couples easily to four neighbours and can have a flux line. A pocket transmon has two floating pads in a pocket of the ground plane. In this program the pocket type has a fixed frequency and three coupler pins.

*Source: docs/COMPONENTS.md*

### What is a concentric transmon?

A disc inside a ring, joined by a junction. Both are floating, and the round shape keeps the field close to the qubit. In this program it has a fixed frequency, one readout pin, three coupler pins and a drive line. With the default size, a disc of 240 um and a ring of 50 um, its capacitance is about 84 fF.

*Source: docs/COMPONENTS.md, calculated with this program*

### What happens when I make the arms of an Xmon longer?

The capacitance grows, so EC and the size of the anharmonicity fall. To keep the same frequency the junction must become smaller in critical current. Very long arms also take space and come closer to neighbouring lines.

*Source: docs/COMPONENTS.md*

### Why does a wider gap around the qubit improve T1?

Much of the loss sits in thin dirty layers on metal and substrate surfaces. With a wider gap less of the electric field is in those layers. The model of this program scales surface loss with 10 um divided by the gap.

*Source: docs/PHYSICS.md section 6*

### Why did T1 hardly improve after I widened the gap?

T1 is set by all loss channels together. When surface loss falls, another channel takes over. A larger cross also reaches further toward the resonator, so decay through the resonator grows. Look at the list of channels and work on the shortest one.

*Source: docs/PHYSICS.md section 6*

### What makes a transmon flux-tunable?

Two junctions in a loop, a SQUID, replace the single one. A magnetic flux through the loop lowers the effective EJ and with it the frequency. A flux line next to the loop carries the current that makes the flux.

*Source: docs/PHYSICS.md section 2, docs/COMPONENTS.md*

### What does the asymmetry of a SQUID do?

With two unequal junctions EJ no longer reaches zero at half a flux quantum, so the tuning range gets smaller. In return the frequency depends less on flux and suffers less from flux noise. The formula is EJ cos(pi phi) sqrt(1 + d^2 tan^2(pi phi)), with asymmetry d.

*Source: docs/PHYSICS.md section 2*

### What is a sweet spot?

A setting where the frequency does not change to first order when the flux changes, for example zero flux in a tunable transmon. Flux noise then acts only in second order, so T2 is longest there.

*Source: docs/PHYSICS.md section 6*

### Should I choose fixed-frequency or tunable qubits?

Fixed ones have fewer lines and no first-order flux noise, but their frequencies must be right after fabrication, so collisions are a problem. Tunable ones can be moved away from a collision and allow fast gates, but each needs a flux line and gains a noise source.

*Source: docs/PHYSICS.md sections 6, 8 and 12*

## Lines and resonators

### What is a coplanar waveguide?

A centre strip with a gap and ground on both sides, all in one metal layer. The ratio of strip and gap sets its impedance. On silicon a 10 um strip with 6 um gaps has about 50 Ohm, which is the default in this program.

*Source: docs/PHYSICS.md section 3, docs/SQC_FORMAT.md*

### How long is a quarter-wave resonator at 7 GHz?

Length = v / (4 f). With a wave speed of 1.17e8 m/s on silicon this gives about 4.2 mm. The real line is a little shorter, because the capacitance of the qubit's readout pad loads it.

*Source: Calculated with docs/PHYSICS.md section 3*

### Why are readout resonators drawn as meanders?

A quarter wave at 7 GHz is about 4 mm long, much longer than the qubit. Folding it saves area. The turns must not be too tight and the arms not too close, or they couple to each other.

*Source: docs/COMPONENTS.md*

### What is a feedline?

A line that runs past several readout resonators, each at its own frequency. A single input and a single output then read many qubits at the same time. In the lattices of this program up to eight qubits share a feedline.

*Source: docs/COMPONENTS.md*

### How do I set how strongly a resonator couples to its feedline?

Change the length that runs beside the feedline and the ground strip between them. A longer parallel piece or a thinner strip couples more strongly, which lowers the quality factor and makes the resonator respond faster.

*Source: docs/COMPONENTS.md, docs/PHYSICS.md section 3*

### How far apart should readout frequencies on one feedline be?

Many line widths, so that the tones do not disturb each other. The lattices of this program place eight resonators from 6.7 to 7.4 GHz, 100 MHz apart, with physical neighbours far apart in frequency. Their widths are around 1 MHz.

*Source: examples/heavy-hex-23.sqc*

### What are airbridges for?

They are small metal arches that join the ground on both sides of a coplanar line. Without them the two sides can carry different voltages, and an unwanted slot mode travels along the line. They also let one line cross another. In a flip-chip design of this program, lines cross over the facing chip instead.

*Source: docs/PLAN.md*

### What is an interdigital capacitor?

Two combs whose fingers interlock. It passes a microwave signal from one line to the next with a capacitance set by the number, length and spacing of the fingers. In this program it is called a finger capacitor. Its values for published designs with 1+1 to 8+8 fingers are 1 to 12 % too small.

*Source: docs/COMPONENTS.md, docs/VALIDATION.md*

### What is a flip-chip layout?

Two chips lie face to face, joined by small indium bumps, with a gap of a few micrometres. The metal of the second chip changes every capacitance and line impedance. Kosen and colleagues use a gap of 8 um and report shifts of about 2 % for resonators and 2.6 % for qubits per micrometre of gap.

*Source: Kosen et al., arXiv:2112.02717*

### How do I make a flip-chip design in this program?

Click the empty chip in the Designer and switch on *Flip chip*, or set `options.flip_chip` and the process `sansqrit-demo-flip` in the file. Bond pads must stay in the uncovered rim. The facing chip is a plain grounded plane; circuits on it are not supported yet.

*Source: README.md, docs/SQC_FORMAT.md*

### Why does a chip have small holes in the ground plane?

They trap magnetic vortices. Vortices that move in the superconductor cost energy and lower the quality of resonators. Holes near the lines hold them in place.

*Source: docs/SQC_FORMAT.md*

### What is the difference between a launch pad and a bump pad?

A launch pad sits near the edge of the die, is wide enough for a bond wire, and narrows down to the line through a taper that keeps the impedance. A bump pad connects vertically to a second chip. Bumps are needed when the qubits in the middle cannot be reached from the edge.

*Source: docs/COMPONENTS.md*

### When do I have to switch from wire bonds to bumps?

When lines from the inner qubits can no longer reach the edge without crossing couplers. In this program short chains of up to 8 qubits are wired from the edge, and all larger lattices use bumps.

*Source: README.md*

### What does kinetic inductance do to a resonator?

The moving electron pairs have inertia, which acts like extra inductance. It slows the wave and lowers the frequency. For 200 nm aluminium it is about 2 % of the inductance of the default line in this program. It is much larger for thin niobium nitride or titanium nitride films.

*Source: docs/PHYSICS.md sections 3 and 13*

## Readout

### How is a superconducting qubit read out?

Each qubit is coupled to a resonator at a different frequency. The state of the qubit moves the resonator frequency by a small amount, 2 chi. A tone sent through the feedline comes back with a phase that tells which state the qubit is in.

*Source: docs/PHYSICS.md section 4*

### What is the best ratio of 2 chi and kappa?

The two phases are easiest to tell apart when the shift 2 chi is about as large as the resonator line width kappa. A much smaller shift gives little signal. A much larger one gains nothing and usually means a coupling that costs T1.

*Source: docs/PHYSICS.md section 4*

### What sets the coupling g between qubit and resonator?

g = 1/2 x Cg / sqrt(Cq Cr) x sqrt(fq fr): the coupling capacitance compared with the capacitances of qubit and resonator. In the drawing you change it with the length and spacing of the readout pad. The IBM-style 5-qubit example has about 100 MHz.

*Source: docs/PHYSICS.md section 4, examples/ibm-canary-5.sqc*

### What is the Purcell effect in readout?

The qubit can lose its energy through the resonator into the feedline. In the simplest model the rate is kappa x (g / Delta)^2, where Delta is the distance in frequency. A larger distance, smaller g, smaller kappa or a separate filter reduces it.

*Source: docs/PHYSICS.md section 6*

### Why can I not use a stronger readout tone to get a clearer signal?

Above a critical number of photons the simple picture breaks down and the tone itself changes the state of the qubit. This program uses one fifth of the critical number, and at most 50 photons.

*Source: docs/PHYSICS.md section 4*

### Why does a long readout not always reduce the error?

A longer measurement collects more signal, but the qubit may decay from 1 to 0 meanwhile. With T1 = 25 us, 600 ns of measuring already gives a chance of about 2.4 % that an excited qubit decays during it. The best time balances both.

*Source: Calculated from 1 - exp(-t / T1); times from docs/PHYSICS.md section 4*

### What do thermal photons in the resonator do?

Each photon shifts the qubit frequency by 2 chi. Photons that come and go at random therefore blur the phase of the qubit and shorten T2. Good attenuation and filtering of the lines keep their number low.

*Source: docs/PHYSICS.md section 6*

## Coupling and gates

### How are two neighbouring transmons coupled?

The simplest way is a line with a small capacitor at each end. It lets the qubits exchange a photon at a rate J. Longer claws around the qubit arms make J larger.

*Source: docs/PHYSICS.md section 5, docs/COMPONENTS.md*

### What is residual ZZ and why is it harmful?

It is a shift of one qubit's frequency that depends on the state of the other, and it is there even when no gate runs. It adds a small unwanted phase all the time. In the IBM-style 5-qubit example the pairs have 33 or 102 kHz, at a J of 1.4 or 2.5 MHz.

*Source: docs/PHYSICS.md section 5, examples/ibm-canary-5.sqc*

### What is a cross-resonance gate?

A two-qubit gate for transmons with a fixed frequency. The control qubit is driven at the frequency of the target. Because the two are coupled, the target turns in a direction that depends on the state of the control. It needs no flux line, but the frequencies must obey several conditions.

*Source: docs/PHYSICS.md sections 8 and 12*

### How does a tunable coupler switch the interaction off?

Two qubits feel each other directly and through the coupler between them. The two contributions can have opposite signs. At one coupler frequency they cancel, and the qubits no longer interact. Moving the coupler with a flux turns the interaction on.

*Source: docs/PHYSICS.md section 11, https://arxiv.org/abs/1803.09813*

### Why does the tunable coupler in the example need a direct wire as well?

The cancellation needs two paths. Without the direct line there is nothing to cancel the exchange through the coupler, and the interaction does not reach zero.

*Source: docs/PHYSICS.md section 11, examples/tunable-coupler-pair.sqc*

### What does DRAG do?

DRAG adds a second component to the drive pulse, proportional to the slope of the envelope. It cancels most of the leakage into the third level, so pulses can be shorter for the same anharmonicity.

*Source: docs/PHYSICS.md section 9*

### What happens when I move the drive line closer to the qubit?

The same voltage turns the qubit faster, but the qubit also decays faster into the line. In the model this rate is (2 pi f Cd)^2 Z0 / C, with coupling capacitance Cd. Make the coupling just strong enough for your electronics.

*Source: docs/PHYSICS.md section 6, docs/COMPONENTS.md*

### How do I run a gate between qubits that are not neighbours?

Swap states along the path until they are neighbours, run the gate, and swap back if needed. Each swap costs three two-qubit gates, so the layout of the couplings has a large effect on the total error.

*Source: docs/PHYSICS.md section 12*

### Can I get a chip layout that suits my quantum program?

Yes. Choose *New chip*, then *Arrangement for my program*, and paste OpenQASM, or run `sansqrit-chip arrange program.qasm chip.sqc`. Qubits that interact often are placed next to each other, up to 200 qubits, and the report says how many swaps remain. A better arrangement may exist, because the search is approximate.

*Source: docs/PHYSICS.md section 3, README.md*

## Frequencies and yield

### What is a frequency collision?

A pair or trio of qubits whose frequencies meet a condition under which gates disturb each other, for example two neighbours at the same frequency, or one at the 1-to-2 frequency of the other. Hertzberg and colleagues list seven such conditions for cross-resonance chips.

*Source: docs/PHYSICS.md section 8, https://arxiv.org/abs/2009.00781*

### How far apart should the frequencies of neighbouring transmons be?

For designs in this program at least 50 MHz, inside a range of 4.5 to 5.5 GHz. The distance should also stay smaller than the anharmonicity for cross-resonance gates, and avoid the values where another transition matches.

*Source: AGENTS.md, https://arxiv.org/abs/2009.00781*

### Why do chips fail even when every design frequency is right?

Junctions come out slightly different. A relative spread in resistance gives half that spread in frequency. With the 4.6 % of the demonstration process, a 5 GHz qubit scatters by about 115 MHz, more than the distance between neighbours.

*Source: Calculated with docs/PHYSICS.md section 8, pdk/sansqrit-demo-al.json*

### Why is the frequency spread half of the resistance spread?

The frequency is roughly proportional to the square root of EJ, and EJ is inversely proportional to the resistance. For small changes a square root halves the relative deviation.

*Source: docs/PHYSICS.md sections 2 and 8*

### What does laser tuning do?

After fabrication a laser heats single junctions, which changes their resistance and lowers the frequency toward its target. This program assumes a remaining scatter of 14 MHz. For the IBM-style 5-qubit example it predicts 16 % of the chips without a collision as made, and 97 % after tuning.

*Source: docs/PHYSICS.md section 8, https://arxiv.org/abs/2009.00781, examples/ibm-canary-5.sqc*

### How does yield fall with the number of qubits?

Quickly, because a single collision spoils a chip. For heavy-hexagon chips with 14 MHz scatter, Hertzberg and colleagues give 70 %, 33 % and 8 % of chips without collision for 23, 65 and 127 qubits.

*Source: docs/VALIDATION.md, https://arxiv.org/abs/2009.00781*

### What are the ways out when large fixed-frequency chips always have collisions?

Reduce the scatter by laser tuning, use a lattice with fewer neighbours, use tunable qubits or tunable couplers, or build the machine from several smaller chips that are tested before assembly.

*Source: docs/PHYSICS.md section 8, README.md*

### What is a heavy-hexagon lattice?

A hexagonal lattice with an extra qubit on every edge. Each qubit has two or three neighbours. Fewer neighbours mean fewer collisions, at the price of more swaps. IBM uses it in Falcon, Eagle and Heron.

*Source: examples/README.md, https://arxiv.org/abs/2009.00781*

### When is a square grid better than a heavy hexagon?

When programs need many connections, for example for the surface code, where a qubit in the bulk has four neighbours. The price is more collisions with fixed frequencies, so such chips usually have tunable qubits or couplers. IBM Nighthawk, with 218 couplings among 120 qubits, uses a square lattice.

*Source: examples/README.md*

## Loss and noise

### Which mechanisms limit T1 of a transmon?

Dielectric and surface loss, broken electron pairs called quasiparticles, decay into the drive line, decay into the flux line, and decay through the readout resonator. Their rates add up, so the fastest one dominates.

*Source: docs/PHYSICS.md section 6*

### Which mechanisms cause dephasing?

Charge noise, flux noise in tunable qubits, and photons that come and go in the readout resonator. Energy loss itself also limits T2.

*Source: docs/PHYSICS.md section 6*

### Can a layout program predict T1?

Only as a comparison between designs. T1 depends mostly on material losses that must be measured for each process. The drawing decides how much of the field sits in lossy places and how strongly the lines load the qubit.

*Source: docs/VALIDATION.md*

### What are quasiparticles?

Electrons that are not bound in pairs. When one crosses the junction it can take the energy of the qubit. Below about 100 mK heat makes almost none, but a small number always remains from radiation and light. In aluminium junctions heat takes over above about 200 mK.

*Source: docs/PHYSICS.md sections 6 and 12*

### Why does light from other parts disturb superconducting qubits?

A photon of visible or infrared light carries far more energy than the superconducting gap and breaks many pairs. When light and superconducting qubits share a chip, keep them apart and shield the qubits.

*Source: docs/COMPONENTS.md*

### What does the rule of thumb "keep dielectrics away from the qubit" mean for a layout?

Avoid deposited oxide and resist remains near the islands, use large gaps, and keep junction leads short. Every lossy layer counts with the share of the electric field inside it.

*Source: docs/PHYSICS.md section 6*

## Temperature and cooling

### Why must superconducting qubits be cooled to about 10 to 20 mK?

At 5 GHz the photon energy matches 0.24 K. In thermal equilibrium at 15 mK the chance of an excited qubit is about 1e-7. At 100 mK it would be about 8 %. Aluminium also has to be far below its critical temperature of 1.2 K so that few pairs are broken.

*Source: Calculated from exp(-h f / k T)*

### Why is a real qubit warmer than the refrigerator?

It is also connected to warmer things through its lines and to broken pairs. In the two-qubit example at 15 mK the program predicts an excited population of 0.17 %, which equals about 37 mK.

*Source: docs/PHYSICS.md section 7, examples/two-qubits-by-hand.sqc*

### Why are there attenuators in the drive lines?

A line from room temperature carries thermal noise. Attenuators at several cold stages absorb it and add only the weaker noise of their own temperature. This program assumes 20 dB each at 4 K, the cold plate and the mixing chamber, 60 dB in all.

*Source: docs/PHYSICS.md section 7, https://arxiv.org/abs/1806.07862*

### Why not put all the attenuation at the coldest stage?

An attenuator turns the signal into heat. The coldest stage can remove only microwatts, so most of the power has to be dropped at warmer stages with more cooling power.

*Source: docs/PHYSICS.md section 7, https://arxiv.org/abs/1806.07862*

### Which cooling method fits which chip?

Room temperature is enough for diamond spins, atoms and ions. Liquid nitrogen at 77 K or a cryocooler helps ion traps. A pulse tube near 3 K serves nanowire detectors and photonic chips. Pumped helium near 1 K suits hot silicon spins. Superconducting and topological qubits, and most spin qubits, need a dilution refrigerator.

*Source: docs/PHYSICS.md section 14*

### How does a dilution refrigerator cool?

It holds a mixture of helium-3 and helium-4 that separates into two phases below about 0.9 K. Helium-3 atoms crossing from the rich into the dilute phase absorb heat. The process runs without a break and reaches about 10 mK.

*Source: General physics; method list in docs/PHYSICS.md section 14*

### What are the advantages of running qubits at 1 K instead of 20 mK?

Far more cooling power: about a thousand times more heat can be removed. That leaves room for control electronics close to the qubits. The price is more noise, faster relaxation and harder readout.

*Source: examples/README.md, https://arxiv.org/abs/1902.09126*

## Fabrication

### What are the main steps to make a transmon chip?

Clean the silicon, make alignment marks, deposit the base metal, etch the gaps, make the junctions, add airbridges and bumps, then test and dice. The demonstration process of this program uses 200 nm of aluminium on high-resistivity silicon.

*Source: pdk/sansqrit-demo-al.json*

### How are aluminium Josephson junctions made?

By electron-beam lithography and evaporation: a first aluminium electrode is evaporated, its surface is oxidised in a controlled way, a second electrode is evaporated across it, and the resist is lifted off. The oxide of about one to two nanometres is the tunnel barrier.

*Source: pdk/sansqrit-demo-al.json*

### What is a design rule?

A limit that the process can reliably make, such as the smallest width or gap. The demonstration process asks for at least 4 um of metal width, 3 um of etched gap, 100 nm of junction width, and 200 um between any feature and the edge of the die. A real foundry has its own values.

*Source: pdk/sansqrit-demo-al.json*

### How large can a die be?

As large as one exposure field if it is to be printed in one piece. The demonstration rules allow 26 x 33 mm. With the shapes of this program that is about 240 qubits in a heavy hexagon or 350 in a grid.

*Source: README.md, pdk/sansqrit-demo-al.json*

### What is a GDSII file?

The common file format for masks. It holds polygons on numbered layers in whole steps of a small grid, 1 nm in this program. Foundries read it, together with a description of what each layer means.

*Source: README.md*

### What is the difference between DRC and LVS?

DRC, the design rule check, asks whether the shapes can be made: widths, gaps, distances. LVS, layout versus schematic, asks whether the drawn metal connects exactly what the circuit says. A chip can pass one and fail the other.

*Source: docs/VALIDATION.md*

### What does an electrical rule check find that DRC does not?

Things that can be made but do not work: a qubit without readout or control, a line that ends nowhere, a part used outside its temperature or field.

*Source: docs/VALIDATION.md*

### What does dark-field polarity mean for the base metal layer?

The drawn shapes are where metal is removed, not where it stays. Most of a superconducting chip is ground plane, so drawing the gaps is shorter. If the polarity is mixed up, the mask comes out inverted, so always state it with the layer number.

*Source: pdk/sansqrit-demo-al.json, README.md*

### What should a foundry package contain besides the mask file?

A layer map with polarities, a junction list with sizes and expected resistances, a pad list, a wafer map, the process steps, the reports of all checks, and a digest of every file so that both sides know they have the same version.

*Source: README.md*

### Why can this program not mark a chip as approved by a foundry?

The processes that ship with it are demonstrations made from published values, and no foundry has approved them. Approval needs the foundry's own process, its rule deck, a run of that deck on the mask, and its written consent.

*Source: README.md*

### What must be simulated outside this program before fabrication?

The chip in its package with a full-wave solver: box and package modes, coupling between distant lines, and any metal above the die other than the plain facing chip of a flip-chip design. Metal a few micrometres above the qubits changes their capacitances strongly.

*Source: docs/VALIDATION.md*

## Other qubits

### How does a fluxonium differ from a transmon?

A long array of junctions in parallel to the small junction acts as a large inductance. At half a flux quantum the qubit frequency is low and the anharmonicity large, so it can live long and be driven with little leakage. It needs a flux bias and an array of about 100 good junctions.

*Source: docs/COMPONENTS.md, docs/PHYSICS.md section 10*

### What is a cat qubit?

An oscillator held in two opposite states by an engineered loss of photon pairs. Bit flips fall as exp(-2n) with the photon number n, while phase flips grow with n. A simple code then only has to correct phase flips. AWS Ocelot uses five of them.

*Source: docs/PHYSICS.md section 10, examples/README.md*

### How does a spin qubit in silicon work?

Metal gates trap a single electron in a quantum dot. A magnetic field splits its two spin directions. The qubit is driven by a microwave signal in the gradient of a small magnet, and two neighbours interact when the barrier between them is lowered.

*Source: docs/COMPONENTS.md, docs/PHYSICS.md section 10*

### What is the qubit frequency of an electron spin at 0.4 T?

An electron in silicon has a g-factor close to 2, which gives about 28 GHz per tesla. At 0.4 T the frequency is about 11.2 GHz.

*Source: Calculated from g muB B / h*

### Why is purified silicon used for spin qubits?

Natural silicon has 4.67 % of the isotope silicon-29, whose nuclear spin makes a small random magnetic field. Purified material has a few hundred parts per million, so the spins keep their phase much longer.

*Source: docs/COMPONENTS.md*

### What is valley splitting and why does it matter?

Silicon has several nearly equal lowest electron states, the valleys. Their energy distance should be well above the thermal energy, or readout fails. A splitting of 200 ueV equals about 2.3 K, enough at 100 mK and still usable near 1 K.

*Source: docs/COMPONENTS.md; temperature calculated from E / k*

### How large are spin qubits compared with transmons?

Quantum dots sit about 60 to 200 nm apart, while a transmon is a few hundred micrometres wide. Per length that is more than a thousand times smaller. The wiring, not the qubit, then limits the density.

*Source: docs/COMPONENTS.md*

### Can spin qubits and transmons share one chip under the same conditions?

It is hard. Spins need a field of roughly 0.02 to 3 T, while the aluminium junctions of a transmon tolerate about 0.01 T. Either separate them, or use field-tolerant superconductors for resonators and lines, as in experiments that link spins through a resonator.

*Source: docs/COMPONENTS.md, https://arxiv.org/abs/2310.16805*

### What is Microsoft's Majorana tetron?

Two superconducting wires joined by a backbone, meant to hold four Majorana states that store a qubit in the parity of electrons. If such states exist, errors would fall exponentially with wire length. Whether these devices contain them is disputed, and no working topological qubit has been shown.

*Source: docs/PHYSICS.md section 10, examples/README.md*

### How does a surface ion trap hold ions?

Electrodes on a chip carry a radio-frequency voltage. On average the fast field pushes ions toward a line above the surface. Direct-current electrodes hold and move them along it. Lasers or microwaves run the gates.

*Source: docs/PHYSICS.md section 10, docs/COMPONENTS.md*

### At what height should ions float above the chip?

It is a compromise. A lower height traps harder at the same voltage, but noise from the surface heats the ions much faster, about with the fourth power of the distance. Typical heights are 30 to 200 um. Cooling the chip reduces the heating.

*Source: docs/PHYSICS.md section 10, docs/COMPONENTS.md*

### What is the Rydberg blockade radius, and how large is it for rubidium?

Within this distance one excited atom prevents the excitation of another, which makes a gate possible. It is (C6 / Omega)^(1/6). With C6/h = 862.7 GHz um^6 and a Rabi frequency of 2.5 MHz it is about 8.4 um, so atoms 5 um apart block each other.

*Source: Calculated with docs/PHYSICS.md section 10, https://arxiv.org/abs/2306.11727*

### Why does a neutral-atom processor hardly have a chip?

The atoms float in vacuum and are held by focused laser beams. The chip, if there is one, is a window or an optical part. Most of the engineering is in lasers, optics and the vacuum cell.

*Source: examples/README.md*

### What is an NV centre?

A nitrogen atom next to an empty site in diamond. Its electron spin can be read with light and works even at room temperature. Nearby carbon-13 nuclei serve as long-lived memory. A register of ten such qubits has been shown.

*Source: docs/COMPONENTS.md, https://arxiv.org/abs/1905.02094*

## Light

### What is a quantum LED?

A diode with a quantum dot inside. A voltage makes the dot emit single photons, or pairs of entangled photons. It differs from the QLED of a television, where many dots only convert colour.

*Source: docs/COMPONENTS.md*

### Why must the fine structure splitting of a quantum dot be small?

The two ways in which the dot emits a photon pair must look the same. A splitting makes them distinguishable by a phase that turns during the emission, so the entanglement washes out. What counts is the splitting multiplied by the lifetime, divided by hbar.

*Source: docs/PHYSICS.md section 10*

### What parts does a photonic quantum processor need?

Sources of single photons, interferometers with phase shifters that mix the paths, and single-photon detectors. Grating couplers bring light in and out. Every part must have very low loss, because a lost photon is a lost qubit.

*Source: docs/COMPONENTS.md, examples/README.md*

### Why do heaters not work as phase shifters in a refrigerator?

They use the change of the refractive index with temperature, and this effect almost vanishes in the cold. They would also bring in heat. Electro-optic shifters work cold but need a special film such as barium titanate or lithium niobate.

*Source: docs/PHYSICS.md section 10, docs/COMPONENTS.md*

### How does a superconducting nanowire detect one photon?

The wire carries a current just below its limit. An absorbed photon breaks the superconductivity at one place, the resistance jumps, and a voltage pulse appears. A longer wire absorbs more light but takes longer to recover.

*Source: docs/COMPONENTS.md, docs/PHYSICS.md section 10*

### What does a microwave-optical transducer do?

It turns a microwave photon of a superconducting qubit into a photon in an optical fibre and back, so that refrigerators can be linked over distance. The efficiency is 4 Ce Co / (1 + Ce + Co)^2 times the port losses. It is best when both cooperativities are equal and large.

*Source: docs/PHYSICS.md section 10, https://arxiv.org/abs/2004.04838*

### The cooperativities are 1 and 0.1. How efficient is the transducer?

4 x 1 x 0.1 / (1 + 1 + 0.1)^2 = 0.4 / 4.41 = 9 % before port losses. With both at 1 it would be 4 / 9 = 44 %.

*Source: Calculated with docs/PHYSICS.md section 10*

## Control electronics and large machines

### Why place control electronics inside the refrigerator?

With one or more cables per qubit, thousands of qubits would need more lines and heat than a refrigerator allows. Electronics at 4 K or 1 K make the pulses close to the chip. They must use little power: published controllers need about 2 to 25 mW per qubit.

*Source: docs/PHYSICS.md section 10*

### Why does this program use RISC-V and not Arm for the control processor?

Arm cores need a licence, while the RISC-V instruction set is open. The program emulates a small RISC-V core with extra instructions for pulses and measurements. The block on the chip is an outline for a die you supply, not a finished processor.

*Source: README.md*

### What does a control processor do that a pulse generator cannot?

It decides. It reads a measurement result and chooses the next pulse within the lifetime of the qubits. Active reset and error correction need such reactions.

*Source: docs/COMPONENTS.md*

### How much power does a small processor use in the cold?

About C V^2 f per core. With 40 pF, 0.6 V and 200 MHz this is 2.9 mW at full activity in this formula. Leakage, important at room temperature, almost vanishes in the cold.

*Source: Calculated with docs/PHYSICS.md section 10 and the defaults in docs/COMPONENTS.md*

### What is the surface code?

An error-correcting code on a square grid. It uses 2 d^2 - 1 physical qubits for one logical qubit at distance d. As long as the physical error is below about 1 %, a larger distance makes the logical error fall exponentially.

*Source: docs/PHYSICS.md section 14*

### How many physical qubits does one good logical qubit need?

With the planning formula 0.1 x (p / 1 %)^((d+1)/2), a physical error of 0.1 % and a target of 1e-10 per round, the distance is 17. That is 2 x 17^2 - 1 = 577 physical qubits.

*Source: Calculated with docs/PHYSICS.md section 14*

### What did Google's Willow chip show?

That a larger code can make fewer errors than a smaller one. With each step in code size the logical error fell by a factor of 2.14. The published values include a T1 of 68 us and a CZ error of 0.33 % on the error-correction chip.

*Source: examples/README.md*

### Can 100,000 qubits be put on one chip?

Not with today's transmons. A die the size of one exposure field holds a few hundred of them. The concept in this project uses 834 chips of 120 qubits. The links between the chips are the open problem, and the program does not model them.

*Source: examples/README.md*

## Working with .sqc files

### What is a .sqc file?

A JSON document that holds one chip design for Sansqrit Chip: the parts with their places and parameters, the wires, the die, the operating temperature and the process it is made for. Masks and reports are calculated from it.

*Source: docs/SQC_FORMAT.md*

### Which units does a .sqc file use?

Micrometres for lengths, kelvin for temperature, tesla for the magnetic field, and degrees for rotation in steps of 90. Parameters carry their unit in the name, for example `f01_ghz`. The origin is the lower left corner and y points up.

*Source: docs/SQC_FORMAT.md*

### How do I write a complete one-qubit chip with readout and drive?

Place the qubit, put a resonator against a feedline above it, end the feedline in two bump pads, and add a third bump pad for the drive line:

```json
{
  "format": "sansqrit-chip",
  "sqc_version": "1.0",
  "design": {
    "schema_version": "1.0.0",
    "project_id": "one-qubit",
    "name": "One qubit",
    "technology": "superconducting_transmon",
    "process": { "id": "sansqrit-demo-al", "revision": "1" },
    "operating": { "stage_temperature_k": 0.015 },
    "die": { "width": 4000, "height": 3500 },
    "components": [
      { "id": "Q1", "kind": "xmon", "x": 1500, "y": 1300, "params": { "f01_ghz": 5.0 } },
      { "id": "F1", "kind": "feedline", "x": 1870, "y": 2260, "params": { "length": 660 } },
      { "id": "R1", "kind": "resonator", "x": 1885, "y": 2233, "params": { "f_ghz": 6.9 } },
      { "id": "IN", "kind": "bump", "x": 1440, "y": 2260, "rot": 0 },
      { "id": "OUT", "kind": "bump", "x": 2300, "y": 2260, "rot": 180 },
      { "id": "D1", "kind": "bump", "x": 1383, "y": 880, "rot": 90 }
    ],
    "wires": [
      { "id": "w1", "a": { "c": "Q1", "p": "ro" }, "b": { "c": "R1", "p": "q" } },
      { "id": "w2", "a": { "c": "F1", "p": "a" }, "b": { "c": "IN", "p": "c" } },
      { "id": "w3", "a": { "c": "F1", "p": "b" }, "b": { "c": "OUT", "p": "c" } },
      { "id": "w4", "a": { "c": "D1", "p": "c" }, "b": { "c": "Q1", "p": "drive" } }
    ]
  }
}
```

*Source: Checked with `sansqrit-chip check`; format in docs/SQC_FORMAT.md*

### How do I write a two-qubit chip with one shared feedline?

Put the qubits 1.1 mm apart with frequencies 120 MHz apart, join pin `e` of the left one to pin `w` of the right one, and let both resonators hang from the same feedline at different frequencies:

```json
{
  "format": "sansqrit-chip",
  "sqc_version": "1.0",
  "design": {
    "schema_version": "1.0.0",
    "project_id": "two-qubits",
    "name": "Two qubits",
    "technology": "superconducting_transmon",
    "process": { "id": "sansqrit-demo-al", "revision": "1" },
    "operating": { "stage_temperature_k": 0.015 },
    "die": { "width": 5000, "height": 3500 },
    "components": [
      { "id": "Q1", "kind": "xmon", "x": 1500, "y": 1300, "params": { "f01_ghz": 5.0 } },
      { "id": "Q2", "kind": "xmon", "x": 2600, "y": 1300, "params": { "f01_ghz": 5.12 } },
      { "id": "F1", "kind": "feedline", "x": 2420, "y": 2260, "params": { "length": 1760 } },
      { "id": "R1", "kind": "resonator", "x": 1885, "y": 2233, "params": { "f_ghz": 6.8 } },
      { "id": "R2", "kind": "resonator", "x": 2985, "y": 2233, "params": { "f_ghz": 7.0 } },
      { "id": "IN", "kind": "bump", "x": 1440, "y": 2260, "rot": 0 },
      { "id": "OUT", "kind": "bump", "x": 3400, "y": 2260, "rot": 180 },
      { "id": "D1", "kind": "bump", "x": 1383, "y": 880, "rot": 90 },
      { "id": "D2", "kind": "bump", "x": 2483, "y": 880, "rot": 90 }
    ],
    "wires": [
      { "id": "w1", "a": { "c": "Q1", "p": "e" }, "b": { "c": "Q2", "p": "w" } },
      { "id": "w2", "a": { "c": "Q1", "p": "ro" }, "b": { "c": "R1", "p": "q" } },
      { "id": "w3", "a": { "c": "Q2", "p": "ro" }, "b": { "c": "R2", "p": "q" } },
      { "id": "w4", "a": { "c": "F1", "p": "a" }, "b": { "c": "IN", "p": "c" } },
      { "id": "w5", "a": { "c": "F1", "p": "b" }, "b": { "c": "OUT", "p": "c" } },
      { "id": "w6", "a": { "c": "D1", "p": "c" }, "b": { "c": "Q1", "p": "drive" } },
      { "id": "w7", "a": { "c": "D2", "p": "c" }, "b": { "c": "Q2", "p": "drive" } }
    ]
  }
}
```

*Source: Checked with `sansqrit-chip check`; format in docs/SQC_FORMAT.md*

### Where do I place a resonator relative to a feedline?

Below a horizontal feedline, with its centre 27 um under the centre of the feedline. That leaves the ground strip of 5 um between the two lines. Over a default qubit at x, y, a feedline at y + 960 and a resonator at x + 385, y + 933 fit together.

*Source: examples/chain-5.sqc*

### How do I create a chip with many qubits quickly?

Let the program write the lattice, then change it:

```
sansqrit-chip new chip.sqc --shape heavy-hex -n 23
```

The shapes are `chain`, `grid`, `heavy-square` and `heavy-hex`. Add `--tunable` for qubits with flux lines.

*Source: README.md*

### How do I check a design from the command line?

Run `sansqrit-chip check chip.sqc --json` for rules and connections, `sansqrit-chip analyze chip.sqc --json` for the predicted physics, and `sansqrit-chip emulate chip.sqc bell` for a program with noise. The exit code of `check` is 0 when no rule is broken, 1 with rule errors and 2 for invalid input.

*Source: README.md, AGENTS.md*

### My file is refused because of an unknown parameter. Why?

Unknown names are errors, so that a typing mistake cannot pass unnoticed. Compare the name with the list of parts. Only numbers are allowed as values, and switches are 0 or 1.

*Source: docs/SQC_FORMAT.md, docs/COMPONENTS.md*

### I edited a .sqc file by hand and now its checksum is wrong. What do I do?

Delete the line `design_sha256`. It is optional and only protects files that nobody edited. A wrong value is refused.

*Source: docs/SQC_FORMAT.md*

### What do I set for a chip with spins, ions or light?

Set `technology` to `hybrid` and the process to `sansqrit-demo-hybrid`, revision `1`. Set the temperature, and for spins a field of about 0.3 to 1.5 T in `magnetic_field_t`. Each part has its own limits of temperature and field.

*Source: AGENTS.md, docs/COMPONENTS.md*

### Why can I not connect a grating coupler to a bump pad?

A grating coupler carries light and a bump pad carries current. Both ends of a wire must carry the same thing: electrical signals, light or ions.

*Source: docs/SQC_FORMAT.md*

### The emulator gives random results for one qubit. What is wrong?

Most likely it has no readout resonator, or the chip is too warm. The program then cannot tell 0 from 1 and says so. Connect the pin `ro` to a resonator beside a feedline.

*Source: docs/SQC_FORMAT.md*

### Can I use a shape from my own GDSII file?

Yes. Double-click *Own shape* in the Designer and choose the file, the cell and the layer, or use `sansqrit-chip shape`. Lines that reach the edge of the drawing become pins, and the capacitance of every piece of metal is calculated. The shape has no junction, so it is not treated as a qubit.

*Source: README.md, docs/SQC_FORMAT.md*

### Can I build chips from Python?

Yes, with the package in the folder `python`. It needs Python 3.9 or later and the built program, and nothing else. You can place and connect parts, run the checks and the physics, and sweep a parameter.

*Source: python/README.md*

### How do I get my chip into SPICE or a finite-element solver?

`sansqrit-chip circuit chip.sqc --spice chip.cir` writes a netlist in which junctions are linear inductors. `sansqrit-chip palace chip.sqc Q1 q1.zip` writes the mesh and configuration of one part for the solver Palace. That export was checked with a separate small finite-element program, not with Palace itself.

*Source: README.md, docs/VALIDATION.md*

### What does the emulator leave out?

Crosstalk between gates that run at the same time, leakage to higher levels, and drift. It handles up to 14 qubits at once. Real devices will therefore usually be worse than the prediction.

*Source: docs/PHYSICS.md section 12*

### Are the IBM, Google and Microsoft files the real chips?

No. They are estimates rebuilt from public papers and documentation. Qubit count, arrangement and method follow the sources. Shapes, wiring, frequencies and process are this project's own. The companies have not reviewed them.

*Source: examples/README.md*

// Tutorials. Each lesson works on a real design; its checks look at the open chip, not at what was clicked.
import { h, mount, btn, icon, markdown, toast } from '/vendor/ui.js';
import { S, on, comp, param, qubitCount } from '/state.js';
import { page, newProject } from '/pages.js';
import { openExample } from '/library.js';

const go = (hash) => ['Go there', () => { location.hash = '#/' + hash; }];
const open = (id, label) => [label || 'Open the example', async () => { await openExample(id); toast('A copy is open. Come back to Tutorials for the next step.', 'ok', 4000); location.hash = '#/design'; }];
const has = (kind, n = 1) => S.design?.components.filter(c => c.kind === kind).length >= n;
const wired = (id, pin) => S.design.wires.some(w => [w.a, w.b].some(p => p.c === id && p.p === pin));
const clean = () => !!S.report && S.report.errors === 0;
const from = (id) => S.design?.project_id.startsWith(id);
const kelvinIs = (lo, hi) => { const t = S.design?.operating.stage_temperature_k; return t >= lo && t <= hi; };

/** step: [title, text, button or null, check text, check] */
const LESSONS = [
  { id: 'first', title: 'Your first chip in five minutes', time: 5, intro: `A quantum chip is a flat piece of metal on silicon with grooves cut into it. The shape of the grooves decides everything: at which frequency a qubit rings, how it talks to its neighbour, how it is read. You draw the shape; the program works out what it does.

In this lesson you make a five-qubit chip, look at what it can do, and export files a chip factory could read.`, steps: [
    ['Make the chip', `Press the button, choose **Chain, wired from the die edge**, set 5 qubits and press **Create**.

You get five qubits in a row. Each is a cross-shaped *transmon*: a metal island that stores a single microwave photon. Between neighbours runs a coupling line. Every qubit also has a drive line, which carries the pulses that turn it, and a resonator, which reads it.`, ['New chip', newProject], 'A chip with at least 5 qubits is open', () => S.design && S.design.components.reduce((n, c) => n + qubitCount(c), 0) >= 5],
    ['Look around', `In the Designer, turn the mouse wheel to zoom, and hold the right button to move. Click a qubit. The panel on the right shows its frequency, how long it keeps its state (T1 and T2) and how often a gate fails.

Now drag the qubit a little. The lines follow, the layout is built again and all checks run again. Press Ctrl+Z to go back.`, go('design'), 'The layout is built and its physics is calculated', () => !!S.analysis],
    ['Run a program', `The **Emulator** runs a program on the chip you drew, with the noise that follows from its shapes. The *Bell pair* entangles two qubits: they should always give 00 or 11. The rare 01 and 10 are errors.

Look at *Where the errors come from*. On this chip the two-qubit gate and the readout matter most.`, go('emulator?tab=programs&program=bell'), null, null],
    ['Check the rules', `A factory cannot make lines of any width. **Checks** measures every shape of the finished layout against the rules of the process. Red findings must be fixed. A click on one shows it on the chip.`, go('checks'), 'No rule is broken', clean],
    ['Export', `**Fabrication** writes the mask file (GDSII, the format every chip factory reads) and a folder of evidence around it: junction sizes, pad list, wafer map, expected measurements. Choose *Export package* at stage *Review*.

The process that comes with this program is a demonstration. For a real run you import the process file of your foundry. The last lesson explains how.`, go('fabrication'), null, null]] },

  { id: 'byhand', title: 'Two qubits by hand: how a transmon works', time: 15, intro: `Lattices come ready-made, but you learn most by placing the parts yourself. You will build the smallest useful chip: two qubits, a line between them, and readout.

**What a transmon is.** A metal island and the ground around it form a capacitor. A Josephson junction, two superconductors with a thin oxide between them, connects them and acts as an inductor. Together they ring at about 5 GHz. The junction makes the inductor uneven, so the second photon needs a slightly different frequency than the first. That is why you can use just the first two levels as 0 and 1.`, steps: [
    ['Start with an empty chip', `Choose **Empty chip, superconducting**. You get a die of 5 × 5 mm.`, ['New chip', newProject], 'A chip is open', () => !!S.design],
    ['Place two qubits', `Drag **Xmon qubit** from the left onto the chip, then a second one about 1 mm to its right. Two qubits at the same frequency disturb each other, so select the second and set *Target f01* to 5.12 GHz.

You set the frequency, and the program chooses the junction size that gives it. Under *Predicted* you see the junction side in nanometres and its resistance. That resistance is what the factory measures at room temperature to tell whether your qubit will be right.`, go('design'), 'Two qubits whose frequencies differ by at least 50 MHz', () => { const q = S.analysis?.qubits || []; return q.length > 1 && Math.abs(q[0].f01_hz - q[1].f01_hz) > 5e7; }],
    ['Connect them', `Each cross has four coupler pins: north, east, south, west. Drag from the **e** pin of the left qubit to the **w** pin of the right one. The route finds its own way.

Click the new line. *Coupling J* says how fast the two exchange a photon. *Residual ZZ* is the part that never switches off; it should be far smaller than J. A longer *Coupler claw length* makes both larger.`, go('design'), 'Two qubits are coupled', () => S.analysis?.couplings.length > 0],
    ['Add readout and control', `Select each qubit and press **Add readout** and **Add drive line**.

Readout uses a resonator, a folded line that rings near 7 GHz. When the qubit is in 1, the resonator shifts a little (the value *2χ*). You send a tone down the feedline and see from its phase which state the qubit is in. This works best when the shift is about as large as the width of the resonance, *κ*.

The feedline needs a way in and out: place a **Bump pad** beyond each end and connect it.`, go('design'), 'Both qubits have a drive line and a resonator', () => { const q = S.design?.components.filter(c => c.kind === 'xmon') || []; return q.length > 1 && q.every(c => wired(c.id, 'ro') && wired(c.id, 'drive')); }],
    ['Find out what limits it', `Open **Device physics**. For each qubit you see bars for every way it can lose its energy. On a normal chip the longest bar is *Dielectric and surface loss*: a thin dirty layer on the metal edges eats the photon. Wider gaps help, because less of the field sits at the edges.

Try it: raise *Arm gap* of one cross from 24 to 34 µm. The surface loss falls by a quarter, yet T1 rises only a little, from about 27 to 29 µs: the wider cross also reaches further into the resonator, which now takes more. Fixing one loss uncovers the next. This is everyday work in chip design.`, go('physics'), 'All rules pass', clean]] },

  { id: 'coupler', title: 'Google’s trick: a switch between qubits', time: 10, intro: `Two qubits joined by a plain line always talk, also when they should not. In 2018 F. Yan and colleagues proposed a third element between them. Its frequency can be moved by a magnetic flux, and at one setting the two paths between the qubits cancel exactly. Google’s Sycamore and Willow and IBM’s Heron use this idea.

Sources: [Yan et al. 2018](https://arxiv.org/abs/1803.09813), [Google Willow](https://arxiv.org/abs/2408.13687).`, steps: [
    ['Open the pair', `The example has two qubits, a tunable coupler between them and a thin direct line beside it.`, open('tunable-coupler-pair'), 'The coupler pair is open', () => from('tunable-coupler-pair')],
    ['See the switch', `Click the coupler **K1**. The graph on the right shows the interaction against the flux in its loop. It passes through zero at about 0.31 flux quanta: there the coupler is *off*. At zero flux it is *on*, at about 0.8 MHz.

Real chips push the coupler closer to the qubits and reach some 10 MHz for a fast gate. This model stops where its approximation ends.`, go('design'), 'The interaction can be switched off', () => S.analysis?.couplers.some(k => Math.abs(k.off_hz) < 1000)],
    ['Break it', `Delete the direct line between the two qubits and look at the graph again. Without the second path there is nothing to cancel against, and the interaction no longer reaches zero. Undo with Ctrl+Z.`, go('design'), 'The direct line is back', () => S.analysis?.couplers.some(k => k.direct_hz > 0)],
    ['From two to 105', `Open the example **Google Willow** to see the same pattern with 105 qubits. The first build takes some seconds. Then open **Checks**: all shapes still follow the rules.`, open('google-willow-105', 'Open Google Willow'), null, null]] },

  { id: 'ten', title: 'A ten-qubit processor: why chips fail', time: 10, intro: `In 2017 a Chinese team entangled ten superconducting qubits, then a record ([Song et al.](https://arxiv.org/abs/1703.10302)). Their published state had a fidelity of 0.668. You will rebuild a ten-qubit chip and see what makes such devices hard: not the design, but the scatter of the factory.`, steps: [
    ['Open the chip', `Ten qubits, all read through resonators, with neighbours coupled.`, open('ten-qubits'), 'The ten-qubit chip is open', () => from('ten-qubits')],
    ['The scatter', `Open **Device physics**, *Frequencies and yield*. A junction is some 200 nm wide, and its resistance scatters by a few percent. So does the frequency of each qubit. When two neighbours land on the same frequency, or on one of six other bad combinations, their gates fail.

The program makes thousands of virtual chips. Straight from the factory only about one in a hundred works. After tuning each junction with a laser, it is more than four in ten. This is why IBM developed laser tuning ([Hertzberg et al.](https://arxiv.org/abs/2009.00781)).`, go('physics?tab=collisions'), 'The yield is calculated', () => !!S.analysis?.yield_tuned],
    ['Improve it', `Shift the pattern: in the Designer press **Assign frequencies**, enter 5.0 and compare the yield. After laser tuning it rises from about 43 % to 56 %; without tuning it stays near 1 %, because no pattern survives that much scatter. You can also make the qubits flux-tunable. Then they can move out of the way, at the price of one more line each.`, go('design'), 'No collision at the design values', () => S.analysis && S.analysis.qubits.length > 0 && S.analysis.collisions.length === 0],
    ['Measure like a lab', `In the Emulator choose **Lab measurements** and then *GHZ*. It entangles more and more qubits and shows how the quality falls. Each added qubit multiplies in its own errors. Then try *T1* and *Ramsey*: the fit should return the values the design predicts, with a little scatter.`, go('emulator?tab=measure'), null, null]] },

  { id: 'cold', title: 'Temperature: why quantum computers are cold', time: 10, intro: `At room temperature, heat is a thousand times stronger than the photon in a transmon. The chip would be flooded. This lesson warms a finished chip and shows what breaks first, and how a refrigerator prevents it.`, steps: [
    ['Take a chip', `Use IBM’s first cloud chip with five qubits, or any superconducting chip of your own.`, open('ibm-canary-5', 'Open the IBM 5-qubit chip'), 'A chip with transmons is open', () => S.analysis?.qubits.length > 1],
    ['Warm it up', `Open the Emulator, tab **Temperature**. The chip is measured at 15 temperatures.

- Up to about 50 mK almost nothing changes. The remaining errors come from materials.
- Around 100 mK the qubits start in 1 more and more often, because heat fills them.
- Above about 200 mK the metal of the junctions loses its perfection: electron pairs break, and the lifetime falls from tens of microseconds to nanoseconds.`, go('emulator?tab=warm'), null, null],
    ['See it live', `Go to **Programs** and pull the temperature slider while the *GHZ* program runs. The histogram and the arrows follow. Switch single error sources off to see which one does the damage.`, go('emulator?tab=programs&program=ghz'), null, null],
    ['Look at the metal', `The tab **Superconductor** shows why: compare aluminium (critical temperature 1.2 K) with niobium (9.2 K). A resonator of niobium still works at 1 K, a junction of aluminium does not.`, go('emulator?tab=film'), null, null],
    ['Get the heat out', `**Cooling** lists every method, from a heat sink to a dilution refrigerator, and marks those that reach your temperature and remove your heat. Under *Wiring and stages* you see what each cable brings in. *Cool-down* shows how long ten kilograms of copper take.`, go('cooling'), 'Every stage can remove its heat', () => !!S.analysis?.cryostat.fits]] },

  { id: 'spin', title: 'Spin qubits: Intel, QuTech and warmer chips', time: 10, intro: `A single electron under a metal gate has a spin, a tiny magnet that points up or down. Such qubits are a thousand times smaller than transmons and are made with the tools of ordinary chip factories. Intel’s Tunnel Falls has 12 of them ([paper](https://arxiv.org/abs/2410.16583)); QuTech ran programs on six ([Philips et al. 2022](https://arxiv.org/abs/2202.09252)).`, steps: [
    ['Open six spins', `Zoom far in. The whole row of gates is less than a micrometre wide; the rest of the chip is wiring to reach it. Select the array and look at its parameters: gate spacing, how pure the silicon is, and the slope of the small magnet that lets a voltage turn the spin.`, open('qutech-six-spin'), 'A spin array is open', () => has('spin_array')],
    ['Change the silicon', `Natural silicon contains 4.7 % of an atom with its own spin (Si-29), a source of noise. Set *Residual silicon-29* from 800 to 46700 ppm and watch: T2* falls from 6.5 to 1 µs, and the one-qubit gate fails eight times as often. Set it back afterwards.`, go('design'), null, null],
    ['Field', `Spins need a magnetic field to have two separate levels. Set *Magnetic field* to 0 in the chip panel and read the warning. Set it back to 0.4 T.`, go('design'), 'The field is on', () => S.design?.operating.magnetic_field_t > 0.05],
    ['Warm spins', `Open the example **Hot silicon qubits**. It works at 1.1 K, about 70 times warmer than a transmon chip ([Yang et al. 2020](https://arxiv.org/abs/1902.09126)). Look at **Cooling**: at 1.1 K a simple helium system removes some 20 mW, about 2000 times what a dilution refrigerator removes at 15 mK. That is what makes room for control electronics beside the qubits.`, open('hot-spins', 'Open hot silicon qubits'), 'A spin chip above 1 K', () => has('spin_array') && kelvinIs(1, 4)]] },

  { id: 'majorana', title: 'Microsoft Majorana 1: a disputed idea', time: 8, intro: `Microsoft stores a qubit in the *parity* of electrons in thin superconducting wires. If the wires carry so-called Majorana states at their ends, the qubit is spread over the whole wire and local noise cannot touch it. In 2025 Microsoft presented a chip with eight sites ([announcement](https://azure.microsoft.com/en-us/blog/quantum/2025/02/19/microsoft-unveils-majorana-1-the-worlds-first-quantum-processor-powered-by-topological-qubits/)).

**Be careful here.** Many physicists doubt that the published data show Majorana states, and nobody has shown a working topological qubit. The model says what would follow if the physics holds.`, steps: [
    ['Open the chip', `Eight H-shaped devices, each with two wires. Magnetic field 2 T, temperature 50 mK.`, open('microsoft-majorana-1'), 'The chip is open', () => has('tetron')],
    ['Judge it', `Select one device. With a gap of 25 µeV at 50 mK, heat breaks the parity after about 1.5 µs. The wire is short too, so its two ends feel each other. The program therefore predicts useless gates. Protection only exists when the gap is much larger than the heat and the wire much longer than the states at its ends.`, go('design'), null, null],
    ['Ask what it would take', `On one device raise *Topological gap* to 100 µeV. T1 becomes long, but T2 does not. Now set *Topological segment* to 8 µm: T2 jumps to hundreds of microseconds and the gate error falls to about 1 %. Both are needed, and neither has been shown. You have just worked out a goal for the materials people.`, go('design'), 'A device with a T2 above 10 µs', () => S.analysis?.devices.some(d => d.kind === 'tetron' && d.model.t2_s > 1e-5)],
    ['The big plan', `**Whole machine** shows the plan for one million of them. Note how the result depends on the gate error you enter: it is an assumption, not a measurement.`, go('system'), null, null]] },

  { id: 'atoms', title: 'Ions and atoms: qubits that float', time: 8, intro: `Atoms of one kind are all exactly equal, a perfection no factory reaches. Trapped-ion chips hold charged atoms above electrodes. Neutral-atom machines hold them with focused light. The chip is then a stage, not the qubit itself.`, steps: [
    ['An ion chip', `Quantinuum’s H2 is a racetrack for 32 ytterbium ions ([Moses et al. 2023](https://arxiv.org/abs/2305.03828)). The ions are moved to four zones, where lasers act on them. Select a zone: T2 is many seconds, but a gate takes many microseconds, several hundred times longer than on a transmon chip.`, open('quantinuum-h2'), 'An ion trap is open', () => has('ion_trap')],
    ['Why the electrodes are cold', `The metal below the ions makes electric noise that shakes them. In the Emulator pull the temperature slider to room temperature: heating grows from about 1 to 77 kicks per second, and the two-qubit gate fails seven times as often. That is why this chip sits at some 12 K.

Heating also rises steeply when the ion comes closer to the metal ([measurements](https://arxiv.org/abs/1708.03147)). At the same voltage the closer trap is stiffer too, and in this model the two effects cancel. The real limit then is the *Mathieu q* under Device physics: near 0.9 the ion is thrown out.`, go('emulator?tab=programs&program=bell'), null, null],
    ['Everybody talks to everybody', `Run the *GHZ* program. No swaps are needed, because ions can be brought together. Compare *Results* with a transmon chip: fewer errors, but a run takes hundreds of times longer.`, go('emulator?tab=programs&program=ghz'), null, null],
    ['Atoms by the thousand', `Open **6100-atom array** from Caltech ([Manetsch et al. 2024](https://arxiv.org/abs/2403.12021)). Every dot is one atom in a tweezer of light. The mask holds only the marks for the optics.`, open('caltech-6100', 'Open the atom array'), 'An atom array is open', () => has('atom_array')]] },

  { id: 'light', title: 'Photonic chips and the quantum LED', time: 10, intro: `Light hardly notices warmth and travels through ordinary fibre. That makes it the natural link between quantum computers, and some companies compute with it directly. The hard part is to make single photons on demand and not to lose them.

A **quantum LED** is a light-emitting diode with one *quantum dot* inside. Each pulse of current gives at most one pair of photons, and the two are entangled ([Müller et al. 2018](https://pmc.ncbi.nlm.nih.gov/articles/PMC5830408)).`, steps: [
    ['Open the LED', `The diode, a contact for the current, a waveguide and a grating that throws the light up into a fibre.`, open('quantum-led'), 'A quantum LED is open', () => has('photon_source')],
    ['What makes it good', `Select **E1**. *g2(0)* tells how often two photons come instead of one; 0 is perfect. *Entanglement fidelity* depends on the *splitting* of the dot. Change *Fine structure splitting* from 0.3 to 3 µeV: the pairs lose their entanglement, because the two ways to emit can now be told apart.`, go('design'), 'The pairs are entangled (fidelity above 70 %)', () => S.analysis?.devices.some(d => d.kind === 'photon_source' && d.part.values.some(v => /fidelity/i.test(v.label) && v.value > 0.7))],
    ['Follow the light', `In the Emulator, tab **Light**, you see where photons get lost, and the famous test of two photons on a beam splitter. The dip is shallow here, because at 20 K vibrations blur the light. Set the temperature of the chip to 4 K and *Purcell factor* to 5 and look again.`, go('emulator?tab=light'), null, null],
    ['A computer made of light', `**PsiQuantum Omega** has sources, a mesh of interferometers and detectors on one chip ([PsiQuantum](https://www.psiquantum.com/technology)). Click an interferometer and switch *Electro-optic shifter* off: then the phase is set by a heater, and glass near absolute zero does not react to heat. The Cooling page shows what that would cost.`, open('psiquantum-omega', 'Open Omega'), 'The interferometers use electro-optic shifters', () => { const x = S.design?.components.filter(c => c.kind === 'mzi') || []; return x.length > 0 && x.every(c => param(c, 'electro_optic') >= 0.5); }]] },

  { id: 'hybrid', title: 'A hybrid chip with a RISC-V processor', time: 15, intro: `Today every qubit is connected to electronics in a rack outside. That does not work for a million qubits. The answer is to put the controller into the refrigerator, next to the qubits. A small RISC-V processor fits: it is free, simple and needs little power. Researchers in Delft have shown one that runs at 4 K ([TU Delft](https://repository.tudelft.nl/record/uuid:850b5202-cc33-4008-8996-b5f93a522381)).

An Arm core would sit in the same place. Arm designs need a licence, so this program emulates the open RISC-V instructions only.`, steps: [
    ['Open the module', `One package at 1.1 K with eight spin qubits, two readout resonators, the processor **U1**, a pulse generator **V1**, a digitizer **H1**, and a quantum LED as a light link to the next module. No one has built all of this together. It is a concept to learn from.`, open('riscv-hybrid-module'), 'A chip with a control processor is open', () => has('control_cpu')],
    ['Mind the heat', `Click U1. Raise *Clock* to 600 MHz and see the power. Then open **Cooling**: the refrigerator must remove all of it at 1.1 K. Set the clock back to 200 MHz.`, go('cooling'), 'A standard refrigerator removes the heat', () => has('control_cpu') && !!S.analysis?.cooling.choice],
    ['Program it', `In the Emulator open **Controller**. *Active reset* reads a qubit and, if it is 1, turns it back. Read the program line by line:

\`\`\`
      li   a0, 0          # number of tries
      q.h  q0             # random state
try:  q.meas t0, q0       # read the qubit into register t0
      beqz t0, done       # is it 0? finished
      q.x  q0             # otherwise turn it
      addi a0, a0, 1
\`\`\`

The time line below the result shows each pulse and the pause in which the processor thinks. Because it sits beside the qubit, that pause is some 10 ns. A signal to a rack and back takes longer than this through the cable alone.`, go('emulator?tab=control'), null, null],
    ['Write your own', `Change the program: prepare **1** instead of 0. Hint: jump back while the answer is 0, so replace \`beqz\` by \`bnez\`. You can use loops, additions and all branches; the instructions are listed under the program.`, go('emulator?tab=control'), null, null],
    ['Build your own hybrid', `Make a **New chip**, *Empty chip, any technology*, and combine parts. The groups in the palette open with a click. Two rules save time: pins only connect when both carry the same thing (current, light or ions), and every part shows a warning when the chip is too warm or the field is wrong for it.`, ['New chip', newProject], 'A chip with parts from two or more technologies', () => S.lib && S.design && new Set(S.design.components.map(c => S.lib.components.find(e => e.kind === c.kind).modality).filter(m => m !== 'support')).size > 1]] },

  { id: 'scale', title: '100,000 qubits: planning a machine', time: 10, intro: `IBM and the universities of Tokyo and Chicago want to build a machine with 100,000 qubits ([IBM, 2023](https://newsroom.ibm.com/2023-05-21-IBM-Launches-100-Million-Partnership-with-Global-Universities-to-Develop-Novel-Technologies-Towards-a-100,000-Qubit-Quantum-Centric-Supercomputer)). No single chip can hold them. You plan one tile, and how many tiles, cables and refrigerators the machine takes.`, steps: [
    ['Open the tile', `The example is a chip of 120 qubits with a plan for 100,000 behind it.`, open('hundred-thousand'), 'A machine plan is open', () => !!S.design?.system],
    ['Read the plan', `**Whole machine** shows hundreds of chips and refrigerators. The qubits are not the end product: errors must be corrected all the time, so several hundred physical qubits together make one good *logical* qubit. From 100,000 you get fewer than 200.`, go('system'), null, null],
    ['Turn the screws', `Change one thing at a time:

- *Two-qubit gate error* from 0.001 to 0.0005. The code gets smaller, and you go from 173 to 296 logical qubits. Doubling the hardware instead gives 346, but also twice as many refrigerators.
- *Wiring* from control chips to *every line from room temperature*. Look at the number of lines, then at the heat.
- *Gate error* to 0.012. Above about 1 % error correction makes things worse, and the machine is useless at any size.`, go('system'), 'Your gates are good enough for error correction', () => !!S.analysis?.scale?.logical_qubits],
    ['Test the tile', `The tile must still be a chip that can be made. Check its rules and its cooling, as in the first lessons.`, go('checks'), 'The tile passes all rules', () => !!S.design?.system && clean()]] },

  { id: 'fab', title: 'From the screen to the factory', time: 12, intro: `A layout that passes the demonstration rules is not yet an order. This lesson shows what a foundry needs, what the program gives you, and what stays your job. University and commercial foundries offer shared runs for small numbers of chips.`, steps: [
    ['Get the process file', `Every foundry has its own layers, minimum widths and material values. After signing an agreement you receive a *design kit*. Enter its numbers in a copy of the demonstration process: **Process**, *Export file*, edit, *Import process*. Set \`kind\` to \`authorized\` and fill in \`authorization\`.

Import matters: rules, junction sizes, losses and frequencies all follow from this file.`, go('process'), null, null],
    ['Test structures', `The factory cannot measure a qubit at room temperature, but it can measure the resistance of test junctions. Place one **Junction test array** and at least three **Alignment marks** on each die. The package lists the resistance each should have.`, go('design'), 'The chip has a junction test array', () => has('jj_test')],
    ['Export for review', `The package holds the mask file, layer table, junction and pad lists, wafer map, process steps, expected resonator response for the network analyser, and \`chip.sqc\` to open the design again. \`manifest.json\` has a checksum of every file, so nobody can mix up versions.`, go('fabrication'), 'No open errors', clean],
    ['Sign off', `Switch *Stage* to *Approved for submission*. The program now asks for the run number, the checksum of the foundry’s own rule deck and a reference to your approval, and refuses while a condition is open. It never sends anything: you hand the package over yourself.

Before you do, run the foundry’s rule deck and a full electromagnetic simulation. The numbers here are estimates from simplified fields, good enough to choose a design, not to replace these two steps.`, go('fabrication'), null, null],
    ['When the chips return', `Measure in this order: junction resistance at room temperature, resonator frequencies when cold, then qubit frequency, T1 and T2. The tab **Lab measurements** shows what each curve should look like. Put your measured losses into the process file, and the next prediction is yours, not a demonstration.`, go('emulator?tab=measure'), null, null]] },

  { id: 'sqc', title: 'The .sqc file: share and script your chips', time: 5, intro: `A \`.sqc\` file holds a whole chip: the design, the process it was made for, and where it comes from. It is plain JSON, so any program and any AI assistant can read and write it.`, steps: [
    ['Export', `On **Projects**, open the menu of a chip and choose *Export as .sqc*. Open the file in a text editor. Each part is one entry:

\`\`\`
{ "id": "Q1", "kind": "xmon", "x": 1500, "y": 1500, "rot": 0,
  "params": { "f01_ghz": 5.1 } }
\`\`\`

Positions are in micrometres. A parameter that is missing has its default value; **Components** lists all of them.`, go('projects'), null, null],
    ['Change it outside', `Edit a frequency in the file and load it with *Open .sqc file*. Mistakes are reported with the name of the part, and nothing is opened by halves.`, go('projects'), null, null],
    ['Without the window', `The same program works from the command line, for scripts and tests:

\`\`\`
sansqrit-chip examples ibm-canary-5
sansqrit-chip check ibm-canary-5.sqc
sansqrit-chip emulate ibm-canary-5.sqc ghz --shots 5000
sansqrit-chip export ibm-canary-5.sqc package.zip
\`\`\``, null, null, null]] },
];

const KEY = 'sq.chip.lesson';
export function learn(root, query) {
  let id = query.get('l') || localStorage.getItem(KEY) || LESSONS[0].id;
  const toc = h('nav', { class: 'cd-toc', 'aria-label': 'Lessons' }), text = h('article', { class: 'cd-read' });
  let checks = [];
  page(root, 'Tutorials', `${LESSONS.length} lessons, each with a real chip`, null, h('div', { class: 'page-scroll' }, h('div', { class: 'cd-lesson' }, toc, text)));
  const md = (s) => { const e = markdown(s); if (e instanceof Node) return e; const d = h('div'); d.innerHTML = e; return d; };
  const drawToc = () => mount(toc, LESSONS.map((l, i) => h('button', { type: 'button', class: l.id === id && 'active', 'aria-current': l.id === id ? 'page' : null, onclick: () => { id = l.id; draw(true); } }, h('span', { class: 'no' }, i + 1), h('span', l.title, h('div', { class: 'small muted', style: 'font-weight:400' }, `${l.time} minutes`)))));
  const look = () => checks.forEach(([el, words, f]) => { let ok = false; try { ok = !!f(); } catch { /* nothing open yet */ } el.className = 'cd-check' + (ok ? ' ok' : ''); mount(el, icon(ok ? 'check' : 'dot'), h('span', words + (ok ? '' : ': not yet'))); });
  function draw(top) {
    const n = Math.max(0, LESSONS.findIndex(l => l.id === id)), l = LESSONS[n], next = LESSONS[n + 1];
    localStorage.setItem(KEY, l.id); id = l.id; checks = []; drawToc();
    mount(text, h('h2', l.title), md(l.intro), l.steps.map(([title, body, act, words, f], i) => {
      const c = words ? h('div') : null; if (c) checks.push([c, words, f]);
      return h('section', { class: 'cd-step' }, h('h3', `${i + 1}. ${title}`), md(body), act ? h('div', { class: 'row' }, btn(act[0], { onClick: async (e) => { const b = e.currentTarget; b.disabled = true; try { await act[1](); } catch (x) { toast(x.message, 'err', 6000); } b.disabled = false; } })) : null, c);
    }), h('div', { class: 'cd-step row' }, next ? btn('Next: ' + next.title, { kind: 'primary', onClick: () => { id = next.id; draw(true); } }) : btn('Make your own chip', { kind: 'primary', onClick: newProject })));
    look(); if (top) root.querySelector('.page-scroll').scrollTop = 0;
  }
  draw();
  return on(look);
}

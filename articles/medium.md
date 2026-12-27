# I wanted to draw a quantum chip in the browser, so I made a tool for it

*What a free, open-source chip designer taught me about why qubits die young. Design and development: Karthik V.*

Most of us meet quantum computers as code. You write a few gates, press run, and a histogram comes back. I kept wondering about the thing underneath. Someone has to draw that chip. How wide is the metal? Where does the wire go? What happens if you move a qubit half a millimetre to the left?

So I designed and developed Sansqrit Chip, a program where you drag qubits onto a piece of silicon, wire them up, and see what physics says about the result. I had a lot of help from Claude, an AI assistant, which wrote much of the code and helped draft this article. The program is free, the source is on [GitHub](https://github.com/sansqrit/Sansqritchipdesign), and it runs on your own computer.

![Drawing a two-qubit chip. The white cross is a qubit, the snake above it is what reads it.](../docs/images/designer.jpg)

## A qubit is a drawing

Here is the part that surprised me. A superconducting qubit is mostly a shape. You take a thin sheet of aluminium on silicon, etch a cross-shaped gap into it, and the island left in the middle is one side of a capacitor. Then you connect the island to the rest of the metal through a tiny sandwich of aluminium, oxide and aluminium, about 170 nanometres wide. That is the Josephson junction. Together they ring at around 5 GHz, close to one of the bands your home Wi-Fi uses.

Change the shape and you change the qubit. Longer arms mean more capacitance. A wider gap changes how much energy is lost. The line next to it decides how strongly you can push it around, and how quickly it forgets.

![A qubit and its neighbours, simplified.](diagrams/3-anatomy.png)

Every qubit needs company. There's a folded line above it, the resonator, whose pitch shifts slightly depending on whether the qubit is in 0 or 1. That is how you read it. A drive line brings in the pulses. A coupler leads to the next qubit. All of these have to be there, and every one of them also gives the qubit a way to lose its energy.

## Fixing one problem uncovers the next

I'll give you the example that made this click for me.

In a small two-qubit design, the program predicts that the first qubit holds its energy for about 26 microseconds. It also lists the reasons. The worst offender is the dirty layer on the metal surfaces. If that were the only loss, the qubit would last 62 microseconds.

The textbook cure is a wider gap around the cross, so that less of the electric field sits in the dirt. I widened it from 24 to 34 micrometres. The surface limit improved nicely, from 62 to 82 microseconds.

The qubit's actual lifetime went from 26.1 to 26.6.

That's it. Half a microsecond. The bigger cross now sat closer to its own readout resonator, and energy leaked out that way instead. That limit fell from 80 to 58 microseconds. I had fixed one leak and opened another.

![What limits the first qubit, before the change.](../docs/images/physics.jpg)

You can read about trade-offs like this for a week. Watching the number refuse to move is quicker.

## What happens after you let go of the mouse

When you drop a part on the chip, a chain of steps runs. The program works out the exact shape, solves for its capacitance, and picks the junction size that gives the frequency you asked for. It routes the wires and adds small metal bridges over them. Then it turns everything into polygons and checks them.

![Eight steps from a design file to a mask file.](diagrams/2-pipeline.png)

I'm fond of one decision here. The design file is the only thing that gets saved. The masks, reports and pictures are all worked out from it, every time, and the same design always gives exactly the same files. If two people argue about which version went to the factory, they can compare a checksum and stop arguing.

Under the hood it's six Rust packages and a browser interface in plain JavaScript.

![The parts of the program and what depends on what.](diagrams/1-architecture.png)

The packages only depend downwards. The physics part knows nothing about files or web pages. You give it numbers in SI units and it gives you numbers back, which makes it easy to test against a published result.

## Running a program on a chip that doesn't exist

Drawing is half the fun. The other half is running something on your drawing.

You can type a quantum program in OpenQASM and run it on the chip you just made. There is no "noise level" slider. The errors follow from your shapes, your materials and your temperature.

![Where the errors come from.](diagrams/5-noise.png)

I tried the usual party trick, a five-qubit GHZ state, on a chip modelled after IBM's early five-qubit layout. A perfect machine would answer 00000 or 11111, half and half. The predicted fidelity was 89 percent. The program also says where the rest went: mostly the two-qubit gates, then time spent waiting, then the readout.

![A five-qubit GHZ state with noise.](../docs/images/emulator.jpg)

Two of those gates weren't even in my program. The qubits I wanted to connect weren't neighbours, so the emulator had to swap their states first, and swaps are expensive. Nothing explains the value of a good layout like paying for a bad one.

## The cold part

Why the giant golden chandelier? Because a 5 GHz photon carries very little energy, about as much as heat does at a quarter of a degree above absolute zero. Any warmer and your zeros turn into ones on their own. The chip sits at around 0.015 kelvin.

The awkward bit is that every control wire runs from that cold plate up to a warm room, and heat travels down it as noise. So the signal is made much stronger than needed and then weakened on the way down, stage by stage.

![The stages of the refrigerator and how much each one weakens the signal.](diagrams/4-fridge.png)

In the program you can warm the chip up and watch the lifetimes and the entanglement go. It costs nothing, and nobody's refrigerator gets hurt.

## More than one kind of qubit

IBM and Google use superconducting circuits. Others use single electrons in silicon, floating ions, atoms held by lasers, defects in diamond, or light. I wanted all of them in one place, so the palette has 29 parts from eight technologies, including a RISC-V processor block for control.

There are also 31 example chips to open and take apart, from IBM's five-qubit layout to Google's Willow and Microsoft's disputed Majorana 1.

![Some of the example chips.](../docs/images/examples.jpg)

Please read this bit: **those examples are estimates, not the real chips.** Companies don't publish their mask files. I followed what is public, such as the number of qubits, how they are arranged and which method they use. The shapes and wiring are my program's own. None of these companies has looked at or approved any of it. Each example lists its sources and what is different.

## Borrowing good ideas

After the first version was done, I compared it with [EDA-Q](https://github.com/Q-transmon-xmon/EDA-Q), an open-source chip designer whose contributors include the Chinese Academy of Sciences and several universities and companies. It could do things mine couldn't. So I took the ideas, not the code, and had them written fresh.

You can now paste a quantum program and get a chip arranged for it. For one small program with six qubits, the plain grid needed five extra swaps and the arranged chip needed none. You can bring in a shape from your own mask file. And you can lay a second chip face down over the first, eight micrometres away, and see how much that changes everything underneath.

![A chip arranged for a six-qubit program, with a second chip over it.](../docs/images/flip-chip.jpg)

There is also a small Python package, for people who would rather write a loop than drag a box. EDA-Q still has more superconducting shapes than mine. I wrote down [what each one does better](https://github.com/sansqrit/Sansqritchipdesign/blob/main/docs/COMPARISON_EDA-Q.md).

## How do I know the numbers are any good?

Partly by asking other programs. The qubit frequencies agree with scqubits, a Python package used by researchers. The noisy simulation agrees with QuTiP. A separate field calculation gives the same capacitance for the cross-shaped qubit to within a quarter of a percent, and for the newer shapes to within four percent.

The most useful check was the one that failed. When the masks went through KLayout, an established layout tool, it found thin cracks in some of the newer parts, places where a curved light guide met another shape and left a sliver nobody could manufacture. My own checker had missed them. Now it looks for them.

And here is what I can't tell you. No chip designed with this program has been made and measured. The lifetimes depend on how clean a factory's metal is, and I used typical published values. Treat them as a way to compare two designs, not as a promise. The models for ions, atoms, spins and light are simpler still. They're good for planning and for learning.

It also won't give you a chip that's ready to order. A real factory has its own confidential rules, and you'd need its process file, its checks and a full simulation of the package. The program refuses to mark a chip as approved without them. I think that's the right behaviour.

## Try it

You need Rust installed. Then:

```
git clone https://github.com/sansqrit/Sansqritchipdesign.git
```

On Windows, double-click `start.cmd` in the new folder. On Linux or a Mac, run `sh start.sh`. The first build takes a few minutes, then your browser opens. I've only run the full program on Windows so far, so if you try it elsewhere, I'd like to hear how it goes.

Open **Tutorials** and take the first one. In about five minutes you'll have a five-qubit chip and know which of its parts is letting it down.

If you work with real qubits and something looks wrong to you, please open an issue. I'd rather be corrected than polite.

**Karthik V** designed and developed Sansqrit Chip. The code is under the Apache 2.0 licence. The example designs, plus 135 questions and answers about chip design, are on [Hugging Face](https://huggingface.co/datasets/sansqrit/sansqrit-chip-design).

## References

1. J. Koch et al., [Charge insensitive qubit design derived from the Cooper pair box](https://arxiv.org/abs/cond-mat/0703002), 2007. The transmon.
2. M. Göppl et al., [Coplanar waveguide resonators for circuit quantum electrodynamics](https://arxiv.org/abs/0807.4094), 2008. The lines and resonators.
3. S. Krinner et al., [Engineering cryogenic setups for 100-qubit scale superconducting circuit systems](https://arxiv.org/abs/1806.07862), 2018. The refrigerator.
4. J. B. Hertzberg et al., [Laser-annealing Josephson junctions for yielding scaled-up superconducting quantum processors](https://arxiv.org/abs/2009.00781), 2020. Why frequencies collide.
5. F. Yan et al., [A tunable coupling scheme for implementing high-fidelity two-qubit gates](https://arxiv.org/abs/1803.09813), 2018.
6. P. Groszkowski and J. Koch, [Scqubits: a Python package for superconducting qubits](https://arxiv.org/abs/2107.08552), 2021.
7. J. R. Johansson et al., [QuTiP: an open-source Python framework for the dynamics of open quantum systems](https://arxiv.org/abs/1110.0573), 2011.
8. [KLayout](https://www.klayout.de), layout viewer and editor.
9. Sources of the example chips: [examples/README.md](https://github.com/sansqrit/Sansqritchipdesign/blob/main/examples/README.md)

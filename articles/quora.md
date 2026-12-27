# Quora answers

Two answers for two questions that people ask. Search Quora for the question or a close one, and paste only the text under it.
Add the picture named at the end with Quora's image button.

---

## How are quantum computer chips designed?

I develop an open-source tool for this. I'll describe superconducting chips, the kind IBM and Google use.

The odd thing is that you mostly design shapes. The chip is a thin sheet of metal on silicon with grooves cut into it. An island of metal in the middle of a groove acts as a capacitor. A tiny junction, under 200 nanometres wide, connects it to the rest. The two together ring at about 5 GHz, and that is your qubit.

The work goes roughly like this:

1. Decide how the qubits are arranged, and which ones are neighbours. More neighbours make programs shorter, but they also make it harder to keep qubits from disturbing each other.
2. Give each qubit its own frequency. Two neighbours at the same frequency interfere.
3. Draw the shapes and calculate their capacitance. This tells you how large the junction has to be.
4. Add what each qubit needs: a line for control pulses and a resonator to read it.
5. Work out how long the qubit keeps its state, and what limits it. Then change the drawing and go back to step 3. You will do this many times.
6. Check the drawing against the factory's rules, such as the smallest gap it can etch, and simulate the chip inside its package.
7. Send the mask file, a format called GDSII, to the factory.

Step 5 is where the real work is. In one of my test designs I widened the gap around a qubit to cut the loss on its surface. That loss got a third better, but the calculated lifetime rose only from 26.1 to 26.6 microseconds, because the larger shape leaked more energy into its readout line.

Then comes the factory. Junctions never come out exactly as drawn. A few percent of error shifts the frequency enough for neighbours to collide, so on large chips many copies are unusable unless they are corrected afterwards. Hertzberg and colleagues at IBM describe doing this with a laser: https://arxiv.org/abs/2009.00781

Other kinds of qubits need quite different chips. Electrons in silicon sit under gates like those of a transistor. Trapped ions float above a chip that only holds and moves them.

If you want to try it, mine is called Sansqrit Chip. It's free: https://github.com/sansqrit/Sansqritchipdesign. Quantum Metal and KQCircuits are established open-source tools that are worth a look too.

Karthik V, designer and developer of Sansqrit Chip. I used an AI assistant to help write this answer.

(Picture: diagrams/3-anatomy.png)

---

## Is there free software to design quantum chips?

Yes, several. Which one suits you depends on what you want to do.

Quantum Metal, which used to be called Qiskit Metal, is a Python library for superconducting chips. You describe the chip in code and connect it to simulation programs. https://pypi.org/project/quantum-metal

KQCircuits comes from the company IQM and builds on the layout editor KLayout. It's also Python. https://github.com/iqm-finland/KQCircuits

EDA-Q covers superconducting chips with a large library of shapes, in Python and with a desktop program. Its contributors include the Chinese Academy of Sciences, Zhejiang University and Origin Quantum. https://github.com/Q-transmon-xmon/EDA-Q

KLayout is the general tool for viewing and checking chip layouts. You'll want it whatever else you use. https://www.klayout.de

scqubits calculates the energy levels of superconducting qubits, which helps before you draw anything. https://github.com/scqubits/scqubits

Palace, from Amazon, simulates the electromagnetic fields in detail. https://github.com/awslabs/palace

I also have one of my own to mention, so weigh this accordingly. Sansqrit Chip lets you drag parts onto a chip in the browser without writing code. It predicts the behaviour from the shapes and runs small quantum programs with the resulting noise. It can also arrange a chip for a program you paste in, and there's a Python package. Several of its newer features were inspired by EDA-Q. It covers other kinds of qubits as well, with simpler models. https://github.com/sansqrit/Sansqritchipdesign

It's young. No chip made with it has been fabricated, and I've only run it on Windows. For research that has to stand up to review, I'd start with the established tools and use mine to learn or to try out an idea quickly.

None of these replaces a factory's own design rules. You get those from the factory, usually after signing an agreement.

Karthik V, designer and developer of Sansqrit Chip. I used an AI assistant to help write this answer.

(Picture: docs/images/designer.jpg in the project)

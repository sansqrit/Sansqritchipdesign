"""Run with: python -m unittest discover python/tests   (needs a built sansqrit-chip)"""
import sys
import tempfile
import unittest
import zipfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from sansqrit_chip import Chip, ChipError, library, sweep  # noqa: E402


def pair():
    chip = Chip("Pair of qubits", 5000, 4000)
    a = chip.add("xmon", 1900, 2000, f01_ghz=4.9)
    b = chip.add("xmon", 3000, 2000, f01_ghz=5.05)
    chip.connect(a["e"], b["w"])
    return chip


class Build(unittest.TestCase):
    def test_pair(self):
        chip = pair()
        self.assertEqual(chip.check()["errors"], 0)
        a = chip.analyze()
        self.assertEqual([q["id"] for q in a["qubits"]], ["Q1", "Q2"])
        self.assertAlmostEqual(a["qubits"][0]["f01_hz"] / 1e9, 4.9, places=2)
        self.assertTrue(1e6 < abs(a["couplings"][0]["j_hz"]) < 20e6)
        self.assertEqual(len(chip.circuit()["parts"]), 2)
        self.assertGreater(chip.emulate("bell", shots=200)["outcome"]["fidelity"], 0.3)

    def test_mistakes_are_named(self):
        chip = pair()
        for wrong in (lambda: chip.add("xmon", 0, 0, colour=1), lambda: chip.add("xmon", 0, 0, f01_ghz=99), lambda: chip.add("brick", 0, 0),
                      lambda: chip["Q1"]["up"], lambda: chip["Q9"], lambda: chip.add("xmon", 0, 0, id="Q1"), lambda: Chip("x", process="none")):
            with self.assertRaises(ChipError):
                wrong()
        chip.connect(("Q1", "e"), ("Q2", "n"))
        with self.assertRaises(ChipError):
            chip.analyze()

    def test_files(self):
        with tempfile.TemporaryDirectory() as t:
            chip, f = pair(), Path(t) / "a.sqc"
            chip.save(f)
            self.assertEqual(Chip.load(f).design, chip.design)
            chip.export(Path(t) / "a.zip")
            chip.netlist(Path(t) / "a.cir")
            chip.palace("Q1", Path(t) / "p.zip", 8)
            self.assertIn("layout.gds", zipfile.ZipFile(Path(t) / "a.zip").namelist())
            self.assertTrue((Path(t) / "a.cir").read_text(encoding="utf-8").endswith(".end\n"))
            self.assertIn("Q1.msh", zipfile.ZipFile(Path(t) / "p.zip").namelist())
            # the mask of the chip itself, read back as a shape
            zipfile.ZipFile(Path(t) / "a.zip").extract("layout.gds", t)
            big = Chip("frame", 12000, 12000)
            s = big.add_shape(Path(t) / "layout.gds", 1, 6000, 6000)
            self.assertEqual((s.kind, s.id), ("shape", "S1"))

    def test_sweep_leaves_the_chip_alone(self):
        chip = pair()
        r = sweep(chip, "Q1", "f01_ghz", [4.8, 4.95], lambda c: c.analyze()["couplings"][0]["detuning_hz"])
        self.assertLess(r[0][1], r[1][1])
        self.assertEqual(chip["Q1"].params["f01_ghz"], 4.9)

    def test_lattices_programs_and_facing_chips(self):
        chip = Chip.lattice("grid", 4)
        chip.flip_chip(margin_um=300)
        self.assertEqual(chip.check()["errors"], 0)
        made, report = Chip.for_program("qubit[4] q; cx q[0],q[3]; cx q[3],q[1]; cx q[1],q[2];")
        self.assertEqual(report["swaps"], 0)
        self.assertEqual(sum(p.kind == "xmon" for p in made.parts), 4)
        self.assertIn("concentric", library())


if __name__ == "__main__":
    unittest.main()

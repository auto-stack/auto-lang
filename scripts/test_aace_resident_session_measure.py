import tempfile
import unittest
from pathlib import Path

from scripts.aace_resident_session_measure import dir_bytes, plan858_p90, snapshot_tree


class TestAaceResidentSessionMeasure(unittest.TestCase):
    def test_plan858_p90_formula_10_samples(self) -> None:
        # 10 items -> 1-indexed 10 - floor(10/10) = 9th smallest item (index 8).
        samples = [100.0, 200.0, 300.0, 400.0, 500.0, 600.0, 700.0, 800.0, 1950.0, 2500.0]
        self.assertEqual(plan858_p90(samples), 1950.0)

    def test_plan858_p90_formula_12_samples(self) -> None:
        # 12 items -> 1-indexed 12 - floor(12/10) = 11th smallest item (index 10).
        samples = [float(i * 10) for i in range(1, 13)]
        self.assertEqual(plan858_p90(samples), 110.0)

    def test_snapshot_tree_excludes_tmp_and_l4_link(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            root = Path(td)
            (root / "l1-parse").mkdir()
            (root / "tmp").mkdir()
            (root / "l4-link").mkdir()
            (root / "l1-parse" / "a.ast1").write_bytes(b"hello")
            (root / "tmp" / "scratch").write_bytes(b"ignore")
            (root / "l4-link" / "00.o").write_bytes(b"ignore")
            snap = snapshot_tree(root)
            self.assertEqual(list(snap.keys()), ["l1-parse/a.ast1"])
            self.assertEqual(dir_bytes(root), 5)


if __name__ == "__main__":
    unittest.main()

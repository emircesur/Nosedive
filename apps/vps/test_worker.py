import runpy
import tempfile
import unittest
from pathlib import Path

run = runpy.run_path(str(Path(__file__).with_name("nosedive-worker")))["run"]


class Worker(unittest.TestCase):
    def test_separate_grants(self):
        with tempfile.TemporaryDirectory() as name:
            home = Path(name)
            grants = ["pip.status", "dash.report"]
            self.assertTrue(run(dict(role="pip", action="status"), home, grants)["ok"])
            self.assertFalse((home / ".nosedive").exists())
            for role, action in [("pip", "report"), ("sage", "status"), ("dash", "exec"), ("poppy", "status"), ("echo", "status")]:
                with self.assertRaises(ValueError):
                    run(dict(role=role, action=action), home, grants)
            for role in ("poppy", "echo"):
                self.assertTrue(run(dict(role=role, action="status"), home, [role + ".status"])["ok"])
            run(dict(role="dash", action="report"), home, grants)
            self.assertEqual(len(list(home.rglob("*.json"))), 1)


if __name__ == "__main__":
    unittest.main()

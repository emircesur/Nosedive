import runpy
import tempfile
import time
import unittest
from pathlib import Path

worker = runpy.run_path(str(Path(__file__).with_name("nosedive-worker")))
run=worker["run"]


class Worker(unittest.TestCase):
    def test_schedules(self):
        with tempfile.TemporaryDirectory() as name:
            role = "bot-" + "b"*32
            home = Path(name)
            when = int(time.time())+120
            req = dict(role=role, action="schedule", at=when, period=86400)
            grants = [role+".schedule", role+".report"]
            for bad in [dict(req, period=1), dict(req, role="nose"), dict(req, shell="echo")]:
                with self.assertRaises(ValueError):
                    run(bad, home, grants)
            with self.assertRaises(ValueError):
                run(req, home, grants[:1])
            run(req, home, grants)
            inspect = dict(role=role, action="inspect")
            worker["tick"](home, grants[:1], when)
            worker["tick"](home, grants, when-1)
            self.assertEqual(run(inspect, home, grants)["last"], 0)
            for _ in range(2):
                worker["tick"](home, grants, when+86401)
            self.assertEqual(len(list(home.rglob("*.json"))), 1)
            self.assertEqual(run(inspect, home, grants)["at"], when+172800)
            self.assertEqual(run(dict(role=role, action="cancel"), home, grants)["at"], 0)
            run(dict(req, period=0), home, grants)
            worker["tick"](home, grants, when)
            self.assertEqual(run(inspect, home, grants)["at"], 0)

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

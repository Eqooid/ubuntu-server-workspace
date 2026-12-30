import tempfile
import unittest
from fractions import Fraction
from pathlib import Path

from analysis import compare, cpu_percent, limit, positive_changes, read_window, stats


class Accounting(unittest.TestCase):
    def test_counter_identity_and_reaped_children(self):
        first = dict(pid="42", start_ticks="3", role="foot", ticks="0", waited_ticks="5")
        last = dict(first, ticks="1", waited_ticks="7")
        self.assertEqual(cpu_percent([first], [last], 2_000_000_000, 100), Fraction(3, 2))
        for item in (dict(last, start_ticks="4"), dict(last, waited_ticks="3")):
            self.assertIsNone(cpu_percent([first], [item], 2_000_000_000, 100))
        self.assertIsNone(cpu_percent([first], [], 1, 100))

    def test_service_identity_and_missing_counters(self):
        self.assertEqual(positive_changes({1: 7, 2: 8, 3: None}, {1: 10, 2: 1, 4: 2}),
                         {1: 3, 2: 0, 3: None, 4: None})

    def test_unrounded_gates_and_statistics(self):
        self.assertEqual(limit(300_000_000, 300_000_000, True), "FAIL")
        self.assertEqual(limit(Fraction(899_999_999, 3), 300_000_000, True), "PASS")
        self.assertEqual(limit(1, 1, True), "FAIL")
        self.assertEqual(limit(0, 1, False), "UNVERIFIED")
        self.assertEqual(stats([None, *range(1, 21)])["p95"], 19)
        self.assertEqual(stats([None, 1, 2])["median"], 1.5)

    def test_full_series_with_denied_and_skipped_samples(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory)
            (path / "environment.txt").write_text("clock_ticks_per_s=100\n")
            samples = "sample_index,elapsed_ms,valid\n" + "".join(
                f"{i},{i * 1000},1\n" for i in range(1, 301))
            (path / "samples.csv").write_text(samples)

            def fixture(graphical, denied=False):
                with (path / "native.csv").open("w") as f:
                    f.write("index,elapsed_ns,group,role,pid,start_ticks,parent,ticks,waited_ticks,"
                            "pss_kib,rss_kib,scope_usec,unreadable,swap_in,swap_out\n")
                    for i in range(301):
                        prefix = f"{i},{i * 1_000_000_000},"
                        f.write(prefix + f"scan,ok,,,,,,,,{i},0,0,0\n")
                        for n, role in enumerate(("bus", "logind", "manager", "udev")):
                            value = "" if denied and n == 1 else 10 + int(graphical)
                            f.write(prefix + f"shared,{role},{n},10,1,0,0,{value},30,,,,\n")
                        if graphical:
                            for n, role in enumerate(("supervisor", "sway", "home", "foot", "shell")):
                                f.write(prefix + f"session,{role},{n+5},20,5,{i if n == 1 else 0},0,10,40,,,,\n")

            fixture(False)
            baseline = read_window(path)
            fixture(True)
            report = compare(path, baseline, "D1")
            self.assertEqual(report["observed_mean_bytes"], 54 * 1024)
            self.assertEqual(report["memory_screen"], "PASS")
            self.assertEqual(report["cpu_screen"], "FAIL")
            fixture(True, True)
            self.assertEqual(compare(path, baseline, "D1")["memory_screen"], "UNVERIFIED")
            (path / "samples.csv").write_text(samples.replace("2,2000,1\n", ""))
            report = compare(path, baseline, "D1")
            self.assertEqual((report["missed"], report["cpu_screen"]), (1, "UNVERIFIED"))

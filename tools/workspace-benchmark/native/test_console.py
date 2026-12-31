"""No compositor, terminal or VT is opened by these fixtures."""

import json
import tempfile
import unittest
from pathlib import Path
from unittest.mock import Mock, patch

import console


class LocalDriver(unittest.TestCase):
    def test_cold_sway_can_retry_the_first_ipc_query(self):
        session = Mock(pid=41)
        session.poll.return_value = None
        path = Mock()
        with patch.object(Path, "resolve", return_value=Path("/usr/bin/sway")), \
             patch("console.ipc", side_effect=[TimeoutError(), ["default"]]) as ipc:
            self.assertIsNone(console.ready_peer(session, path))
            self.assertEqual(console.ready_peer(session, path), (path, 41))
            self.assertEqual(ipc.call_count, 2)
            session.poll.return_value = 1
            with self.assertRaises(RuntimeError):
                console.ready_peer(session, path)
            self.assertEqual(ipc.call_count, 2)

    def test_refuse_remote_before_start(self):
        with patch.dict("os.environ", SSH_CONNECTION="present"), \
             patch("os.isatty", return_value=True), \
             patch("os.tcgetpgrp", return_value=console.os.getpgrp()), \
             patch("subprocess.Popen") as launch:
            with self.assertRaises(RuntimeError):
                console.run(Path("/unused"), "D1", console.os.getppid())
            launch.assert_not_called()

    def test_cleanup_rejects_residue_or_changed_service(self):
        clean = dict(gui=[], artifacts=[], surviving=[], console=1, services=2, reservation=True)
        console.verify(clean, clean)
        for key, value in dict(gui=[1], artifacts=["socket"], surviving=["shell"],
                               console=2, services=3, reservation=False).items():
            with self.assertRaises(RuntimeError):
                console.verify(dict(clean, **{key: value}), clean)

    def test_home_and_terminal_tree(self):
        home = dict(app_id="org.eqooid.WorkspaceHome", focused=False)
        terminal = dict(app_id="foot", focused=True)
        tree = dict(nodes=[dict(floating_nodes=[home]), dict(nodes=[terminal])])
        self.assertEqual(list(console.windows(tree)), [home, terminal])

    def test_aggregate_preserves_anomalies_and_refuses_overwrite(self):
        with tempfile.TemporaryDirectory() as tmp:
            series = Path(tmp)
            for i in range(1, 6):
                cycle = series / f"cycle-D{i}"
                cycle.mkdir()
                window = series / f"D{i}"
                window.mkdir()
                console.save(cycle / "latency.json", dict(ipc_ns=i, home_ns=i, terminal_ns=i,
                                                          cleanup_ns=i, shell_upper_ns=i))
                console.save(window / "results.json", dict(session=dict(cpu_pct=i),
                                                           observed_mean_bytes=None))
            console.finish(series)
            aggregate = json.loads((series / "aggregate.json").read_text())
            self.assertEqual(aggregate["cpu_pct"]["maximum"], 5)
            self.assertEqual(aggregate["home_ns"]["median"], 3)
            self.assertIsNone(aggregate["observed_mean_bytes"])
            with self.assertRaises(FileExistsError):
                console.finish(series)

"""No compositor, terminal or VT is opened by these fixtures."""

import json
import tempfile
import unittest
from pathlib import Path
from unittest.mock import Mock, patch

import console


class LocalDriver(unittest.TestCase):
    def test_peer_eof_is_only_allowed_for_exit(self):
        with patch("console.socket.socket") as factory:
            sock = factory.return_value.__enter__.return_value
            sock.getsockopt.return_value = console.struct.pack("3i", 41, console.os.getuid(), 0)
            stream = sock.makefile.return_value.__enter__.return_value
            stream.read.return_value = b""
            self.assertIsNone(console.ipc("fixture", 41, 0, b"exit"))
            with self.assertRaisesRegex(RuntimeError, "IPC closed"):
                console.ipc("fixture", 41, 0, b"mode work")
            stream.read.return_value = b"i3-"
            with self.assertRaisesRegex(RuntimeError, "IPC closed"):
                console.ipc("fixture", 41, 0, b"exit")

    def test_closed_exit_requires_clean_owned_child_status(self):
        session = Mock(pid=41)
        request = Mock(return_value=None)
        with patch("console.os.pidfd_open", return_value=5), patch("console.os.close"), \
             patch("console.select.select", return_value=([5], [], [])) as wait:
            session.wait.return_value = 0
            timings = {}
            console.normal_exit(session, request, timings)
            self.assertEqual((timings["exit_reply"], timings["exit_code"]), ("closed", 0))
            session.wait.return_value = 1
            with self.assertRaisesRegex(RuntimeError, "Abnormal exit"):
                console.normal_exit(session, request, {})
            wait.return_value = ([], [], [])
            with self.assertRaisesRegex(RuntimeError, "timeout"):
                console.normal_exit(session, request, {})
            request.return_value = [dict(success=False)]
            with self.assertRaisesRegex(RuntimeError, "rejected"):
                console.normal_exit(session, request, {})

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

    def test_inherited_wayland_peer_still_requires_one_owned_terminal(self):
        tree = dict(app_id="foot", focused=True, pid=41)
        family = {41: [42, 43, 44], 44: [45], 45: []}
        fields = [b"S", b"44", b"45", b"45", b"1", b"45"] + [b"0"] * 13 + [b"500"]
        with tempfile.TemporaryDirectory() as tmp, patch("console.PROC", Path(tmp)), \
             patch("console.children", side_effect=family.get), \
             patch("console.fields", return_value=fields), \
             patch("console.pwd.getpwuid", return_value=Mock(pw_shell="/bin/bash")):
            for pid, exe in [(44, "/usr/bin/foot"), (45, "/bin/bash"), (46, "/usr/bin/foot")]:
                proc = Path(tmp) / str(pid)
                proc.mkdir()
                (proc / "exe").symlink_to(exe)
            for peer in (41, 44):
                self.assertEqual(console.terminal(dict(tree, pid=peer), 41), (44, 500, 45, 500))
            self.assertIsNone(console.terminal(dict(tree, pid=99), 41))
            self.assertIsNone(console.terminal(dict(tree, focused=False), 41))
            family[45] = [47]
            self.assertIsNone(console.terminal(tree, 41))
            family[45] = []
            family[41].append(46)
            self.assertIsNone(console.terminal(tree, 41))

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

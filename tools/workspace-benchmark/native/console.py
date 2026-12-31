"""Local VT coordinator. Only the foreground interactive Bash driver calls run()."""

import fcntl
import hashlib
import json
import os
from pathlib import Path
import pwd
import re
import select
import socket
import struct
import subprocess
import sys
import tempfile
import time

ROOT = Path(__file__).resolve().parents[3]
BIN = ROOT / "target/release"
RUNTIME = Path("/run/user") / str(os.getuid())
PROC = Path("/proc")
sys.path.insert(0, str(Path(__file__).resolve().parent))
from analysis import compare, read_window, stats


def check(condition, reason):
    if not condition:
        raise RuntimeError(reason)


def save(path, data):
    with path.open("x") as stream:
        json.dump(data, stream, sort_keys=True, indent=2)
        stream.write("\n")


def query(*args):
    return subprocess.check_output(args, timeout=5, text=True, cwd=ROOT).strip()


def prepare():
    home = Path.home()
    check(home.resolve() == home and home.stat().st_uid == os.getuid()
          and not home.stat().st_mode & 0o022, "Expected a trusted home directory.")
    series = Path(tempfile.mkdtemp(prefix="t11-", dir=home))
    print(series, flush=True)
    check(not query("git", "status", "--porcelain"), "Expected a clean native checkout.")
    check(subprocess.run(["systemd-detect-virt", "--quiet"], timeout=5).returncode == 1
          and "microsoft" not in os.uname().release.lower(), "Physical host required.")
    binaries = [BIN / name for name in ("desktop-session", "workspace-home", "workspace-benchmark")]
    binaries += [ROOT / "target/t11-t09/release/desktop-session", Path("/usr/bin/sway"),
                 Path("/usr/bin/foot"), Path(pwd.getpwuid(os.getuid()).pw_shell)]
    save(series / "environment.json", dict(
        revision=query("git", "rev-parse", "HEAD"), toolchain=query("rustc", "-Vv"),
        cargo=query("cargo", "-V"), historical="244f5c6f57015dc1ede1cccadfae7522d1068bf1",
        binaries=query("sha256sum", *binaries), storage=query("df", "-B1", "--output=avail", home),
        cpu=next(s for s in (PROC / "cpuinfo").read_text().splitlines() if s.startswith("model name")),
        packages=query("dpkg-query", "-W", "sway", "foot", "libgl1-mesa-dri", "libwlroots12t64"),
        power=[p.read_text().strip() for p in Path("/sys/class/power_supply").glob("*/online")],
        drivers=[p.resolve().name for p in Path("/sys/class/drm").glob("card*/device/driver")],
        seconds=300, settle=60, interval=1, profile="release --locked"))


def fields(pid):
    return (PROC / str(pid) / "stat").read_bytes().rsplit(b")", 1)[1].split()


def children(pid):
    return [int(n) for n in (PROC / f"{pid}/task/{pid}/children").read_text().split()]


def console(shell):
    check(os.getuid() != 0 and os.getppid() == shell and os.isatty(0)
          and os.tcgetpgrp(0) == os.getpgrp()
          and not any(k in os.environ for k in ("SSH_CLIENT", "SSH_TTY", "SSH_CONNECTION"))
          and not any(os.getenv(k) for k in ("DISPLAY", "WAYLAND_DISPLAY", "SWAYSOCK")),
          "Use the original foreground local shell.")
    tty = os.ttyname(0)
    check(re.fullmatch(r"/dev/tty[1-9][0-9]*", tty)
          and Path("/sys/class/tty/tty0/active").read_text().strip() == Path(tty).name,
          "Expected an active physical VT.")
    check(os.getenv("XDG_RUNTIME_DIR") == str(RUNTIME)
          and RUNTIME.resolve() == RUNTIME and RUNTIME.owner() == pwd.getpwuid(os.getuid()).pw_name
          and RUNTIME.stat().st_mode & 0o7777 == 0o700, "Unsafe runtime directory.")
    return dict(pid=shell, start=int(fields(shell)[19]), tty=tty, sid=os.getsid(shell),
                group=os.getpgid(shell), settings=query("/usr/bin/stty", "-g"))


def services():
    lines = query("systemctl", "list-units", "--type=service", "--state=running",
                  "--plain", "--no-legend", "--no-pager").splitlines()
    names = [line.split()[0] for line in lines]
    check("ssh.service" in names and "systemd-logind.service" in names,
          "Check SSH and logind before continuing.")
    return names


def states(names):
    result = query("systemctl", "show", "-p", "Id,ActiveState,NRestarts,ActiveEnterTimestampMonotonic",
                   "--", *names)
    blocks = [dict(line.split("=", 1) for line in block.splitlines()) for block in result.split("\n\n")]
    return {b["Id"]: b for b in blocks}


def snapshot(shell, names, measured=()):
    at = time.monotonic_ns()
    original = console(shell)
    surviving = []
    for key in measured:
        pid, start, _ = key.split("/")
        try:
            if int(fields(pid)[19]) == int(start):
                surviving.append(key)
        except (FileNotFoundError, ProcessLookupError):
            pass
    fd = os.open(RUNTIME, os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW)
    try:
        fcntl.flock(fd, fcntl.LOCK_EX | fcntl.LOCK_NB)
        available = True
    except BlockingIOError:
        available = False
    finally:
        os.close(fd)
    residue = [p.name for p in RUNTIME.iterdir()
               if p.name.startswith(("desktop-session-", "wayland-", "sway-ipc.", "t11-ipc-"))]
    gui = []
    for p in PROC.glob("[0-9]*"):
        try:
            if (p / "comm").read_bytes().strip() in (
                    b"sway", b"foot", b"desktop-session", b"workspace-home", b"Xorg", b"Xwayland"):
                gui.append(int(p.name))
        except ProcessLookupError:
            pass
        except FileNotFoundError:
            pass
    return dict(at_ns=at, console=original, gui=gui, artifacts=residue, surviving=surviving,
                reservation=available, services=states(names),
                memory=[s for s in (PROC / "meminfo").read_text().splitlines()
                        if s.split()[0] in ("MemAvailable:", "Cached:", "SwapFree:", "Shmem:")])


def verify(snap, initial):
    check(snap["reservation"] and not snap["gui"] and not snap["artifacts"]
          and not snap["surviving"], "Unexpected graphics, reservation or runtime residue.")
    check(snap["console"] == initial["console"], "Original console changed.")
    check(snap["services"] == initial["services"], "Monitored services changed. Review evidence.")


def ipc(path, sway, kind, payload=b""):
    # A single connection per request. Never trust a socket basename alone.
    with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as sock:
        # The socket can exist well before Sway services the first binding query.
        sock.settimeout(10 if kind == 8 else 1)
        sock.connect(str(path))
        pid, uid, _ = struct.unpack("3i", sock.getsockopt(socket.SOL_SOCKET, socket.SO_PEERCRED, 12))
        check((pid, uid) == (sway, os.getuid()), "Unexpected Sway peer.")
        sock.sendall(struct.pack("<6sII", b"i3-ipc", len(payload), kind) + payload)
        with sock.makefile("rb") as stream:
            try:
                header = stream.read(14)
            except ConnectionResetError:
                if kind == 0 and payload == b"exit":
                    return None
                raise
            # Sway can retire the IPC server before flushing its exit reply.
            # EOF alone never proves success. Require the owned child's status.
            if header == b"" and kind == 0 and payload == b"exit":
                return None
            check(len(header) == 14, "Sway IPC closed.")
            magic, size, reply = struct.unpack("<6sII", header)
            check((magic, reply) == (b"i3-ipc", kind) and size <= 1024 * 1024,
                  "Invalid Sway reply.")
            return json.loads(stream.read(size))


def normal_exit(session, request, timings):
    descriptor = os.pidfd_open(session.pid)
    try:
        timings["exit_boot_ns"] = time.clock_gettime_ns(time.CLOCK_BOOTTIME)
        exit_at = time.monotonic_ns()
        reply = request(0, b"exit")
        timings["exit_reply"] = "closed" if reply is None else "received"
        check(reply is None or reply[0]["success"], "Sway exit rejected.")
        check(select.select([descriptor], [], [], 10)[0], "Session exit timeout.")
        status = session.wait()
        timings.update(exit_code=status, cleanup_ns=time.monotonic_ns() - exit_at)
        check(status == 0, "Abnormal exit.")
    finally:
        os.close(descriptor)


def until(probe, seconds=10):
    end = time.monotonic() + seconds
    while time.monotonic() < end:
        value = probe()
        if value:
            return value
        time.sleep(.01)
    raise TimeoutError("Readiness deadline missed.")


def ready_peer(session, standalone_path):
    if session.poll() is not None:
        raise RuntimeError("Session terminated before readiness.")
    if standalone_path is None:
        paths = RUNTIME.glob(f"desktop-session-{session.pid}-*/ipc")
        candidates = children(session.pid)
    else:
        paths = [standalone_path]
        candidates = [session.pid]
    for path in paths:
        if not path.is_socket():
            continue
        for pid in candidates:
            if (PROC / str(pid) / "exe").resolve() == Path("/usr/bin/sway"):
                try:
                    if "default" in ipc(path, pid, 8):
                        return path, pid
                except (FileNotFoundError, ConnectionRefusedError, TimeoutError):
                    return None


def windows(node):
    if node.get("app_id"):
        yield node
    for child in node.get("nodes", []) + node.get("floating_nodes", []):
        yield from windows(child)


def terminal(tree, root):
    views = [w for w in windows(tree) if w["app_id"] == "foot"]
    if len(views) != 1 or not views[0].get("focused"):
        return None
    # The supervisor connects WAYLAND_SOCKET before exec. Sway can therefore
    # report the supervisor as the peer for both Home and Foot. Attribute the
    # terminal via the sole live Foot child and validate the view separately.
    feet = [pid for pid in children(root)
            if (PROC / str(pid) / "exe").resolve() == Path("/usr/bin/foot")]
    if len(feet) != 1 or views[0].get("pid") not in (root, feet[0]):
        return None
    pid = feet[0]
    shells = children(pid)
    if len(shells) != 1:
        return None
    shell = shells[0]
    status = fields(shell)
    if (status[0] == b"S" and status[2] == status[5] and not children(shell)
            and (PROC / str(shell) / "exe").resolve() == Path(pwd.getpwuid(os.getuid()).pw_shell).resolve()):
        return pid, int(fields(pid)[19]), shell, int(status[19])
    return None


def graphics(sway, request):
    outputs = [o for o in request(3) if o["active"]]
    check(len(outputs) == 1, "Expected one active output.")
    out = outputs[0]
    check(out["current_mode"]["width"] == 1920 and out["current_mode"]["height"] == 1080
          and out["scale"] == 1, "Display configuration changed.")
    drm = []
    proc = PROC / str(sway)
    missing = 0
    try:
        descriptors = list((proc / "fdinfo").iterdir())
    except OSError:
        descriptors = []
        missing += 1
    for fd in descriptors:
        try:
            lines = [s for s in fd.read_text().splitlines() if s.startswith("drm-")]
            if lines:
                drm.append(lines)
        except OSError:
            missing += 1
    try:
        maps = (proc / "maps").read_text()
    except OSError:
        maps = ""
        missing += 1
    return dict(mode=out["current_mode"], scale=out["scale"], drm=drm or None, missing=missing,
                libraries=[lib for lib in ("libEGL", "libGLES", "iris_dri", "swrast_dri", "libpixman")
                           if lib in maps])


def gpu_power():
    values = {}
    for pattern in ("card*/gt/gt*/rc6_residency_ms", "card*/device/power/runtime_status",
                    "card*/device/power/runtime_suspended_time"):
        for path in Path("/sys/class/drm").glob(pattern):
            try:
                values[str(path)] = path.read_text().strip()
            except OSError:
                values[str(path)] = None
    return dict(at_ns=time.monotonic_ns(), counters=values)


def sample(series, label, root=0):
    directory = series / label
    directory.mkdir()
    save(directory / "power-start.json", gpu_power())
    with (directory / "observer.log").open("x") as log:
        observer = subprocess.Popen([BIN / "workspace-benchmark", f"--native={root}"],
                                    cwd=directory, stdout=log, stderr=log)
        # Block without periodic Python wakeups for the whole measurement.
        status = observer.wait()
    save(directory / "power-end.json", gpu_power())
    runs = list((directory / "benchmark-results").glob("*/summary.md"))
    check(len(runs) == 1, "Missing benchmark summary.")
    path = runs[0].parent
    report = (compare(path, reference(series), label) if root else read_window(path)[0])
    save(directory / "results.json", report)
    return status == 0 and report["complete"]


def reference(series):
    return read_window(next((series / "CLI/benchmark-results").iterdir()))


def run(series, label, shell):
    console(shell)
    check((series / "environment.json").is_file() and not (series / "SHA256SUMS").exists(),
          "Expected an unsealed, prepared series.")
    directory = series / ("cycle-" + label)
    directory.mkdir()
    initial = json.loads((series / "cycle-CLI/before.json").read_text()) if label != "CLI" else None
    running = services()
    before = snapshot(shell, initial["services"] if initial else running)
    before["additional_services"] = sorted(set(running) - before["services"].keys())
    save(directory / "before.json", before)
    verify(before, before)
    diagnostics = query(BIN / "desktop-session", "check")
    save(directory / "preflight.json", diagnostics)
    check("WARN" not in diagnostics, "Review local readiness warnings before launching.")
    if label == "CLI":
        check(float((PROC / "uptime").read_text().split()[0]) >= 120, "Insufficient uptime.")
        ok = sample(series, label)
        after = snapshot(shell, before["services"])
        save(directory / "after.json", after)
        verify(after, before)
        check(ok, "Incomplete CLI sampling. Review retained evidence.")
        return
    verify(before, initial)
    retained_home = series / "C/results.json"
    if label == "D1" and retained_home.exists():
        home = json.loads(retained_home.read_text())
        check(home["complete"] and home["valid"] == 300 and
              home["roles"] == [dict(supervisor=1, sway=1, home=1)] and
              (series / "cycle-C/later.json").is_file(), "Review retained Home evidence.")
    standalone = label == "A"
    env = None
    if standalone:
        standalone_path = RUNTIME / f"t11-ipc-{os.getpid()}"
        env = {k: os.environ[k] for k in ("HOME", "XDG_RUNTIME_DIR", "XDG_SEAT")}
        env.update(SWAYSOCK=str(standalone_path), PATH="/usr/bin:/bin", LANG="C.UTF-8")
        cmd = ["/usr/bin/sway", "-c", ROOT / "experiments/sway/config"]
    else:
        standalone_path = None
        binary = ROOT / "target/t11-t09/release/desktop-session" if label == "B" else BIN / "desktop-session"
        cmd = [binary, "start"]
    start = time.monotonic_ns()
    session = subprocess.Popen(cmd, env=env, cwd=RUNTIME, stdout=subprocess.PIPE)
    timings = {"start_ns": start}
    try:
        path, sway = until(lambda: ready_peer(session, standalone_path), 20)
        timings["ipc_ns"] = time.monotonic_ns() - start

        def request(kind, payload=b""):
            check(session.poll() is None and (standalone or sway in children(session.pid)),
                  "Session ownership lost.")
            return ipc(path, sway, kind, payload)

        if not standalone:
            for _ in range(2):
                check(select.select([session.stdout], [], [], 12)[0], "Supervisor ready timeout.")
                line = os.read(session.stdout.fileno(), 1024)
                if b"Desktop session ready." in line:
                    break
            check(b"Desktop session ready." in line, "Supervisor did not signal readiness.")
            timings["ready_ns"] = time.monotonic_ns() - start
        if label.startswith("D"):
            until(lambda: any(w["app_id"] == "org.eqooid.WorkspaceHome" and w["focused"]
                              for w in windows(request(4))))
            timings["home_ns"] = time.monotonic_ns() - start

        def idle(name):
            time.sleep(60)
            try:
                check(states(before["services"]) == before["services"], "Service state changed.")
                save(directory / (name + "-start.json"), graphics(sway, request))
                valid = sample(series, name, session.pid)
                save(directory / (name + "-end.json"), graphics(sway, request))
                return valid
            except Exception as exc:
                # Still attempt normal exit if the disposable clients can be verified.
                timings["measurement_error"] = ascii(str(exc))
                return False

        valid = label != "D1" or retained_home.is_file() or idle("C")
        if label.startswith("D") and valid:
            launch = time.monotonic_ns()
            check(request(0, b"exec /usr/bin/printenv WAYLAND_DISPLAY")[0]["success"],
                  "Terminal request rejected.")
            foot = until(lambda: terminal(request(4), session.pid))
            timings["terminal_ns"] = time.monotonic_ns() - launch
        timings["valid_sampling"] = valid and idle(label)
        if label.startswith("D") and valid:
            check(terminal(request(4), session.pid) == foot and len(list(windows(request(4)))) == 2,
                  "Disposable terminal changed. Exit manually.")
            check(request(12)["name"] == "work" and request(0, b"mode confirm")[0]["success"]
                  and request(12)["name"] == "confirm", "Could not confirm controlled exit.")
        elif not label.startswith("D"):
            check(not list(windows(request(4))), "Unexpected client. Exit manually.")
        else:
            check([w["app_id"] for w in windows(request(4))] == ["org.eqooid.WorkspaceHome"],
                  "Unexpected client. Exit manually.")
        normal_exit(session, request, timings)
    except Exception as exc:
        timings["failure"] = ascii(str(exc))
        # Only recover an empty compositor launched by this invocation. Never
        # close a terminal or another client because a readiness check failed.
        if session.poll() is None and "exit_boot_ns" not in timings:
            try:
                peer = ready_peer(session, standalone_path)
                if peer and not list(windows(ipc(*peer, 4))):
                    recovery_events = {}
                    timings["recovery"] = recovery_events
                    normal_exit(session, lambda kind, data: ipc(*peer, kind, data), recovery_events)
            except Exception as recovery:
                timings["recovery_error"] = ascii(str(recovery))
        raise
    finally:
        save(directory / "events.json", timings)
        if session.poll() is None:
            print("Session still active. Use the normal exit shortcut if necessary.", file=sys.stderr)
        session.stdout.close()


def after(series, label, shell, stamp):
    directory = series / ("cycle-" + label)
    before = json.loads((directory / "before.json").read_text())
    results = series / label / "results.json"
    measured = json.loads(results.read_text())["components"] if results.is_file() else []
    first = snapshot(shell, before["services"], measured)
    save(directory / "immediate.json", first)
    events = json.loads((directory / "events.json").read_text())
    events["shell_upper_ns"] = round((float(stamp) + .01) * 1e9) - events["exit_boot_ns"]
    save(directory / "latency.json", events)
    time.sleep(max(0, 60 - (time.monotonic_ns() - first["at_ns"]) / 1e9))
    later = snapshot(shell, before["services"], measured)
    save(directory / "later.json", later)
    verify(first, before)
    verify(later, before)
    check(events["valid_sampling"], "Incomplete measurement. Review retained evidence.")


def finish(series):
    cycles = [series / f"cycle-D{i}" for i in range(1, 6)]
    latencies = [json.loads((c / "latency.json").read_text()) for c in cycles]
    windows = [json.loads((series / f"D{i}/results.json").read_text()) for i in range(1, 6)]
    aggregate = {key: stats(r[key] for r in latencies) for key in
                 ("ipc_ns", "home_ns", "terminal_ns", "cleanup_ns", "shell_upper_ns")}
    aggregate["cpu_pct"] = stats(w["session"]["cpu_pct"] for w in windows)
    aggregate["observed_mean_bytes"] = stats(w["observed_mean_bytes"] for w in windows)
    save(series / "aggregate.json", aggregate)


if __name__ == "__main__":
    os.umask(0o077)
    if sys.argv[1:] == ["prepare"]:
        prepare()
        sys.exit(0)
    action, base, label, pid, stamp = sys.argv[1:]
    series = Path(base)
    check(series.resolve() == series and series.stat().st_uid == os.getuid()
          and series.stat().st_mode & 0o777 == 0o700, "Unsafe evidence directory.")
    check(label in ("CLI", "A", "B", "D1", "D2", "D3", "D4", "D5"), "Invalid stage.")
    try:
        if action == "run":
            run(series, label, int(pid))
        elif action == "after":
            after(series, label, int(pid), stamp)
        elif action == "finish":
            finish(series)
        elif action == "seal":
            files = sorted(p for p in series.rglob("*") if p.is_file())
            with (series / "SHA256SUMS").open("x") as manifest:
                for p in files:
                    manifest.write(f"{hashlib.sha256(p.read_bytes()).hexdigest()}  {p.relative_to(series)}\n")
        else:
            raise ValueError("Unknown operation.")
    except Exception as exc:
        message = ascii(str(exc))
        if action in ("run", "after") and not (series / "SHA256SUMS").exists():
            with (series / f"{label}-{action}-error.txt").open("x") as log:
                print(type(exc).__name__, message, file=log)
        sys.exit(message)

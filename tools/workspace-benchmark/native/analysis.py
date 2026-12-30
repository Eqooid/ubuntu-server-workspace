"""Offline reduction for a private T11 series. No process or display control."""

import csv
from collections import Counter, defaultdict
from fractions import Fraction
from math import ceil
from statistics import mean, median


def stats(values):
    values = sorted(float(x) for x in values if x is not None)
    if not values:
        return None
    return dict(count=len(values), minimum=values[0], maximum=values[-1],
                mean=mean(values), median=median(values),
                p95=values[ceil(.95 * len(values)) - 1])


def total(rows, field):
    if not rows or any(not r[field] for r in rows):
        return None
    return sum(int(r[field]) for r in rows)


def identity(row):
    return row["pid"], row["start_ticks"], row["role"]


def service_means(groups):
    observations = defaultdict(list)
    for group in groups:
        for row in group:
            values = observations[identity(row)]
            if row["pss_kib"]:
                values.append(int(row["pss_kib"]))
    return {key: Fraction(sum(v), len(v)) if len(v) == len(groups) else None
            for key, v in observations.items()}


def positive_changes(before, after):
    # A different service identity needs attribution review even if its name matches.
    return {key: max(0, after[key] - before[key])
            if before.get(key) is not None and after.get(key) is not None else None
            for key in before.keys() | after.keys()}


def cpu_percent(first, last, elapsed_ns, hz):
    if elapsed_ns <= 0 or hz <= 0 or not first or len(first) != len(last):
        return None
    old = {identity(r): r for r in first}
    if len(old) != len(first) or old.keys() != {identity(r) for r in last}:
        return None
    ticks = 0
    for row in last:
        for key in ("ticks", "waited_ticks"):
            delta = int(row[key]) - int(old[identity(row)][key])
            if delta < 0:
                return None
            ticks += delta
    return Fraction(100_000_000_000 * ticks, hz * elapsed_ns)


def limit(value, threshold, covered):
    if value is None:
        return "UNVERIFIED"
    if value >= threshold:
        return "FAIL"
    return "PASS" if covered else "UNVERIFIED"


def read_window(path):
    with (path / "samples.csv").open() as f:
        samples = list(csv.DictReader(f))
    groups = defaultdict(lambda: defaultdict(list))
    with (path / "native.csv").open() as f:
        for row in csv.DictReader(f):
            groups[int(row["index"])][row["group"]].append(row)
    slots = sorted(groups)
    scans = [groups[i]["scan"][0] for i in slots]
    hz = next((v.split("=")[1] for v in (path / "environment.txt").read_text().splitlines()
               if v.startswith("clock_ticks_per_s=")), "")
    valid = sum(r["valid"] == "1" for r in samples)
    late = [float(r["elapsed_ms"]) - 1000 * int(r["sample_index"]) for r in samples]
    complete = (valid == len(samples) == 300 and slots == list(range(301))
                and [int(r["sample_index"]) for r in samples] == slots[1:]
                and all(r["role"] == "ok" for r in scans)
                and not any(groups[i]["other_gui"] for i in slots))
    report = dict(expected=300, valid=valid, invalid=len(samples) - valid,
                  missed=300 - len(samples), delayed=sum(t > 100 for t in late),
                  max_late_ms=max(late, default=None), complete=complete,
                  unreadable_stat=sum(int(r["unreadable"]) for r in scans),
                  elapsed_ms=float(samples[-1]["elapsed_ms"]) if samples else None)
    for field in ("swap_in", "swap_out", "scope_usec"):
        a, b = scans[0][field], scans[-1][field]
        report[field] = int(b) - int(a) if a and b and int(b) >= int(a) else None
    times = [int(s["elapsed_ns"]) for s in scans]
    dt = times[-1] - times[0]
    if report["scope_usec"] is not None and dt > 0:
        report["scope_pct"] = report["scope_usec"] * 100_000 / dt

    def measure(rows):
        def cpu(i, j):
            return cpu_percent(rows[i], rows[j], times[j] - times[i],
                               int(hz) if hz.isdigit() else 0)
        rates = [cpu(i - 1, i) for i in range(1, len(rows))]
        value = cpu(0, -1) if rates and None not in rates else None
        pss = [total(group, "pss_kib") for group in rows[1:]]
        result = dict(pss_kib=stats(pss), rss_kib=stats(total(g, "rss_kib") for g in rows[1:]),
                      interval_pct=stats(rates), cpu_pct=float(value) if value is not None else None)
        return result, value, pss

    session = [groups[i]["session"] for i in slots]
    report["session"], cpu, pss = measure(session)
    report["workload"] = measure([groups[i]["workload"] for i in slots])[0]
    report["components"] = {}
    for key in sorted({identity(r) for group in session for r in group}):
        rows = [[r for r in group if identity(r) == key] for group in session]
        report["components"]["/".join(key)] = measure(rows)[0]
    shared = service_means([groups[i]["shared"] for i in slots[1:]])
    report["service_kib"] = {"/".join(k): float(v) if v is not None else None
                             for k, v in shared.items()}
    report["roles"] = [dict(counts) for counts in
                       sorted({tuple(sorted(Counter(r["role"] for r in g).items())) for g in session})]
    return report, shared, cpu, pss


def compare(path, baseline, label):
    report, shared, cpu, pss = read_window(path)
    before, reference, _, _ = baseline
    changes = positive_changes(reference, shared)
    report["positive_service_kib"] = {"/".join(k): float(v) if v is not None else None
                                      for k, v in changes.items()}
    if label.startswith("D"):
        required = dict(supervisor=1, sway=1, home=1, foot=1, shell=1)
        stable = (report["complete"] and before["complete"] and before["roles"] == [{}]
                  and all(all(r.get(k) == v for k, v in required.items()) for r in report["roles"]))
        delta = sum(v for v in changes.values() if v is not None)
        ram = (Fraction(sum(pss), len(pss)) + delta) * 1024 if pss and None not in pss else None
        services = {key[2] for key in changes}
        covered = ({"logind", "udev", "bus", "manager"} <= services
                   and None not in changes.values() and report["unreadable_stat"] == 0
                   and before["unreadable_stat"] == 0)
        report["observed_mean_bytes"] = float(ram) if ram is not None else None
        report["memory_screen"] = limit(ram, 300_000_000, covered) if stable else "UNVERIFIED"
        report["cpu_screen"] = limit(cpu, 1, report["unreadable_stat"] == 0) if stable else "UNVERIFIED"
    return report

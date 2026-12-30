use crate::{Profile, Sample, Window, statistics::summarize};
#[cfg(target_os = "linux")]
use std::time::{SystemTime, UNIX_EPOCH};
use std::{
    fmt::Display,
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

pub const LIMITS: &str = "Visibility depends on procfs permissions and namespaces. RSS can double-count shared pages. PSS covers readable processes only. Memory unavailable is an estimate. Disk activity unavailable (device mapping unverified). Shell and session hints cannot establish host-wide absence of graphics. Service state does not establish container activity. Observer CPU includes scheduled process reads and excludes children, setup, post-window inventory and reporting. Tick resolution can hide short bursts. No overhead is subtracted.";

pub fn display<T: Display>(value: Option<T>) -> String {
    value.map_or_else(|| "unavailable".into(), |v| v.to_string())
}

pub fn mib(value: Option<u64>) -> String {
    display(value.map(|v| format!("{:.3} MiB", v as f64 / 1024.)))
}

#[cfg(any(target_os = "linux", test))]
pub fn private_dir(path: &Path) -> io::Result<()> {
    let mut builder = fs::DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder.create(path)?;
    #[cfg(target_os = "linux")]
    {
        use std::os::unix::fs::MetadataExt;
        let m = path.symlink_metadata()?;
        if !m.is_dir() || m.mode() & 0o777 != 0o700 {
            return Err(io::Error::other(
                "cannot establish private directory mode 0700",
            ));
        }
    }
    Ok(())
}

#[cfg(not(target_os = "linux"))]
pub fn reserve() -> io::Result<PathBuf> {
    Err(io::Error::other("measurement requires Linux procfs"))
}

#[cfg(target_os = "linux")]
pub fn reserve() -> io::Result<PathBuf> {
    let base = crate::storage::select()?;
    let id = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(io::Error::other)?
        .as_nanos();
    allocate(&base, id)
}

#[cfg(any(target_os = "linux", test))]
fn allocate(base: &Path, id: u128) -> io::Result<PathBuf> {
    for suffix in 0..100 {
        let path = base.join(format!("{id}-{suffix}"));
        match private_dir(&path) {
            Ok(()) => return Ok(path),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
    Err(io::Error::other("run ID collisions, retry later"))
}

pub fn write_new(path: &Path, data: &str) -> io::Result<()> {
    let mut opts = fs::OpenOptions::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    let mut file = opts.write(true).create_new(true).open(path)?;
    #[cfg(target_os = "linux")]
    {
        use std::os::unix::fs::MetadataExt;
        if file.metadata()?.mode() & 0o777 != 0o600 {
            return Err(io::Error::other(
                "cannot establish private report mode 0600",
            ));
        }
    }
    file.write_all(data.as_bytes())?;
    file.sync_all()
}

pub fn save(path: &Path, env: &str, csv: &str, result: &Summary) -> io::Result<()> {
    write_new(&path.join("environment.txt"), env)?;
    write_new(&path.join("samples.csv"), csv)?;
    // Publish the final name only after all three files have been synced.
    let pending = path.join("summary.pending");
    write_new(&pending, &result.markdown)?;
    fs::hard_link(&pending, path.join("summary.md"))?;
    fs::remove_file(pending)
}

const COLUMNS: [&str; 33] = [
    "sample_index",
    "elapsed_ms",
    "interval_ms",
    "cpu_busy_pct",
    "cpu_idle_pct",
    "cpu_user_pct",
    "cpu_system_pct",
    "cpu_iowait_pct",
    "cpu_steal_pct",
    "mem_total_kib",
    "mem_free_kib",
    "mem_available_kib",
    "buffers_kib",
    "cached_kib",
    "sreclaimable_kib",
    "shmem_kib",
    "swap_total_kib",
    "swap_free_kib",
    "swap_used_kib",
    "memory_unavailable_estimate_kib",
    "context_switches_per_sec",
    "runnable_processes",
    "blocked_processes",
    "process_count",
    "thread_count",
    "inaccessible_count",
    "disappeared_count",
    "unavailable_count",
    "observer_rss_kib",
    "observer_cpu_pct",
    "cpu_busy_ticks",
    "cpu_total_ticks",
    "valid",
];

fn fields(s: &Sample) -> [Option<f64>; COLUMNS.len()] {
    let m = &s.memory;
    let p = s.processes.as_ref();
    let number = |v: Option<u64>| v.map(|x| x as f64);
    let [busy, idle, user, system, wait, steal] = s.cpu.map(|d| d.percentages).unwrap_or_default();
    [
        Some(s.index as f64),
        Some(s.elapsed.as_secs_f64() * 1000.),
        Some(s.interval.as_secs_f64() * 1000.),
        busy,
        idle,
        user,
        system,
        wait,
        steal,
        number(m.total),
        number(m.free),
        number(m.available),
        number(m.buffers),
        number(m.cached),
        number(m.reclaimable),
        number(m.shmem),
        number(m.swap),
        number(m.swap_free),
        number(m.used),
        number(m.unavailable),
        s.switches,
        number(s.running),
        number(s.blocked),
        number(p.map(|i| i.candidates)),
        number(p.and_then(|i| i.threads)),
        number(p.map(|i| i.denied)),
        number(p.map(|i| i.gone)),
        number(p.map(|i| i.unavailable)),
        number(s.rss),
        s.observer_cpu,
        number(s.cpu.map(|c| c.busy)),
        number(s.cpu.map(|c| c.total)),
        Some(u8::from(s.valid()) as f64),
    ]
}

pub fn csv(samples: &[Sample]) -> String {
    let mut text = COLUMNS.join(",");
    text.push('\n');
    for s in samples {
        for (i, v) in fields(s).into_iter().enumerate() {
            if i > 0 {
                text.push(',')
            }
            if let Some(x) = v.filter(|x| x.is_finite()) {
                text.push_str(&x.to_string())
            }
        }
        text.push('\n');
    }
    text
}

pub struct Summary {
    pub complete: bool,
    pub markdown: String,
    pub terminal: String,
}

fn percent(value: Option<f64>) -> String {
    display(value.map(|v| format!("{v:.4}%")))
}

pub fn summary(
    profile: Profile,
    w: &Window,
    start: u64,
    candidate: bool,
    inventory: &str,
) -> Summary {
    let samples = &w.samples;
    let n = samples.len();
    let valid = samples.iter().filter(|s| s.valid()).count();
    let delayed = samples.iter().filter(|s| s.delayed()).count();
    let expected = profile.seconds as usize;
    let missing = expected - n;
    let complete = valid == expected;
    let status = if !complete {
        "Incomplete"
    } else if delayed > 0 || !candidate {
        "Complete (qualified)"
    } else {
        "Complete"
    };
    let class = match profile.name {
        "quick" => "Quick verification",
        "standard" => "Standard development measurement",
        "native" => "System intervals only. Check native.csv and lifecycle evidence separately",
        _ if complete && candidate && delayed == 0 => {
            "Pre-graphical reference candidate, verify conditions manually"
        }
        _ => "Qualified development baseline only",
    };
    let duration = samples.last().map_or(0., |s| s.elapsed.as_secs_f64());
    let (busy, total) = samples
        .iter()
        .filter_map(|s| s.cpu)
        .fold((0u128, 0u128), |(b, t), c| {
            (b + c.busy as u128, t + c.total as u128)
        });
    let overall = percent(if total > 0 {
        Some(100. * busy as f64 / total as f64)
    } else {
        None
    });
    let (switches, seconds) = samples
        .iter()
        .filter_map(|s| {
            let dt = s.interval.as_secs_f64();
            Some((s.switches? * dt, dt))
        })
        .fold((0., 0.), |(count, time), (delta, dt)| {
            (count + delta, time + dt)
        });
    let switch_rate = if seconds > 0. {
        format!("{:.3}", switches / seconds)
    } else {
        "unavailable".into()
    };
    let available = display(
        summarize(
            samples
                .iter()
                .map(|s| s.memory.available.map(|v| v as f64 / 1024.)),
        )
        .map(|s| format!("{:.2} MiB mean available", s.values[2])),
    );
    let observer = percent(w.observer_cpu);
    let observer_seconds = w.observer_elapsed.as_secs_f64();
    let peak = mib(w.peak);
    let name = profile.name;
    let repeat = if profile.root.is_some() {
        "native=PID"
    } else {
        name
    };
    let mut markdown = format!(
        "# Development benchmark — {name}

**{status}** — {class}

Unix start {start} s. Requested {expected} s, measured {duration:.6} s at 1 s deadlines.

| Expected | Observed | Valid | Invalid | Missed | Delayed over 100 ms |
|---|---|---|---|---|---|
| {expected} | {n} | {valid} | {} | {missing} | {delayed} |

CPU busy across usable counter deltas **{overall}** of system capacity.
Context switches per second across usable intervals **{switch_rate}**.
Observer CPU **{observer}** of one logical CPU over {observer_seconds:.6} s through the last sample's collection, peak RSS **{peak}**.

## Interval statistics

User includes nice. System includes IRQ and softirq. Inventory is due every fifth slot.
Missing counts include skipped deadlines. Means are arithmetic.

| Metric | Valid | Missing | Min | Max | Mean | Median | P95 |
|---|---|---|---|---|---|---|---|
",
        n - valid
    );
    let rows: Vec<_> = samples.iter().map(fields).collect();
    for (i, key) in COLUMNS
        .iter()
        .enumerate()
        .skip(2)
        .take_while(|(_, k)| **k != "cpu_busy_ticks")
    {
        let due = if key.ends_with("_count") {
            expected / 5
        } else {
            expected
        };
        let scale = if key.ends_with("_kib") { 1024. } else { 1. };
        let label = key.replace("_kib", "_MiB");
        let stats = summarize(rows.iter().map(|r| r[i].map(|x| x / scale)));
        if let Some(s) = stats {
            let [lo, hi, mean, median, p95] = s.values;
            markdown.push_str(&format!(
                "| {label} | {} | {} | {lo:.4} | {hi:.4} | {mean:.4} | {median:.4} | {p95:.4} |\n",
                s.count,
                due - s.count
            ));
        } else {
            markdown.push_str(&format!(
                "| {label} | 0 | {due} | unavailable | — | — | — | — |\n"
            ))
        }
    }
    markdown.push_str(&format!(
        "
## Inventory and coverage

```text
{inventory}```

## Limitations

{LIMITS}

Check index gaps, elapsed time and invalid rows in [raw samples](samples.csv).
Review [environment](environment.txt) and workload stability before repeating
`./scripts/benchmark.sh --{repeat}` from the same revision. Development evidence only.
"
    ));
    let terminal = format!(
        "CPU busy     {overall} of system\nMemory       {available}\nObserver     {observer} of one CPU, peak RSS {peak}\nIntervals    {valid}/{expected} valid in {duration:.3} s\nStatus       {status}\n"
    );
    Summary {
        complete,
        markdown,
        terminal,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn missing_fields_and_incomplete_run() {
        let w = Window {
            samples: vec![Sample {
                index: 1,
                elapsed: std::time::Duration::from_secs(1),
                interval: std::time::Duration::from_secs(1),
                cpu: None,
                memory: Default::default(),
                switches: None,
                running: None,
                blocked: None,
                processes: None,
                rss: None,
                observer_cpu: None,
            }],
            observer_cpu: None,
            observer_elapsed: std::time::Duration::from_secs(1),
            peak: None,
        };
        let data = csv(&w.samples);
        let row = data.lines().nth(1).unwrap();
        assert_eq!(row.split(',').count(), COLUMNS.len());
        assert_eq!(row.split(',').nth(3), Some(""));
        assert!(row.ends_with(",0"));
        let result = summary(crate::profile("--baseline").unwrap(), &w, 0, true, "");
        assert!(!result.complete);
        assert!(result.markdown.contains("Incomplete"));
        assert_eq!(mib(Some(1536)), "1.500 MiB");
        assert_eq!(mib(None), "unavailable");
    }
    #[test]
    fn collisions_preserve_evidence() {
        let root = std::env::temp_dir().join(format!("benchmark-unit-{}", std::process::id()));
        private_dir(&root).unwrap();
        let first = allocate(&root, 1).unwrap();
        let file = first.join("samples.csv");
        write_new(&file, "original").unwrap();
        assert_ne!(first, allocate(&root, 1).unwrap());
        assert!(write_new(&file, "replacement").is_err());
        assert_eq!(fs::read_to_string(file).unwrap(), "original");
        let run = allocate(&root, 2).unwrap();
        let pending = run.join("summary.pending");
        write_new(&pending, "interrupted").unwrap();
        let result = Summary {
            complete: true,
            markdown: "Complete".into(),
            terminal: String::new(),
        };
        assert!(save(&run, "environment", "csv", &result).is_err());
        assert!(!run.join("summary.md").exists());
        assert_eq!(fs::read_to_string(pending).unwrap(), "interrupted");
        fs::remove_dir_all(root).unwrap();
    }
}

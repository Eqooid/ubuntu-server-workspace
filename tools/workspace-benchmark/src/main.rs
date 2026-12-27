#![forbid(unsafe_code)]

mod cpu;
mod environment;
mod memory;
mod process;
mod report;
mod statistics;
#[cfg(target_os = "linux")]
mod storage;

use std::{
    env, fs,
    io::{self, Write},
    process::ExitCode,
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

const HELP: &str = "Usage: workspace-benchmark [OPTION]
  -h, --help     Display help
  -V, --version  Display version
  --quick        Verify collection for 15 seconds
  --standard     Measure for 60 seconds
  --baseline     Measure for 300 seconds after boot stabilization

Linux measurements sample every second. Reports use benchmark-results/
in a secure checkout or private user state.";

#[derive(Clone, Copy)]
struct Profile {
    name: &'static str,
    seconds: u64,
}
fn profile(arg: &str) -> Option<Profile> {
    let (name, seconds) = match arg {
        "--quick" => ("quick", 15),
        "--standard" => ("standard", 60),
        "--baseline" => ("baseline", 300),
        _ => return None,
    };
    Some(Profile { name, seconds })
}

fn main() -> ExitCode {
    let mut args = env::args_os().skip(1);
    let first = args.next().unwrap_or_else(|| "--help".into());
    let arg = first.to_str().unwrap_or("");
    let result = match arg {
        _ if args.next().is_some() => return usage_error(),
        "--help" | "-h" => writeln!(io::stdout(), "{HELP}"),
        "--version" | "-V" => writeln!(
            io::stdout(),
            "workspace-benchmark {}",
            env!("CARGO_PKG_VERSION")
        ),
        _ => match profile(arg) {
            None => return usage_error(),
            Some(p) if cfg!(target_os = "linux") => run(p),
            Some(_) => Err(io::Error::other("measurement requires Linux procfs")),
        },
    };
    if let Err(err) = result {
        let _ = writeln!(io::stderr(), "error: {}", err.to_string().escape_default());
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

fn usage_error() -> ExitCode {
    let _ = writeln!(
        io::stderr(),
        "error: expected one option. Try workspace-benchmark --help."
    );
    ExitCode::from(2)
}

struct Sample {
    index: u64,
    elapsed: Duration,
    interval: Duration,
    cpu: Option<cpu::Delta>,
    memory: memory::Memory,
    switches: Option<f64>,
    running: Option<u64>,
    blocked: Option<u64>,
    processes: Option<process::Inventory>,
    rss: Option<u64>,
    observer_cpu: Option<f64>,
}

impl Sample {
    fn valid(&self) -> bool {
        self.cpu.is_some() && self.memory.unavailable.is_some() && self.memory.free.is_some()
    }

    fn delayed(&self) -> bool {
        self.elapsed > Duration::from_secs(self.index) + Duration::from_millis(100)
    }
}

fn system_cpu() -> cpu::Stat {
    cpu::parse(&fs::read_to_string("/proc/stat").unwrap_or_default())
}

#[derive(Clone, Copy)]
struct Reading {
    ticks: Option<u64>,
    time: Instant,
}

impl Reading {
    fn capture() -> Self {
        let ticks = fs::read_to_string("/proc/self/stat")
            .ok()
            .and_then(|s| process::ticks(&s));
        Self {
            ticks,
            time: Instant::now(),
        }
    }

    fn since(self, start: Self, hz: Option<u64>) -> Option<f64> {
        process::utilization(
            start.ticks,
            self.ticks,
            (self.time - start.time).as_secs_f64(),
            hz,
        )
    }
}

fn next_slot(elapsed: Duration, last: u64) -> u64 {
    (elapsed.as_secs() + 1).max(last + 1)
}

struct Window {
    samples: Vec<Sample>,
    observer_cpu: Option<f64>,
    observer_elapsed: Duration,
    peak: Option<u64>,
}

fn measure(seconds: u64, hz: Option<u64>) -> Window {
    let mut samples = Vec::with_capacity(seconds as usize);
    let initial = Reading::capture();
    let mut observer = initial;
    let mut prev = system_cpu();
    let start = Instant::now();
    let mut previous = Duration::ZERO;
    let mut index = 1;
    while index <= seconds {
        thread::sleep(Duration::from_secs(index).saturating_sub(start.elapsed()));
        let current = system_cpu();
        let elapsed = start.elapsed();
        // A late wake represents one longer observation, never a burst of catch-up reads.
        index = elapsed.as_secs().clamp(index, seconds);
        let interval = elapsed - previous;
        let dt = interval.as_secs_f64();
        let memory = memory::parse(&fs::read_to_string("/proc/meminfo").unwrap_or_default());
        let rss = fs::read_to_string("/proc/self/status")
            .ok()
            .and_then(|s| memory::kib(&s, "VmRSS:"));
        let mut sample = Sample {
            index,
            elapsed,
            interval,
            cpu: cpu::delta(&prev, &current),
            memory,
            switches: cpu::rate(prev.switches, current.switches, dt),
            running: current.running,
            blocked: current.blocked,
            processes: if index.is_multiple_of(5) {
                process::inventory(false)
            } else {
                None
            },
            rss,
            observer_cpu: None,
        };
        // Close the observer interval only after all scheduled reads, including slot 15/60/300.
        let end = Reading::capture();
        sample.observer_cpu = end.since(observer, hz);
        observer = end;
        samples.push(sample);
        prev = current;
        previous = elapsed;
        index = next_slot(start.elapsed(), index);
    }
    Window {
        samples,
        observer_cpu: observer.since(initial, hz),
        observer_elapsed: observer.time - initial.time,
        peak: process::observer().peak,
    }
}

fn run(p: Profile) -> io::Result<()> {
    let uptime = environment::uptime();
    if p.name == "baseline"
        && let Some(t) = uptime.filter(|t| *t < 120.)
    {
        return Err(io::Error::other(format!(
            "retry baseline in {} seconds after stabilization",
            (120. - t).ceil()
        )));
    }
    let path = report::reserve()?;
    let location = path.to_string_lossy().escape_default().to_string();
    writeln!(
        io::stdout(),
        "Profile      {}\nDuration     {} s at 1 s intervals\nReport       {location}\nCollecting measurements...",
        p.name,
        p.seconds
    )?;
    let hz = environment::hz();
    let metadata = environment::metadata(uptime, hz);
    let before = environment::snapshot();
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(io::Error::other)?
        .as_secs();
    let window = measure(p.seconds, hz);
    let after = environment::snapshot();
    let candidate = uptime.is_some_and(|t| t >= 120.)
        && before.headless_candidate
        && after.headless_candidate
        && !metadata.wsl
        && !cfg!(debug_assertions);
    let inventory = format!("Before\n{}\nAfter\n{}", before.text, after.text);
    let environment = format!(
        "start_unix_s={timestamp}\n{}\n{inventory}\n{}\n",
        metadata.text,
        report::LIMITS
    );
    let result = report::summary(p, &window, timestamp, candidate, &inventory);
    report::save(&path, &environment, &report::csv(&window.samples), &result)?;
    write!(io::stdout(), "{}", result.terminal)?;
    if !result.complete {
        return Err(io::Error::other(
            "incomplete intervals or invalid CPU/memory data. Check procfs and retry",
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn observer_uses_post_inventory_counter_and_time() {
        let start = Reading {
            ticks: Some(10),
            time: Instant::now(),
        };
        let previous = Reading {
            ticks: Some(20),
            time: start.time + Duration::from_secs(1),
        };
        // The final sample includes 15 ticks and 250 ms spent on its inventory.
        let end = Reading {
            ticks: Some(55),
            time: start.time + Duration::from_millis(2250),
        };
        assert_eq!(end.since(start, Some(200)), Some(10.));
        assert_eq!(end.since(previous, Some(200)), Some(14.));
        assert_eq!(end.since(start, None), None);
        assert_eq!(end.since(start, Some(0)), None);
        assert_eq!(end.since(end, Some(200)), None);
        for ticks in [None, Some(9)] {
            assert_eq!(Reading { ticks, ..end }.since(start, Some(200)), None);
        }
        assert_eq!(
            end.since(
                Reading {
                    ticks: None,
                    ..start
                },
                Some(200)
            ),
            None
        );
    }
    #[test]
    fn profiles_and_deadlines() {
        for (name, n) in [("--quick", 15), ("--standard", 60), ("--baseline", 300)] {
            assert_eq!(profile(name).unwrap().seconds, n);
            let mut slot = next_slot(Duration::ZERO, 0);
            let mut count = 0;
            while slot <= n {
                count += 1;
                slot = next_slot(Duration::from_secs(slot), slot);
            }
            assert_eq!(count, n);
        }
        assert_eq!(next_slot(Duration::from_millis(3300), 1), 4);
    }
}

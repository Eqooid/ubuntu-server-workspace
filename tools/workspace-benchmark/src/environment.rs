use crate::{
    memory, process,
    report::{display, mib},
};
use std::{env, fs, process::Command};

const NA: &str = "unavailable";
const UNITS: [&str; 8] = [
    "docker.service",
    "containerd.service",
    "ssh.service",
    "ssh.socket",
    "systemd-logind.service",
    "ModemManager.service",
    "udisks2.service",
    "display-manager.service",
];

fn query(program: &str, args: &[&str]) -> Result<String, &'static str> {
    let out = Command::new("/usr/bin/timeout")
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .env("LC_ALL", "C")
        .args(["-k", "1", "3", program])
        .args(args)
        .output()
        .map_err(|_| NA)?;
    let data = String::from_utf8(out.stdout).map_err(|_| NA)?;
    if out.status.success()
        || (program == "systemd-detect-virt"
            && data.trim() == "none"
            && out.status.code() == Some(1))
    {
        return Ok(data.trim().to_owned());
    }
    let err = String::from_utf8_lossy(&out.stderr).to_ascii_lowercase();
    if err.contains("permission denied") || err.contains("access denied") {
        Err("denied")
    } else if err.contains("not been booted")
        || err.contains("failed to connect")
        || matches!(out.status.code(), Some(124 | 126 | 127 | 137))
    {
        Err(NA)
    } else {
        Err("unknown")
    }
}

fn token(value: &str) -> &str {
    if (1..=80).contains(&value.len())
        && value
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b".-+_".contains(&c))
    {
        value
    } else {
        NA
    }
}

pub fn hz() -> Option<u64> {
    query("getconf", &["CLK_TCK"])
        .ok()?
        .parse()
        .ok()
        .filter(|n| *n > 0)
}

pub fn uptime() -> Option<f64> {
    fs::read_to_string("/proc/uptime")
        .ok()?
        .split_whitespace()
        .next()?
        .parse::<f64>()
        .ok()
        .filter(|v| v.is_finite() && *v >= 0.)
}

pub struct Metadata {
    pub text: String,
    pub wsl: bool,
}

pub fn metadata(uptime: Option<f64>, hz: Option<u64>) -> Metadata {
    let os = fs::read_to_string("/etc/os-release").unwrap_or_default();
    let field = |key: &str| {
        token(
            os.lines()
                .find_map(|l| l.strip_prefix(key))
                .unwrap_or("")
                .trim_matches('"'),
        )
    };
    let kernel = fs::read_to_string("/proc/sys/kernel/osrelease").unwrap_or_default();
    let virt = if kernel.to_ascii_lowercase().contains("microsoft") {
        "wsl".to_string()
    } else {
        query("systemd-detect-virt", &[]).unwrap_or_default()
    };
    let target = query("systemctl", &["--no-ask-password", "get-default"]).unwrap_or_default();
    let rev = query("git", &["rev-parse", "--verify", "HEAD"]).unwrap_or_default();
    let git = if matches!(rev.len(), 40 | 64) && rev.bytes().all(|c| c.is_ascii_hexdigit()) {
        &rev
    } else {
        NA
    };
    let mem = memory::parse(&fs::read_to_string("/proc/meminfo").unwrap_or_default());
    let cpus = fs::read_to_string("/proc/stat")
        .ok()
        .map(|s| crate::cpu::parse(&s).cpus.len())
        .filter(|n| *n > 0);
    let text = format!(
        "version={}\nworking_tree_head={git}\nbuild={}\nos={} {}\nkernel={}\narchitecture={}\nlogical_cpus={}\nram_kib={}\nswap_kib={}\nvirtualization={}\nuptime_s={}\nboot_target={}\nclock_ticks_per_s={}\n",
        env!("CARGO_PKG_VERSION"),
        if cfg!(debug_assertions) {
            "debug"
        } else {
            "release"
        },
        field("ID="),
        field("VERSION_ID="),
        token(kernel.trim()),
        env::consts::ARCH,
        display(cpus),
        display(mem.total),
        display(mem.swap),
        token(&virt),
        display(uptime),
        token(&target),
        display(hz)
    );
    Metadata {
        text,
        wsl: virt == "wsl",
    }
}

fn storage() -> Option<String> {
    let df = query("df", &["-k", "--output=fstype,size,avail", "/"]).ok()?;
    let mut f = df.lines().nth(1)?.split_ascii_whitespace();
    let kind = token(f.next()?);
    let total = mib(Some(f.next()?.parse().ok()?));
    let free = mib(Some(f.next()?.parse().ok()?));
    Some(format!("{kind}, {total} total, {free} available"))
}

fn service(block: &str) -> &'static str {
    if block.lines().any(|s| s == "LoadState=not-found") {
        return "missing";
    }
    for line in block.lines() {
        match line {
            "ActiveState=active" => return "active",
            "ActiveState=inactive" => return "inactive",
            "ActiveState=failed" => return "failed",
            _ => (),
        }
    }
    "unknown"
}

// Read only the session type for aggregate evidence. Never emit session IDs.
fn graphical_sessions() -> Option<usize> {
    let mut count = 0;
    for entry in fs::read_dir("/run/systemd/sessions").ok()? {
        let entry = entry.ok()?;
        if !entry.file_type().ok()?.is_file() {
            continue;
        }
        let data = fs::read_to_string(entry.path()).ok()?;
        match data.lines().find_map(|l| l.strip_prefix("TYPE="))? {
            "wayland" | "x11" | "mir" => count += 1,
            "tty" | "unspecified" => (),
            _ => return None,
        }
    }
    Some(count)
}

pub struct Snapshot {
    pub text: String,
    pub headless_candidate: bool,
}

pub fn snapshot() -> Snapshot {
    let mut args = vec![
        "--no-ask-password",
        "show",
        "-p",
        "LoadState",
        "-p",
        "ActiveState",
    ];
    args.extend(UNITS);
    let states = query("systemctl", &args);
    let mut text = format!("Root filesystem = {}\n", storage().as_deref().unwrap_or(NA));
    let mut manager = "unknown";
    let blocks: Vec<_> = states.as_deref().unwrap_or("").split("\n\n").collect();
    for (i, unit) in UNITS.iter().enumerate() {
        let state = match &states {
            Err(reason) => *reason,
            Ok(_) if blocks.len() == UNITS.len() => service(blocks[i]),
            _ => "unknown",
        };
        text.push_str(&format!("{unit} = {state}\n"));
        if *unit == "display-manager.service" {
            manager = state
        }
    }
    let shell = ["DISPLAY", "WAYLAND_DISPLAY"]
        .iter()
        .any(|k| env::var_os(k).is_some_and(|s| !s.is_empty()))
        || matches!(
            env::var("XDG_SESSION_TYPE").as_deref(),
            Ok("x11" | "wayland" | "mir")
        );
    let sessions = graphical_sessions();
    text.push_str(&format!(
        "Shell graphics hint = {shell}\nVisible graphical sessions = {}\n",
        display(sessions)
    ));
    if let Some(p) = process::inventory(true) {
        text.push_str(&format!(
            "Visible processes = {}, threads = {}\n\
             Fully inspected = {}, denied = {}, disappeared = {}, unavailable = {}\n\
             Readable RSS = {} ({} processes)\nReadable PSS = {} ({} processes)\n",
            p.candidates,
            display(p.threads),
            p.inspected,
            p.denied,
            p.gone,
            p.unavailable,
            mib(p.rss),
            p.rss_count,
            mib(p.pss),
            p.pss_count
        ));
    } else {
        text.push_str("Process inventory unavailable\n")
    }
    let obs = process::observer();
    text.push_str(&format!(
        "Observer RSS = {}, peak RSS = {}, PSS = {}\n",
        mib(obs.rss),
        mib(obs.peak),
        mib(obs.pss)
    ));
    Snapshot {
        text,
        headless_candidate: !shell
            && sessions == Some(0)
            && matches!(manager, "inactive" | "missing"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sanitized_inventory() {
        for bad in ["", "/private/path", "a\nkey", "x\x1b[2J", "a@b"] {
            assert_eq!(token(bad), NA)
        }
        assert_eq!(token("6.8.0-abc"), "6.8.0-abc");
        assert_eq!(
            service("LoadState=not-found\nActiveState=inactive"),
            "missing"
        );
        assert_eq!(service("LoadState=loaded\nActiveState=active"), "active");
    }
}

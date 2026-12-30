//! Optional native attribution. Keep names, arguments and environments out of reports.
use crate::{memory::kib, process::ticks};
use std::{collections::HashMap, fmt::Write, fs, io, path::PathBuf, time::Instant};

#[derive(Clone, Copy, PartialEq, Eq)]
struct Identity {
    pid: u32,
    start: u64,
}

struct Task {
    id: Identity,
    parent: u32,
    role: &'static str,
    own: u64,
    waited: u64,
}

fn parse(pid: u32, text: &str) -> Option<Task> {
    let (prefix, suffix) = text.rsplit_once(')')?;
    let name = prefix.split_once('(')?.1;
    let role = match name {
        "desktop-session" => "supervisor",
        "sway" => "sway",
        "workspace-home" => "home",
        "foot" => "foot",
        "bash" | "dash" | "zsh" | "fish" | "sh" => "shell",
        "systemd-logind" => "logind",
        "systemd-udevd" => "udev",
        "dbus-daemon" | "dbus-broker" => "bus",
        "systemd" if pid != 1 => "manager",
        "containerd" | "dockerd" | "sshd" | "cron" | "apt" | "unattended-upgr" => "background",
        _ => "helper",
    };
    let mut fields = suffix.split_ascii_whitespace();
    let parent = fields.nth(1)?.parse().ok()?;
    // Fields 16 and 17 cover reaped children, distinct from live descendants.
    let user: u64 = fields.nth(11)?.parse().ok()?;
    let waited = user.checked_add(fields.next()?.parse().ok()?)?;
    let start = fields.nth(4)?.parse().ok()?;
    Some(Task {
        id: Identity { pid, start },
        parent,
        role,
        own: ticks(text)?,
        waited,
    })
}

fn task(pid: u32) -> Option<Task> {
    let data = fs::read(format!("/proc/{pid}/stat")).ok()?;
    parse(pid, &String::from_utf8_lossy(&data))
}

fn owned<'a>(mut t: &'a Task, all: &'a HashMap<u32, Task>, root: Identity) -> bool {
    for _ in 0..64 {
        if t.id == root {
            return true;
        }
        let Some(parent) = all.get(&t.parent) else {
            break;
        };
        if parent.id.start > t.id.start {
            break;
        }
        t = parent;
    }
    false
}

fn scope_usage() -> Option<PathBuf> {
    let data = fs::read_to_string("/proc/self/cgroup").ok()?;
    let relative = data.trim().strip_prefix("0::/")?;
    if !relative.ends_with(".scope") || relative.split('/').any(|s| matches!(s, "" | "." | "..")) {
        return None;
    }
    Some(
        PathBuf::from("/sys/fs/cgroup")
            .join(relative)
            .join("cpu.stat"),
    )
}

pub struct Trace {
    pub csv: String,
    root: Option<Identity>,
    scope: Option<PathBuf>,
}

fn cell(n: Option<u64>) -> String {
    n.map(|n| n.to_string()).unwrap_or_default()
}

impl Trace {
    pub fn new(pid: u32) -> io::Result<Self> {
        let root = if pid == 0 {
            None
        } else {
            let root = task(pid)
                .filter(|t| matches!(t.role, "supervisor" | "sway"))
                .ok_or_else(|| {
                    io::Error::other("expected a live desktop-session or standalone Sway root")
                })?;
            Some(root.id)
        };
        Ok(Self {
            root,
            scope: scope_usage(),
            csv: "index,elapsed_ns,group,role,pid,start_ticks,parent,ticks,waited_ticks,pss_kib,rss_kib,scope_usec,unreadable,swap_in,swap_out\n".into(),
        })
    }

    pub fn capture(&mut self, index: u64, start: Instant) {
        let elapsed = start.elapsed().as_nanos();
        let usage = self
            .scope
            .as_ref()
            .and_then(|p| fs::read_to_string(p).ok())
            .and_then(|s| {
                s.lines()
                    .find_map(|l| l.strip_prefix("usage_usec ")?.parse().ok())
            });
        let vm = fs::read_to_string("/proc/vmstat").unwrap_or_default();
        let counter = |key: &str| cell(vm.lines().find_map(|l| l.strip_prefix(key)?.parse().ok()));
        let mut missing = 0;
        let mut all = HashMap::new();
        let mut complete = false;
        if let Ok(entries) = fs::read_dir("/proc") {
            complete = true;
            for entry in entries {
                let Ok(entry) = entry else {
                    missing += 1;
                    continue;
                };
                let Ok(pid) = entry.file_name().to_string_lossy().parse() else {
                    continue;
                };
                if all.len() >= 8192 {
                    complete = false;
                    break;
                }
                if let Some(t) = task(pid) {
                    all.insert(pid, t);
                } else {
                    missing += 1;
                }
            }
        }
        if let Some(root) = self.root {
            complete &= all.get(&root.pid).is_some_and(|t| t.id == root);
        }
        let mut count = 0;
        for t in all.values() {
            let group = if self.root.is_some_and(|root| owned(t, &all, root)) {
                "session"
            } else {
                match t.role {
                    "bus" | "manager" | "udev" | "logind" => "shared",
                    "background" => "workload",
                    "supervisor" | "sway" | "foot" | "home" => "other_gui",
                    _ => continue,
                }
            };
            if count >= 64 {
                complete = false;
                break;
            }
            count += 1;
            let Identity { pid, start } = t.id;
            let maps = fs::read_to_string(format!("/proc/{pid}/smaps_rollup")).unwrap_or_default();
            // A protected service can still expose approximate RSS. Never fill PSS from it.
            let rss = kib(&maps, "Rss:").or_else(|| {
                let status = fs::read_to_string(format!("/proc/{pid}/status")).ok()?;
                kib(&status, "VmRSS:")
            });
            if !task(pid).is_some_and(|now| now.id == t.id && now.parent == t.parent) {
                missing += 1;
                if group != "workload" {
                    complete = false;
                }
                continue;
            }
            let _ = writeln!(
                self.csv,
                "{index},{elapsed},{group},{},{pid},{start},{},{},{},{},{},,,,",
                t.role,
                t.parent,
                t.own,
                t.waited,
                cell(kib(&maps, "Pss:")),
                cell(rss)
            );
        }
        let status = if complete { "ok" } else { "incomplete" };
        let _ = writeln!(
            self.csv,
            "{index},{elapsed},scan,{status},,,,,,,,{},{missing},{},{}",
            cell(usage),
            counter("pswpin "),
            counter("pswpout ")
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identity_and_reaped_ticks() {
        let t = parse(
            10,
            "10 (my ) job) S 7 0 0 0 0 0 0 0 0 0 11 12 13 14 0 0 0 0 500",
        )
        .unwrap();
        assert_eq!((t.parent, t.id.start, t.own, t.waited), (7, 500, 23, 27));
        assert!(parse(10, "10 (broken) R 7").is_none());
    }

    #[test]
    fn ancestry_is_pinned_to_start_time() {
        let make = |pid, parent, start| Task {
            id: Identity { pid, start },
            parent,
            role: "helper",
            own: 0,
            waited: 0,
        };
        let root = make(1, 0, 10).id;
        let all = HashMap::from([(1, make(1, 0, 10)), (2, make(2, 1, 20))]);
        assert!(owned(&make(3, 2, 30), &all, root));
        assert!(!owned(&make(3, 2, 15), &all, root));
        assert!(!owned(&make(3, 2, 30), &all, Identity { pid: 1, start: 5 }));
        assert!(!owned(&make(3, 4, 30), &all, root));
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn trace_includes_initial_and_scheduled_scans() {
        let mut t = Trace::new(0).unwrap();
        let start = Instant::now();
        t.capture(0, start);
        t.capture(2, start);
        assert!(t.csv.lines().all(|l| l.split(',').count() == 15));
        assert_eq!(t.csv.lines().filter(|l| l.contains(",scan,")).count(), 2);
        assert!(t.csv.lines().last().unwrap().starts_with("2,"));
        assert_eq!(cell(None), "");
    }
}

use super::{
    Finding::{self, *},
    SWAY, contents, field, properties,
};
use std::os::unix::fs::MetadataExt;
use std::{env, fs, io, path::Path};

pub(super) fn identity(status: Option<&str>) -> Option<(u32, u32)> {
    let mut ids = status?
        .lines()
        .find_map(|line| line.strip_prefix("Uid:"))?
        .split_whitespace();
    Some((ids.next()?.parse().ok()?, ids.next()?.parse().ok()?))
}

#[derive(Debug, PartialEq, Eq)]
struct Terminal {
    device: i32,
    foreground: bool,
}

fn terminal(stat: &str) -> Option<Terminal> {
    // comm may contain spaces or ')'. Fields 5, 7 and 8 are pgrp, tty_nr and tpgid.
    let mut fields = stat.rsplit_once(')')?.1.split_ascii_whitespace();
    let group: i32 = fields.nth(2)?.parse().ok()?;
    let device = fields.nth(1)?.parse().ok()?;
    let foreground = group > 0 && group == fields.next()?.parse::<i32>().ok()?;
    Some(Terminal { device, foreground })
}

fn console(tty: Option<&Terminal>, active: Option<&str>) -> Result<i32, Finding> {
    let Some(tty) = tty else {
        return Err(Unknown(
            "Cannot inspect the controlling terminal. Check procfs access.",
        ));
    };
    // Linux numbered VTs are character devices 4:1 through 4:63.
    if !(0x401..=0x43f).contains(&tty.device) {
        return Err(Fail(
            "No controlling Linux VT. Sign in through a local virtual terminal.",
        ));
    }
    let vt = tty.device - 0x400;
    if !tty.foreground {
        return Err(Fail("Background process. Run the check in the foreground."));
    }
    let Some(active) = active.and_then(|s| s.trim().strip_prefix("tty")?.parse::<i32>().ok())
    else {
        return Err(Unknown(
            "Cannot verify the foreground VT. Check tty0 sysfs access.",
        ));
    };
    if active != vt {
        return Err(Fail(
            "Controlling VT is inactive. Return to the active local session.",
        ));
    }
    Ok(vt)
}

fn loginctl(operation: &str, object: &str, fields: &str) -> Option<String> {
    let mut args = vec!["--no-pager", "--no-ask-password", "--all"];
    for key in fields.split(',') {
        args.extend(["-p", key]);
    }
    args.extend([operation, object]);
    properties("/usr/bin/loginctl", &args)
}

fn session(data: Option<&str>, uid: Option<u32>, vt: Option<i32>) -> Result<&str, Finding> {
    let unknown =
        Unknown("Cannot verify the caller's logind session. Check loginctl and sign in locally.");
    let Some(data) = data else {
        return Err(unknown);
    };
    if field(data, "Remote") == Some("yes") {
        return Err(Fail(
            "Remote logind session. Sign in through a local virtual terminal.",
        ));
    }
    if matches!(field(data, "Type"), Some("wayland" | "x11" | "mir"))
        || field(data, "Display").is_some_and(|v| !v.is_empty())
    {
        return Err(Fail(
            "Graphical session already present. Return to a text console.",
        ));
    }
    if field(data, "Active") == Some("no")
        || matches!(field(data, "State"), Some("online" | "closing"))
    {
        return Err(Fail(
            "Inactive logind session. Return to the active local session.",
        ));
    }
    let owner = field(data, "User").and_then(|s| s.parse().ok());
    if owner.is_none()
        || field(data, "Remote") != Some("no")
        || field(data, "Active") != Some("yes")
        || field(data, "State") != Some("active")
        || field(data, "Class").is_none()
        || field(data, "Type").is_none()
    {
        return Err(unknown);
    }
    if owner != uid || field(data, "Class") != Some("user") || field(data, "Type") != Some("tty") {
        return Err(Fail(
            "Expected the caller's own text login. Sign in directly on a local VT.",
        ));
    }
    if let Some(vt) = vt
        && (field(data, "VTNr").and_then(|s| s.parse().ok()) != Some(vt)
            || field(data, "TTY").and_then(|s| s.strip_prefix("tty")?.parse().ok()) != Some(vt))
    {
        return Err(Fail(
            "Login and controlling VT differ. Return to the original local console.",
        ));
    }
    match field(data, "Seat") {
        Some("") => Err(Fail("No local seat. Sign in at the physical console.")),
        Some(name)
            if name.starts_with("seat")
                && name.len() <= 255
                && name
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_') =>
        {
            Ok(name)
        }
        _ => Err(unknown),
    }
}

fn active_seat(id: Option<&str>, seat: Option<&str>) -> Finding {
    let Some((id, data)) = id.filter(|s| !s.is_empty()).zip(seat) else {
        return Unknown("Cannot inspect the active seat. Check logind and loginctl.");
    };
    match (
        field(data, "ActiveSession"),
        field(data, "CanTTY"),
        field(data, "CanGraphical"),
    ) {
        (Some(active), _, _) if active != id => {
            Fail("Another session or no session owns the seat. Return to the active console.")
        }
        (_, Some("no"), _) | (_, _, Some("no")) => {
            Fail("Seat lacks VT or graphics support. Check local seat devices.")
        }
        (Some(_), Some("yes"), Some("yes")) => {
            Pass("Logind confirms an active local text session and graphical seat.")
        }
        _ => Unknown("Incomplete seat information. Check logind and loginctl."),
    }
}

// Standalone Sway can leave logind's session Type set to tty. Limit this
// additional check to the caller's own scope, user, executable and terminal.
fn sway_on_console(uid: u32, tty: &Terminal) -> Option<bool> {
    let groups = contents("/proc/self/cgroup")?;
    let group = groups.lines().find_map(|line| line.strip_prefix("0::/"))?;
    if !group
        .split('/')
        .all(|part| !matches!(part, "" | "." | ".."))
        || !group
            .split('/')
            .any(|part| part.starts_with("session-") && part.ends_with(".scope"))
    {
        return None;
    }
    let pids = contents(Path::new("/sys/fs/cgroup").join(group).join("cgroup.procs"))?;
    conflicting_process(&pids, |pid| {
        let path = Path::new("/proc").join(pid.to_string());
        if path.metadata()?.uid() != uid {
            return Ok(false);
        }
        let stat = super::read(fs::File::open(path.join("stat"))?)?;
        let other = terminal(&stat).ok_or(io::ErrorKind::InvalidData)?;
        Ok(other.device == tty.device && fs::read_link(path.join("exe"))? == Path::new(SWAY))
    })
}

fn conflicting_process(pids: &str, matches: impl Fn(u32) -> io::Result<bool>) -> Option<bool> {
    if pids.is_empty() {
        return None;
    }
    for (index, line) in pids.lines().enumerate() {
        if index >= 512 {
            return None;
        }
        let pid = line.parse::<u32>().ok()?;
        match matches(pid) {
            Ok(true) => return Some(true),
            Ok(false) => {}
            // A process can exit between the scope snapshot and procfs lookup.
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(_) => return None,
        }
    }
    Some(false)
}

pub(super) fn inspect(uid: Option<u32>, checks: &mut Vec<Finding>) -> Option<String> {
    let tty = contents("/proc/self/stat").and_then(|s| terminal(&s));
    let vt = match console(
        tty.as_ref(),
        contents("/sys/class/tty/tty0/active").as_deref(),
    ) {
        Ok(vt) => {
            checks.push(Pass("Foreground process on the active local VT."));
            Some(vt)
        }
        Err(issue) => {
            checks.push(issue);
            None
        }
    };
    let data = loginctl(
        "show-session",
        "self",
        "Id,User,Class,Type,Display,Remote,State,Active,Seat,TTY,VTNr",
    );
    let login = data.as_deref();
    if ["SSH_CONNECTION", "SSH_TTY", "SSH_CLIENT"]
        .iter()
        .any(|key| env::var_os(key).is_some_and(|v| !v.is_empty()))
    {
        checks.push(Warn(
            "SSH indicators present. Only a verified local console is eligible.",
        ));
    }
    let seat = match session(login, uid, vt) {
        Ok(name) => name,
        Err(issue) => {
            checks.push(issue);
            return None;
        }
    };
    let info = loginctl("show-seat", seat, "ActiveSession,CanTTY,CanGraphical");
    let status = active_seat(login.and_then(|s| field(s, "Id")), info.as_deref());
    let active = !status.blocking() && vt.is_some();
    checks.push(status);
    if active && let Some((uid, tty)) = uid.zip(tty.as_ref()) {
        checks.push(match sway_on_console(uid, tty) {
            Some(true) => {
                Fail("Sway is already running on this console. Return to the existing session.")
            }
            Some(false) => Pass("No conflicting Sway process detected on this console."),
            None => Unknown("Cannot inspect the session scope. Check cgroup v2 access."),
        });
    }
    active.then(|| seat.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOGIN: &str = "Id=c8\nUser=42\nClass=user\nType=tty\nDisplay=\nRemote=no\nState=active\nActive=yes\nSeat=seat-lab\nTTY=tty3\nVTNr=3";
    const SEAT: &str = "ActiveSession=c8\nCanTTY=yes\nCanGraphical=yes";

    #[test]
    fn active_local_console() {
        let tty = terminal("20 (name with ) spaces) R 19 20 2 1027 20 0").unwrap();
        let vt = console(Some(&tty), Some("tty3\n")).unwrap();
        assert_eq!(session(Some(LOGIN), Some(42), Some(vt)), Ok("seat-lab"));
        assert!(!active_seat(field(LOGIN, "Id"), Some(SEAT)).blocking());
    }

    #[test]
    fn requires_controlling_vt_and_foreground_group() {
        for stat in [
            "bad",
            "2 (x) S 1 2 2 0 -1",
            "2 (x) S 1 2 2 34816 2",
            "2 (x) S 1 2 2 1027 1",
            "2 (x) S 1 2 2 1028 2",
        ] {
            assert!(console(terminal(stat).as_ref(), Some("tty3")).is_err());
        }
        assert!(matches!(
            console(terminal("2 (x) S 1 2 2 1027 2").as_ref(), None),
            Err(Unknown(_))
        ));
    }

    #[test]
    fn login_must_be_local_active_owned_text_and_on_the_same_vt() {
        for (from, to) in [
            ("User=42", "User=24"),
            ("Remote=no", "Remote=yes"),
            ("Active=yes", "Active=no"),
            ("State=active", "State=online"),
            ("Seat=seat-lab", "Seat="),
            ("TTY=tty3", "TTY=tty4"),
            ("VTNr=3", "VTNr=4"),
            ("Type=tty", "Type=wayland"),
            ("Type=tty", "Type=x11"),
            ("Display=", "Display=:0"),
            ("Class=user", "Class=greeter"),
            ("Remote=no", ""),
            ("Seat=seat-lab", "Seat=--help"),
        ] {
            let data = LOGIN.replace(from, to);
            assert!(
                session(Some(&data), Some(42), Some(3)).is_err(),
                "{from} -> {to}"
            );
        }
        assert!(matches!(session(None, Some(42), Some(3)), Err(Unknown(_))));
        assert!(active_seat(Some("c9"), Some(SEAT)).blocking());
        assert!(active_seat(Some("c8"), None).blocking());
        assert!(
            active_seat(
                Some("c8"),
                Some(&SEAT.replace("CanGraphical=yes", "CanGraphical=no"))
            )
            .blocking()
        );
    }

    #[test]
    fn scope_scan_distinguishes_conflicts_exits_and_inspection_errors() {
        let lookup = |pid| match pid {
            1 => Ok(false),
            2 => Err(io::ErrorKind::NotFound.into()),
            3 => Ok(true),
            _ => Err(io::ErrorKind::PermissionDenied.into()),
        };
        assert_eq!(conflicting_process("1\n2", lookup), Some(false));
        assert_eq!(conflicting_process("1\n3", lookup), Some(true));
        assert_eq!(conflicting_process("4", lookup), None);
        assert_eq!(conflicting_process("?", lookup), None);
    }
}

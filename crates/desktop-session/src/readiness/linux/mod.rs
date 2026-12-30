mod devices;
mod session;

use super::Finding::{self, *};
use std::env;
use std::fs::File;
use std::io::{self, Read};
use std::os::unix::fs::MetadataExt;
use std::path::Path;
use std::process::{Command, Stdio};

pub(crate) const SWAY: &str = "/usr/bin/sway";
const LIMIT: u64 = 64 * 1024;

pub(crate) struct LocalSession {
    pub uid: u32,
    pub seat: String,
}

pub(super) fn ssh_present() -> bool {
    ["SSH_CONNECTION", "SSH_TTY", "SSH_CLIENT"]
        .iter()
        .any(|key| env::var_os(key).is_some_and(|v| !v.is_empty()))
}

fn read(source: impl Read) -> io::Result<String> {
    let mut text = String::new();
    source.take(LIMIT + 1).read_to_string(&mut text)?;
    if text.len() as u64 > LIMIT {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(text)
}

fn contents(path: impl AsRef<Path>) -> Option<String> {
    read(File::open(path).ok()?).ok()
}

// Only fixed programs and structured arguments. Discard helper diagnostics and
// inherited bus, loader, pager and localization settings.
fn query(program: &str, args: &[&str]) -> Option<(i32, String)> {
    let mut child = Command::new("/usr/bin/timeout")
        .args(["--kill-after=1", "2", program])
        .args(args)
        .env_clear()
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .stdout(Stdio::piped())
        .spawn()
        .ok()?;
    let output = child.stdout.take().and_then(|pipe| read(pipe).ok());
    let status = child.wait().ok()?;
    Some((status.code()?, output?))
}

fn properties(program: &str, args: &[&str]) -> Option<String> {
    query(program, args)
        .filter(|(code, _)| *code == 0)
        .map(|(_, text)| text)
}

fn access(args: &[&str]) -> Option<bool> {
    match query("/usr/bin/test", args)?.0 {
        0 => Some(true),
        1 => Some(false),
        _ => None,
    }
}

fn field<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    text.lines()
        .find_map(|line| line.strip_prefix(key)?.strip_prefix('='))
}

fn platform(release: Option<&str>) -> Finding {
    let Some(data) = release else {
        return Unknown("Cannot read OS release. Verify the Ubuntu installation.");
    };
    if cfg!(target_arch = "x86_64")
        && matches!(field(data, "ID"), Some("ubuntu" | "\"ubuntu\""))
        && matches!(field(data, "VERSION_ID"), Some("24.04" | "\"24.04\""))
    {
        Pass("Ubuntu 24.04 on x86_64.")
    } else {
        Fail("Unsupported platform. Use x86_64 Ubuntu Server 24.04 LTS.")
    }
}

fn runtime_permissions(owner: u32, mode: u32, uid: u32, accessible: Option<bool>) -> Finding {
    if owner != uid || mode & 0o7777 != 0o700 {
        return Fail("XDG_RUNTIME_DIR needs user ownership and mode 0700. Check the login setup.");
    }
    match accessible {
        Some(true) => Pass("Private runtime directory is accessible."),
        Some(false) => {
            Fail("XDG_RUNTIME_DIR lacks read, write or search access. Check the login setup.")
        }
        None => Unknown("Cannot verify runtime access. Check GNU coreutils."),
    }
}

fn runtime(uid: Option<u32>) -> Finding {
    let Ok(dir) = env::var("XDG_RUNTIME_DIR") else {
        return Fail("XDG_RUNTIME_DIR missing or invalid. Sign in through a local VT.");
    };
    let path = Path::new(&dir);
    if !path.is_absolute() || path.canonicalize().ok().as_deref() != Some(path) {
        return Fail("XDG_RUNTIME_DIR absent, inaccessible or indirect. Check the login setup.");
    }
    let Ok(meta) = path.symlink_metadata() else {
        return Unknown("Cannot inspect XDG_RUNTIME_DIR. Check the login setup.");
    };
    if !meta.is_dir() {
        return Fail("XDG_RUNTIME_DIR is not a directory. Check the login setup.");
    }
    let Some(uid) = uid else {
        return Unknown("Cannot verify runtime owner. Check process identity.");
    };
    runtime_permissions(
        meta.uid(),
        meta.mode(),
        uid,
        access(&["-r", &dir, "-a", "-w", &dir, "-a", "-x", &dir]),
    )
}

fn compositor(executable: Option<bool>) -> Finding {
    match executable {
        Some(true) => Pass("Sway executable available."),
        Some(false) => match Path::new(SWAY).symlink_metadata() {
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                Fail("Sway executable missing. Verify the system installation.")
            }
            _ => Fail("Cannot execute Sway. Check the system executable and access permissions."),
        },
        None => Unknown("Cannot verify Sway access. Check GNU coreutils."),
    }
}

fn user(uid: Option<(u32, u32)>) -> Finding {
    match uid {
        Some((real, effective)) if real != 0 && real == effective => {
            Pass("Ordinary user with matching real and effective IDs.")
        }
        Some(_) => Fail("Root or mismatched IDs. Run as an ordinary user without elevation."),
        None => Unknown("Cannot verify user identity. Check procfs access."),
    }
}

pub(super) fn inspect(require_keyboard: bool) -> (Vec<Finding>, Option<LocalSession>) {
    let uid = session::identity(contents("/proc/self/status").as_deref());
    let mut checks = vec![platform(contents("/etc/os-release").as_deref()), user(uid)];
    let effective = uid.map(|(_, id)| id);
    let seat = session::inspect(effective, &mut checks);
    checks.push(runtime(effective));
    devices::inspect(seat.as_deref(), &mut checks, require_keyboard);
    checks.push(compositor(access(&["-f", SWAY, "-a", "-x", SWAY])));
    let local = effective
        .zip(seat)
        .map(|(uid, seat)| LocalSession { uid, seat });
    (checks, local)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_ids_must_match_and_be_nonzero() {
        assert!(!user(session::identity(Some("Name:\tx\nUid:\t42 42 42 42"))).blocking());
        for ids in ["0 0", "0 42", "42 0", "42 43", "invalid", "42"] {
            assert!(user(session::identity(Some(&format!("Uid:\t{ids}")))).blocking());
        }
    }

    #[test]
    fn release_must_match() {
        assert!(platform(None).blocking());
        assert!(platform(Some("ID=ubuntu\nVERSION_ID=22.04")).blocking());
        assert!(platform(Some("ID=debian\nVERSION_ID=24.04")).blocking());
        #[cfg(target_arch = "x86_64")]
        assert!(!platform(Some("ID=ubuntu\nVERSION_ID=\"24.04\"")).blocking());
    }

    #[test]
    fn private_access_and_executable_are_required() {
        assert!(!runtime_permissions(42, 0o40700, 42, Some(true)).blocking());
        assert!(runtime_permissions(43, 0o700, 42, Some(true)).blocking());
        assert!(runtime_permissions(42, 0o750, 42, Some(true)).blocking());
        for access in [Some(false), None] {
            assert!(runtime_permissions(42, 0o700, 42, access).blocking());
            assert!(compositor(access).blocking());
        }
    }
}

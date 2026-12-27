//! Linux output selection. Validate each parent before descending or creating children.
use crate::report::private_dir;
use std::{
    env, fs,
    io::{self, ErrorKind},
    os::unix::fs::MetadataExt,
    path::{Component, Path, PathBuf},
};

fn unsafe_path(reason: &'static str) -> io::Error {
    io::Error::new(ErrorKind::InvalidInput, reason)
}

fn effective_ids() -> io::Result<(u32, u32)> {
    let status = fs::read_to_string("/proc/self/status")?;
    let id = |key: &str| {
        status
            .lines()
            .find_map(|s| s.strip_prefix(key))
            .and_then(|s| s.split_ascii_whitespace().nth(1)?.parse::<u32>().ok())
            .ok_or_else(|| io::Error::other("cannot verify effective user and group"))
    };
    Ok((id("Uid:")?, id("Gid:")?))
}

// Ubuntu local user-private group convention. Reject other primary or supplementary
// members. This check assumes a locally administered account database.
fn private_group(uid: u32, gid: u32, passwd: &str, groups: &str) -> bool {
    let mut owner = None;
    for row in passwd.lines() {
        let mut fields = row.split(':');
        let name = fields.next();
        let user = fields.nth(1).and_then(|s| s.parse::<u32>().ok());
        let group = fields.next().and_then(|s| s.parse::<u32>().ok());
        if group == Some(gid) {
            if user != Some(uid) || owner.is_some() {
                return false;
            }
            owner = name;
        }
    }
    let Some(name) = owner.filter(|s| !s.is_empty()) else {
        return false;
    };
    let mut matching = groups
        .lines()
        .filter(|row| row.split(':').nth(2).and_then(|s| s.parse::<u32>().ok()) == Some(gid));
    let Some(row) = matching.next() else {
        return false;
    };
    let mut fields = row.split(':');
    matching.next().is_none()
        && fields.next() == Some(name)
        && fields
            .nth(2)
            .is_some_and(|members| members.is_empty() || members == name)
}

// Reject links even when their target is an otherwise safe directory.
fn directory(path: &Path) -> io::Result<Option<fs::Metadata>> {
    match path.symlink_metadata() {
        Ok(m) if m.is_symlink() => Err(unsafe_path("refusing symlink in report storage path")),
        Ok(m) if !m.is_dir() => Err(unsafe_path("report storage path contains a non-directory")),
        Ok(m) => Ok(Some(m)),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

fn check_private(m: &fs::Metadata, uid: u32) -> io::Result<()> {
    if !m.is_dir() || m.uid() != uid || m.mode() & 0o777 != 0o700 {
        return Err(unsafe_path(
            "unsafe output directory: expected user ownership and mode 0700",
        ));
    }
    Ok(())
}

fn ensure_private(path: &Path, uid: u32) -> io::Result<()> {
    if let Some(m) = directory(path)? {
        return check_private(&m, uid);
    }
    private_dir(path)?;
    check_private(&path.symlink_metadata()?, uid)
}

fn state_root(path: &Path, uid: u32, gid: u32, create: bool) -> io::Result<()> {
    if !path.is_absolute()
        || path.parent().is_none()
        || path.components().any(|c| c == Component::ParentDir)
    {
        return Err(unsafe_path(
            "state directory must be absolute and contain no parent traversal",
        ));
    }
    let mut current = PathBuf::new();
    let mut owned = false;
    let mut private = None;
    for component in path.components() {
        current.push(component);
        let Some(m) = directory(&current)? else {
            if !owned || !create {
                return Err(unsafe_path(
                    "state directory needs an existing user-owned ancestor",
                ));
            }
            ensure_private(&current, uid)?;
            continue;
        };
        owned = m.uid() == uid;
        // A root-owned sticky directory protects existing user-owned children.
        // Never create a state directory directly inside a shared location.
        if m.uid() == 0 && m.mode() & 0o1000 != 0 {
            owned = false;
            continue;
        }
        if (!owned && m.uid() != 0) || m.mode() & 0o002 != 0 {
            return Err(unsafe_path(
                "untrusted owner or world-writable state ancestor",
            ));
        }
        if m.mode() & 0o020 != 0
            && !(owned
                && m.gid() == gid
                && *private.get_or_insert_with(|| {
                    private_group(
                        uid,
                        gid,
                        &fs::read_to_string("/etc/passwd").unwrap_or_default(),
                        &fs::read_to_string("/etc/group").unwrap_or_default(),
                    )
                }))
        {
            return Err(unsafe_path("shared group-writable state ancestor"));
        }
    }
    if !owned {
        return Err(unsafe_path("state root must be user-owned"));
    }
    Ok(())
}

fn fallback(uid: u32, gid: u32) -> io::Result<PathBuf> {
    if let Some(xdg) = env::var_os("XDG_STATE_HOME").filter(|s| !s.is_empty()) {
        let state = PathBuf::from(xdg);
        match state_root(&state, uid, gid, true) {
            Ok(()) => return Ok(state),
            Err(e) if e.kind() == ErrorKind::InvalidInput => {
                eprintln!("Ignoring unsuitable XDG_STATE_HOME: {e}. Trying HOME.");
            }
            Err(e) => return Err(e),
        }
    }
    let home = env::var_os("HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute() && p.parent().is_some())
        .ok_or_else(|| unsafe_path("no secure fallback: an absolute user HOME is required"))?;
    state_root(&home, uid, gid, false)?;
    let state = home.join(".local/state");
    state_root(&state, uid, gid, true)?;
    Ok(state)
}

pub fn select() -> io::Result<PathBuf> {
    let (uid, gid) = effective_ids()?;
    let cwd = fs::metadata(".")?;
    let local = Path::new("benchmark-results");
    if let Some(m) = directory(local)? {
        check_private(&m, uid)?
    }
    let base = if cwd.uid() == uid && cwd.mode() & 0o022 == 0 {
        local.to_owned()
    } else {
        eprintln!("Working directory unsuitable for private reports. Trying user state.");
        let app = fallback(uid, gid)?.join("ubuntu-server-workspace");
        ensure_private(&app, uid)?;
        app.join(local)
    };
    ensure_private(&base, uid)?;
    Ok(base)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shared_groups_are_not_private() {
        let users = "alice:x:42:12:";
        let group = "alice:x:12:";
        assert!(private_group(42, 12, users, group));
        assert!(!private_group(42, 12, users, "alice:x:12:bob"));
        assert!(!private_group(
            42,
            12,
            "alice:x:42:12:\nbob:x:43:12:",
            group
        ));
        assert!(!private_group(42, 12, users, "staff:x:12:"));
        assert!(!private_group(42, 12, users, ""));
    }
}

//! Common launch and retirement boundary for private graphical children.
use super::{linux, pause};
use desktop_session::{Channel, Message};
use std::io;
use std::os::fd::OwnedFd;
use std::os::unix::{
    fs::MetadataExt,
    net::{UnixDatagram, UnixStream},
};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

const UNTRUSTED: &str = "Missing or untrusted graphical client.";

// Linux current_exe identifies the running file even when invoked through a link.
// A broken package must never fall back to a development copy.
fn location(launcher: &Path, uid: u32, name: &str) -> Result<(PathBuf, u32), &'static str> {
    if !matches!(name, "workspace-home" | "workspace-shell") {
        return Err(UNTRUSTED);
    }
    if launcher == Path::new("/usr/bin/desktop-session") {
        return Ok((Path::new("/usr/lib/ubuntu-server-workspace").join(name), 0));
    }
    if !launcher.is_absolute() || launcher.file_name().is_none_or(|n| n != "desktop-session") {
        return Err(UNTRUSTED);
    }
    Ok((launcher.with_file_name(name), uid))
}

pub(super) fn command(launcher: &Path, uid: u32, name: &str) -> Result<Command, &'static str> {
    let (path, owner) = location(launcher, uid, name)?;
    let dir = path
        .parent()
        .ok_or(UNTRUSTED)?
        .symlink_metadata()
        .map_err(|_| UNTRUSTED)?;
    if !dir.is_dir() || (dir.uid() != owner && dir.uid() != 0) || dir.mode() & 0o022 != 0 {
        return Err(UNTRUSTED);
    }
    let m = path.symlink_metadata().map_err(|_| UNTRUSTED)?;
    if !m.is_file()
        || (m.uid() != owner && m.uid() != 0)
        || m.mode() & 0o6022 != 0
        || m.mode() & 0o111 == 0
    {
        return Err(UNTRUSTED);
    }
    let mut cmd = Command::new(path);
    cmd.env_clear()
        .env("LANG", "C.UTF-8")
        .current_dir("/")
        .stderr(Stdio::null());
    Ok(cmd)
}

pub(super) struct Client {
    pub child: Child,
    pub channel: Channel,
}

impl Client {
    pub fn spawn(
        mut command: Command,
        stream: UnixStream,
        signals: &linux::Signals,
    ) -> io::Result<Self> {
        let (parent, client) = UnixDatagram::pair()?;
        let channel = Channel::new(parent)?;
        // Only the connected control and verified Wayland descriptors cross exec.
        command
            .stdin(OwnedFd::from(client))
            .stdout(OwnedFd::from(stream));
        let child = signals.spawn(&mut command)?;
        Ok(Self { child, channel })
    }

    pub fn exited(&mut self) -> io::Result<bool> {
        Ok(self.child.try_wait()?.is_some())
    }

    /// Returns true when graceful shutdown needed escalation.
    pub fn shutdown(&mut self) -> io::Result<bool> {
        let _ = self.channel.send(Message::Shutdown);
        for step in 0..3 {
            let deadline = Instant::now() + Duration::from_millis(200);
            while !self.exited()? && Instant::now() < deadline {
                pause(deadline);
            }
            if self.exited()? {
                return Ok(step != 0);
            }
            match step {
                0 => linux::terminate(&mut self.child)?,
                1 => self.child.kill()?,
                _ => (),
            }
        }
        Err(io::ErrorKind::TimedOut.into())
    }
}

#[test]
fn installed_home_requires_the_private_root_owned_client() {
    assert_eq!(
        location(
            Path::new("/usr/bin/desktop-session"),
            1000,
            "workspace-home"
        ),
        Ok(("/usr/lib/ubuntu-server-workspace/workspace-home".into(), 0))
    );
    assert_eq!(
        location(
            Path::new("/usr/bin/desktop-session"),
            1000,
            "workspace-shell"
        ),
        Ok(("/usr/lib/ubuntu-server-workspace/workspace-shell".into(), 0))
    );
}

#[test]
fn relative_and_deleted_launchers_are_rejected() {
    for name in [
        "desktop-session",
        "./desktop-session",
        "/usr/bin/desktop-session (deleted)",
    ] {
        assert!(location(Path::new(name), 1000, "workspace-home").is_err());
    }
}

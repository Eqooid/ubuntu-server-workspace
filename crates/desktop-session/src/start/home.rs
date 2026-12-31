//! The required graphical child has no path lookup or command execution API.
use super::{ipc, linux, pause, terminal};
use desktop_session::{Channel, Message};
use std::io;
use std::os::fd::OwnedFd;
use std::os::unix::{fs::MetadataExt, net::UnixDatagram};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

const MISSING: &str = "Cannot use Workspace Home. Check the package or build both executables in a trusted directory.";
const FAILED: &str =
    "Workspace Home failed. Check the matching build, libxkbcommon, local fonts and Sway display.";
const TIMEOUT: &str =
    "Workspace Home readiness timed out. Check Sway, fonts and the matching client build.";
const CHANNEL: &str = "Workspace Home protocol failure. Check that both executables match.";

// Linux current_exe identifies the running file even when invoked through a link.
// A broken package must never fall back to a development copy.
fn location(launcher: &Path, uid: u32) -> Result<(PathBuf, u32), &'static str> {
    if launcher == Path::new("/usr/bin/desktop-session") {
        return Ok(("/usr/lib/ubuntu-server-workspace/workspace-home".into(), 0));
    }
    if !launcher.is_absolute() || launcher.file_name().is_none_or(|n| n != "desktop-session") {
        return Err(MISSING);
    }
    Ok((launcher.with_file_name("workspace-home"), uid))
}

pub(super) fn command(launcher: &Path, uid: u32) -> Result<Command, &'static str> {
    let (path, owner) = location(launcher, uid)?;
    let dir = path
        .parent()
        .ok_or(MISSING)?
        .symlink_metadata()
        .map_err(|_| MISSING)?;
    if !dir.is_dir() || (dir.uid() != owner && dir.uid() != 0) || dir.mode() & 0o022 != 0 {
        return Err(MISSING);
    }
    let m = path.symlink_metadata().map_err(|_| MISSING)?;
    if !m.is_file()
        || (m.uid() != owner && m.uid() != 0)
        || m.mode() & 0o6022 != 0
        || m.mode() & 0o111 == 0
    {
        return Err(MISSING);
    }
    let mut cmd = Command::new(path);
    cmd.env_clear()
        .env("LANG", "C.UTF-8")
        .current_dir("/")
        .stderr(Stdio::null());
    Ok(cmd)
}

pub(super) struct Home {
    child: Child,
    channel: Channel,
    pub display: String,
    confirming: bool,
}

impl Home {
    pub(super) fn start(
        mut command: Command,
        requests: &UnixDatagram,
        socket: &Path,
        sway: &mut Child,
        uid: u32,
        signals: &linux::Signals,
        deadline: Instant,
    ) -> Result<Self, &'static str> {
        ipc::run(
            socket,
            sway.id(),
            uid,
            "exec /usr/bin/printenv WAYLAND_DISPLAY",
        )
        .map_err(|_| "Cannot request Sway's display for Workspace Home.")?;
        let mut buf = [0; 64];
        let name = loop {
            signals.check()?;
            if sway.try_wait().map_err(|_| FAILED)?.is_some() {
                return Err("Sway exited before Workspace Home startup.");
            }
            if Instant::now() >= deadline {
                return Err(TIMEOUT);
            }
            match requests.recv(&mut buf) {
                Ok(n) => {
                    if let Some(name) = terminal::display(&buf[..n]) {
                        break name;
                    }
                }
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => pause(deadline),
                Err(_) => return Err(FAILED),
            }
        };
        let stream = terminal::connect(socket, name, sway.id(), uid)?;
        let (parent, client) = UnixDatagram::pair().map_err(|_| CHANNEL)?;
        let channel = Channel::new(parent).map_err(|_| CHANNEL)?;
        // Use two fixed descriptors. No ambient display lookup or FD parsing.
        command
            .stdin(OwnedFd::from(client))
            .stdout(OwnedFd::from(stream));
        let child = signals.spawn(&mut command).map_err(|_| MISSING)?;
        Ok(Self {
            child,
            channel,
            display: format!("{name}\n"),
            confirming: false,
        })
    }

    pub(super) fn ready(
        &mut self,
        signals: &linux::Signals,
        sway: &mut Child,
        deadline: Instant,
    ) -> Result<(), &'static str> {
        loop {
            signals.check()?;
            if Instant::now() >= deadline {
                return Err(TIMEOUT);
            }
            if sway.try_wait().map_err(|_| FAILED)?.is_some() {
                return Err("Sway exited before Workspace Home readiness.");
            }
            if self.exited()? {
                return Err(FAILED);
            }
            match self.receive()? {
                Some(Message::Ready) => return Ok(()),
                Some(_) => return Err(CHANNEL),
                None => pause(deadline),
            }
        }
    }

    pub(super) fn exited(&mut self) -> Result<bool, &'static str> {
        Ok(self.child.try_wait().map_err(|_| FAILED)?.is_some())
    }

    pub(super) fn socket(&self) -> &UnixDatagram {
        self.channel.socket()
    }
    pub(super) fn send(&mut self, message: Message) -> Result<(), &'static str> {
        self.channel.send(message).map_err(|_| CHANNEL)
    }
    fn receive(&mut self) -> Result<Option<Message>, &'static str> {
        self.channel.receive().map_err(|_| CHANNEL)
    }

    pub(super) fn action(&mut self, empty: bool) -> Result<Option<Message>, &'static str> {
        use Message::*;
        let Some(message) = self.receive()? else {
            return Ok(None);
        };
        match message {
            OpenTerminal if !self.confirming => Ok(Some(OpenTerminal)),
            RequestExit if !self.confirming && empty => Ok(Some(Shutdown)),
            RequestExit if !self.confirming => {
                self.confirming = true;
                self.send(Confirm)?;
                Ok(Some(Confirm))
            }
            ConfirmExit if self.confirming => Ok(Some(Shutdown)),
            CancelExit if self.confirming => {
                self.confirming = false;
                self.send(Cancelled)?;
                Ok(Some(Cancelled))
            }
            _ => Err(CHANNEL),
        }
    }

    pub(super) fn shutdown(&mut self) -> Result<(), &'static str> {
        let _ = self.send(Message::Shutdown);
        for step in 0..3 {
            let deadline = Instant::now() + Duration::from_millis(200);
            while !self.exited()? && Instant::now() < deadline {
                pause(deadline);
            }
            if self.exited()? {
                return if step == 0 {
                    Ok(())
                } else {
                    Err("Workspace Home shutdown timed out. The owned client required termination.")
                };
            }
            match step {
                0 => linux::terminate(&mut self.child).map_err(|_| FAILED)?,
                1 => self.child.kill().map_err(|_| FAILED)?,
                _ => (),
            }
        }
        Err("Cannot confirm Workspace Home shutdown. Inspect the owned client.")
    }
}

#[test]
fn installed_home_requires_the_private_root_owned_client() {
    assert_eq!(
        location(Path::new("/usr/bin/desktop-session"), 1000),
        Ok(("/usr/lib/ubuntu-server-workspace/workspace-home".into(), 0))
    );
}

#[test]
fn relative_and_deleted_launchers_are_rejected() {
    for name in [
        "desktop-session",
        "./desktop-session",
        "/usr/bin/desktop-session (deleted)",
    ] {
        assert!(location(Path::new(name), 1000).is_err());
    }
}

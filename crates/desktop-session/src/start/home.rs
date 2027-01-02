//! The required graphical child has no path lookup or command execution API.
use super::{client, ipc, linux, pause, terminal};
use desktop_session::Message;
use std::io;
use std::os::unix::net::UnixDatagram;
use std::path::Path;
use std::process::{Child, Command};
use std::time::Instant;

const MISSING: &str = "Cannot use Workspace Home. Check the package or build both executables in a trusted directory.";
const FAILED: &str =
    "Workspace Home failed. Check the matching build, libxkbcommon, local fonts and Sway display.";
const TIMEOUT: &str =
    "Workspace Home readiness timed out. Check Sway, fonts and the matching client build.";
const CHANNEL: &str = "Workspace Home protocol failure. Check that both executables match.";

pub(super) fn command(launcher: &Path, uid: u32) -> Result<Command, &'static str> {
    client::command(launcher, uid, "workspace-home").map_err(|_| MISSING)
}

pub(super) struct Home {
    client: client::Client,
    pub display: String,
    pub confirming: bool,
}

impl Home {
    pub(super) fn start(
        command: Command,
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
        let client = client::Client::spawn(command, stream, signals).map_err(|_| MISSING)?;
        Ok(Self {
            client,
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
        self.client.exited().map_err(|_| FAILED)
    }

    pub(super) fn socket(&self) -> &UnixDatagram {
        self.client.channel.socket()
    }
    pub(super) fn send(&mut self, message: Message) -> Result<(), &'static str> {
        self.client.channel.send(message).map_err(|_| CHANNEL)
    }
    fn receive(&mut self) -> Result<Option<Message>, &'static str> {
        self.client.channel.receive().map_err(|_| CHANNEL)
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
        match self.client.shutdown() {
            Ok(false) => Ok(()),
            Ok(true) => {
                Err("Workspace Home shutdown timed out. The owned client required termination.")
            }
            Err(_) => Err("Cannot confirm Workspace Home shutdown. Inspect the owned client."),
        }
    }
}

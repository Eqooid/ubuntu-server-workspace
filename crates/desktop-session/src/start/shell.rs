//! Optional shell. Home remains usable throughout the handshake and fallback.
use super::{
    client::{self, Client},
    linux, terminal,
};
use desktop_session::{
    Message, NO_LAYER_SHELL,
    applications::{Action, VARIABLES},
};
use std::io::Write;
use std::os::unix::net::UnixDatagram;
use std::path::Path;
use std::process::Command;
use std::time::{Duration, Instant};

const STARTUP: Duration = Duration::from_secs(2);
pub(super) const FALLBACK: &str = "Continuing with Workspace Home.";

pub(super) fn command(launcher: &Path, uid: u32) -> Result<Command, &'static str> {
    client::command(launcher, uid, "workspace-shell")
        .map_err(|_| "Workspace Shell missing or untrusted. Check the matching build.")
}

#[derive(Default)]
pub(super) struct Shell {
    client: Option<Client>,
    deadline: Option<Instant>,
    escalated: bool,
    pub request: Option<Action>,
}

impl Shell {
    pub fn start(
        &mut self,
        command: Result<Command, &'static str>,
        socket: &Path,
        display: &str,
        pid: u32,
        uid: u32,
        signals: &linux::Signals,
    ) -> Result<(), &'static str> {
        let mut command = command?;
        // Only the optional shell gets the private endpoint. It checks every
        // IPC peer against the independently verified Wayland stream.
        command.env("WORKSPACE_SWAY_SOCKET", socket);
        for key in VARIABLES {
            if let Some(value) = std::env::var_os(key) {
                command.env(key, value);
            }
        }
        let name = terminal::display(display.as_bytes()).ok_or("Invalid shell display.")?;
        let stream = terminal::connect(socket, name, pid, uid)
            .map_err(|_| "Cannot verify Sway's display for Workspace Shell.")?;
        let deadline = Instant::now() + STARTUP;
        self.client = Some(
            Client::spawn(command, stream, signals)
                .map_err(|_| "Cannot launch Workspace Shell. Check the matching build.")?,
        );
        self.deadline = Some(deadline);
        Ok(())
    }

    pub fn socket(&self) -> Option<&UnixDatagram> {
        self.client.as_ref().map(|c| c.channel.socket())
    }

    pub fn deadline(&self) -> Option<Instant> {
        self.deadline
    }

    pub fn unexpected_exit(&mut self, err: &mut impl Write) -> Result<(), &'static str> {
        let _ = writeln!(
            err,
            "Workspace Shell exited unexpectedly. Check the client and Wayland display. {FALLBACK}"
        );
        self.retire()
    }

    fn check(&mut self, err: &mut impl Write) -> Result<bool, &'static str> {
        let Some(client) = self.client.as_mut() else {
            return Ok(false);
        };
        if let Some(status) = client
            .child
            .try_wait()
            .map_err(|_| "Cannot inspect Workspace Shell.")?
        {
            if self.deadline.is_none() {
                return Ok(true);
            }
            return Err(if status.code() == Some(NO_LAYER_SHELL.into()) {
                "Workspace Shell requires zwlr_layer_shell_v1. Check the Sway build."
            } else {
                "Workspace Shell exited before readiness. Check the client and Wayland display."
            });
        }
        if self.deadline.is_some_and(|end| Instant::now() >= end) {
            return Err("Workspace Shell readiness timed out. Check the connected output.");
        }
        if self.deadline.is_none() {
            self.request = client
                .channel
                .request()
                .map_err(|_| "Invalid launcher request.")?;
            return Ok(false);
        }
        match client.channel.receive() {
            Ok(Some(status @ (Message::Ready | Message::ReadyGraphite)))
                if self.deadline.is_some() =>
            {
                if status == Message::ReadyGraphite {
                    let _ = writeln!(
                        err,
                        "Wallpaper unavailable. Using graphite. Check the local PNG and permissions."
                    );
                }
                self.deadline = None;
                client
                    .channel
                    .send(Message::Active)
                    .map_err(|_| "Cannot acknowledge Workspace Shell readiness.")?;
                Ok(false)
            }
            Ok(None) => Ok(false),
            _ => Err("Workspace Shell protocol failure. Check the matching build."),
        }
    }

    /// True only when an active client exited and Sway's status is still needed.
    pub fn update(&mut self, err: &mut impl Write) -> Result<bool, &'static str> {
        match self.check(err) {
            Ok(exited) => Ok(exited),
            Err(reason) => {
                let _ = writeln!(err, "{reason} {FALLBACK}");
                self.retire()?;
                Ok(false)
            }
        }
    }

    pub fn reply(&mut self, status: Message, err: &mut impl Write) -> Result<(), &'static str> {
        if let Some(client) = self.client.as_mut()
            && client.channel.send(status).is_err()
        {
            let _ = writeln!(err, "Launcher disconnected. {FALLBACK}");
            self.retire()?;
        }
        Ok(())
    }

    fn retire(&mut self) -> Result<(), &'static str> {
        if let Some(client) = self.client.as_mut() {
            self.escalated |= client.shutdown().map_err(
                |_| "Cannot confirm Workspace Shell shutdown. Inspect the owned client.",
            )?;
            self.client = None;
            self.deadline = None;
        }
        Ok(())
    }

    pub fn shutdown(&mut self) -> Result<(), &'static str> {
        self.retire()?;
        if std::mem::take(&mut self.escalated) {
            return Err(
                "Workspace Shell shutdown timed out. The owned client required termination.",
            );
        }
        Ok(())
    }
}

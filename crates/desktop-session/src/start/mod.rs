mod client;
mod home;
mod ipc;
use desktop_session::{
    Message,
    applications::{self, Action, Catalog},
};
mod linux;
mod runtime;
mod shell;
mod terminal;

#[cfg(test)]
mod tests;

use crate::readiness::{self, LocalSession, SWAY};
use std::io::{self, Write};
use std::os::fd::OwnedFd;
use std::os::unix::fs::MetadataExt;
use std::os::unix::net::UnixDatagram;
use std::path::Path;
use std::process::{Child, Command, ExitCode, Stdio};
use std::time::{Duration, Instant};
use std::{env, thread};

const STARTUP: Duration = Duration::from_secs(10);
const UNAVAILABLE: &str = "Application unavailable or changed. Reopen Applications.";
const OUTPUT_ERROR: &str = "Cannot write desktop session status.";

pub fn run() -> ExitCode {
    let mut err = io::stderr().lock();
    match start(&mut io::stdout().lock(), &mut err) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            let _ = writeln!(err, "{message}");
            ExitCode::FAILURE
        }
    }
}

fn launch_error(error: io::Error) -> &'static str {
    match error.kind() {
        io::ErrorKind::NotFound => "Sway executable missing. Verify the system installation.",
        io::ErrorKind::PermissionDenied => {
            "Permission denied launching Sway. Check executable access."
        }
        _ => "Cannot launch Sway. Check the system installation and session permissions.",
    }
}

fn start(out: &mut impl Write, err: &mut impl Write) -> Result<(), String> {
    if !cfg!(target_arch = "x86_64") {
        return Err("Unsupported platform. Use x86_64 Ubuntu Server 24.04 LTS.".into());
    }
    let signals = linux::Signals::install()?;
    let ready = readiness::for_start();
    signals.check()?;
    let local = ready?;
    let supplied = env::var_os("XDG_RUNTIME_DIR");
    let path = runtime::standard_path(local.uid, supplied.as_deref().map(Path::new))?;
    let executable = Path::new(SWAY).symlink_metadata().map_err(launch_error)?;
    if !executable.is_file() || executable.uid() != 0 || executable.mode() & 0o6022 != 0 {
        return Err("Sway must be a trusted, unprivileged system executable.".into());
    }
    let executable = env::current_exe().map_err(|_| "Cannot locate Workspace Home.")?;
    let home = home::command(&executable, local.uid)?;
    let storage = runtime::Storage::create(&path, local.uid)?;
    if !terminal::available() {
        let _ = writeln!(err, "{}", terminal::UNAVAILABLE);
    }
    let mut session = Session::new(storage, &signals);
    let result = session.supervise(
        local.uid,
        STARTUP,
        out,
        err,
        (
            home,
            shell::command(&executable, local.uid),
            terminal::prepare,
        ),
        |config, socket| sway(&local, &path, config, socket),
    );
    session.finish(result, err)?;
    writeln!(out, "Desktop session ended.").map_err(|_| OUTPUT_ERROR.into())
}

fn sway(local: &LocalSession, runtime: &Path, config: &Path, socket: &Path) -> Command {
    let mut command = Command::new(SWAY);
    command
        .arg("-c")
        .arg(config)
        .current_dir(runtime)
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .env("LANG", "C.UTF-8")
        .env("XDG_RUNTIME_DIR", runtime)
        .env("XDG_SEAT", &local.seat)
        .env("SWAYSOCK", socket)
        .stderr(Stdio::null());
    if let Some(home) = env::var_os("HOME") {
        command.env("HOME", home);
    }
    command
}

struct Session<'a> {
    storage: Option<runtime::Storage>,
    child: Option<Child>,
    home: Option<home::Home>,
    shell: shell::Shell,
    terminals: terminal::Terminals,
    apps: Vec<Child>,
    signals: &'a linux::Signals,
}

impl<'a> Session<'a> {
    fn new(storage: runtime::Storage, signals: &'a linux::Signals) -> Self {
        Self {
            storage: Some(storage),
            child: None,
            home: None,
            shell: shell::Shell::default(),
            terminals: terminal::Terminals::default(),
            apps: Vec::new(),
            signals,
        }
    }

    fn supervise(
        &mut self,
        uid: u32,
        timeout: Duration,
        out: &mut impl Write,
        err: &mut impl Write,
        (home_command, shell_command, mut terminal): (
            Command,
            Result<Command, &'static str>,
            impl FnMut(&mut runtime::Storage, &Path, &str) -> Result<Command, &'static str>,
        ),
        command: impl FnOnce(&Path, &Path) -> Command,
    ) -> Result<(), String> {
        self.signals.check()?;
        writeln!(out, "Starting desktop session...").map_err(|_| OUTPUT_ERROR)?;
        let storage = self
            .storage
            .as_mut()
            .ok_or("Session storage already released.")?;
        let (config, socket) = storage.prepare()?;
        let mut command = command(&config, &socket);
        // Sway's fixed printenv binding inherits stdout. The private socket
        // pair preserves request boundaries without any filesystem listener.
        let (requests, sender) =
            UnixDatagram::pair().map_err(|_| "Cannot prepare terminal requests.")?;
        requests
            .set_nonblocking(true)
            .map_err(|_| "Cannot prepare terminal requests.")?;
        command.stdout(OwnedFd::from(sender));
        let events = self
            .signals
            .descriptor()
            .map_err(|_| "Cannot observe session signals.")?;
        self.signals.check()?;
        let deadline = Instant::now() + timeout;
        let child = self
            .child
            .insert(self.signals.spawn(&mut command).map_err(launch_error)?);
        drop(command);
        if let Err(cause) = ipc::wait(child, &socket, uid, deadline, self.signals) {
            // Include only kernel status, never raw compositor diagnostics.
            return match child.try_wait() {
                Ok(Some(status)) => Err(format!("{cause} Sway {status}.")),
                _ => Err(cause.into()),
            };
        }
        let home = self.home.insert(home::Home::start(
            home_command,
            &requests,
            &socket,
            child,
            uid,
            self.signals,
            deadline,
        )?);
        home.ready(self.signals, child, deadline)?;
        writeln!(out, "Desktop session ready.").map_err(|_| OUTPUT_ERROR)?;
        home.send(Message::Active)?;
        self.signals.check()?;
        if let Err(reason) = self.shell.start(
            shell_command,
            &socket,
            &home.display,
            child.id(),
            uid,
            self.signals,
        ) {
            let _ = writeln!(err, "{reason} {}", shell::FALLBACK);
        }
        let mut disconnect_deadline = None;
        loop {
            self.signals.check()?;
            if let Some(status) = child
                .try_wait()
                .map_err(|_| "Cannot wait for Sway to exit.")?
            {
                if status.success() {
                    return Ok(());
                }
                return Err(format!("Sway exited abnormally ({status})."));
            }
            let home_exited = home.exited()?;
            if home_exited || self.shell.update(err)? {
                // Sway disconnects clients during orderly shutdown, potentially
                // before its own exit is observable. Share one grace period
                // across both clients and recheck signals and Sway first.
                let until = disconnect_deadline
                    .get_or_insert_with(|| Instant::now() + Duration::from_millis(300));
                if Instant::now() < *until {
                    pause(*until);
                    continue;
                }
                if home_exited {
                    return Err("Workspace Home exited unexpectedly. Check local fonts, display size and the client build.".into());
                }
                self.shell.unexpected_exit(err)?;
                disconnect_deadline = None;
            }
            let mut i = 0;
            while i < self.apps.len() {
                if let Some(status) = self.apps[i]
                    .try_wait()
                    .map_err(|_| "Cannot inspect application.")?
                {
                    let _ = self.apps.swap_remove(i).wait();
                    if !status.success() {
                        let _ = writeln!(
                            err,
                            "Application exited unsuccessfully. Check Wayland support and retry."
                        );
                        self.shell.reply(Message::AppExited, err)?;
                    }
                } else {
                    i += 1
                }
            }
            let (last, failed) = self
                .terminals
                .reap(err)
                .map_err(|_| "Cannot inspect Foot children.")?;
            let focus_home = || ipc::run(&socket, child.id(), uid, "workspace number 1");
            if last {
                let direct = if self.terminals.keep_confirmation {
                    Ok(())
                } else {
                    ipc::protect_exit(&socket, child.id(), uid, false)
                };
                if focus_home().is_err() || direct.is_err() {
                    let _ = writeln!(
                        err,
                        "Cannot restore Home or direct exit. Try Super+H or repeat exit to confirm."
                    );
                    home.send(Message::SessionError)?;
                }
            }
            if failed {
                home.send(Message::TerminalError)?;
            }
            // A simultaneous Home exit must take priority over a launch.
            let home_action =
                home.action(self.terminals.empty() && !self.terminals.keep_confirmation)?;
            if home_action == Some(Message::Shutdown) {
                return Ok(());
            }
            if let Some(action) = self.shell.request.take() {
                let result = if home.confirming {
                    Err("Cancel exit before launching an application.")
                } else {
                    match action {
                        Action::Home => ipc::run(
                            &socket,
                            child.id(),
                            uid,
                            r#"[app_id="^org\.eqooid\.WorkspaceHome$"] focus"#,
                        ),
                        Action::Terminal => self.terminals.request(
                            home.display.as_bytes(),
                            |name| terminal(storage, &socket, name),
                            &socket,
                            child.id(),
                            uid,
                            self.signals,
                        ),
                        Action::Desktop(_) if self.apps.len() >= 32 => {
                            Err("Close an application and retry.")
                        }
                        Action::Desktop(id) => launch_application(
                            id,
                            &socket,
                            child.id(),
                            uid,
                            &home.display,
                            self.signals,
                            &mut self.terminals,
                        )
                        .map(|app| self.apps.push(app)),
                    }
                };
                let reply = match result {
                    Ok(()) => Message::Opened,
                    Err(reason) => {
                        let _ = writeln!(err, "{reason}");
                        if reason == UNAVAILABLE || reason == terminal::UNAVAILABLE {
                            Message::Unavailable
                        } else if reason == terminal::LIMIT {
                            Message::Limit
                        } else {
                            Message::Failed
                        }
                    }
                };
                self.shell.reply(reply, err)?;
                if home_action.is_none() {
                    continue;
                }
            }
            let from_home = match home_action {
                Some(Message::OpenTerminal) => true,
                Some(status @ (Message::Confirm | Message::Cancelled)) => {
                    if self.shell.deadline().is_none() {
                        self.shell.reply(status, err)?;
                    }
                    continue;
                }
                Some(_) => continue,
                None => false,
            };
            if !from_home {
                let mut message = [0; 64];
                match requests.recv(&mut message) {
                    Ok(n) if &message[..n] == home.display.as_bytes() => (),
                    Ok(_) => continue,
                    Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                        linux::wait(
                            &events,
                            &requests,
                            home.socket(),
                            self.shell.socket(),
                            self.shell.deadline(),
                        )
                        .map_err(|_| "Cannot wait for session events.")?;
                        continue;
                    }
                    Err(_) => return Err("Cannot receive terminal requests.".into()),
                }
            }
            let result = self.terminals.request(
                home.display.as_bytes(),
                |name| terminal(storage, &socket, name),
                &socket,
                child.id(),
                uid,
                self.signals,
            );
            if let Err(error) = result {
                let _ = writeln!(err, "{error}");
                let _ = focus_home();
                let failure = if error == terminal::LIMIT {
                    Message::Limit
                } else {
                    Message::Failed
                };
                home.send(if from_home {
                    failure
                } else {
                    Message::TerminalError
                })?;
            } else if from_home {
                home.send(Message::Opened)?;
            }
        }
    }

    // Every startup and active-session outcome comes here. Only retire a
    // resource once. Keep the lock and files if reaping cannot be confirmed.
    fn finish(&mut self, result: Result<(), String>, err: &mut impl Write) -> Result<(), String> {
        let shell = self.shell.shutdown();
        let home = self.home.as_mut().map_or(Ok(()), home::Home::shutdown);
        if home.is_ok() || self.home.as_mut().is_some_and(|h| h.exited() == Ok(true)) {
            self.home = None;
        }
        let apps = terminal::shutdown(&mut self.apps);
        let terminals = self.terminals.shutdown();
        let stopped = self.child.as_mut().map_or(Ok(()), stop);
        let cleanup = if self.home.is_none()
            && self.shell.socket().is_none()
            && self.apps.is_empty()
            && self.terminals.empty()
            && (stopped.is_ok()
                || matches!(self.child.as_mut().map(Child::try_wait), Some(Ok(Some(_)))))
        {
            self.child = None;
            self.storage
                .take()
                .map_or(Ok(()), |mut storage| storage.cleanup())
        } else {
            Err(
                "Cleanup incomplete. Inspect Sway and its private session directory before retrying.",
            )
        };
        let mut outcome = result;
        for failure in [
            shell,
            home,
            terminals,
            apps,
            stopped,
            cleanup,
            self.signals.check(),
        ]
        .into_iter()
        .filter_map(Result::err)
        {
            if outcome.is_err() {
                let _ = writeln!(err, "{failure}");
            } else {
                outcome = Err(failure.into());
            }
        }
        outcome
    }
}

fn pause(deadline: Instant) {
    thread::sleep(
        Duration::from_millis(25).min(deadline.saturating_duration_since(Instant::now())),
    );
}

fn reaped(child: &mut Child) -> io::Result<bool> {
    let deadline = Instant::now() + Duration::from_secs(1);
    loop {
        if child.try_wait()?.is_some() {
            return Ok(true);
        }
        if Instant::now() >= deadline {
            return Ok(false);
        }
        pause(deadline);
    }
}

fn stop(child: &mut Child) -> Result<(), &'static str> {
    const FAILED: &str = "Cannot confirm Sway shutdown.";
    linux::terminate(child).map_err(|_| FAILED)?;
    if reaped(child).map_err(|_| FAILED)? {
        return Ok(());
    }
    // A successful try_wait(None) establishes a live, unreaped direct child.
    // Never signal on a wait error or a cached exit status.
    if child.try_wait().map_err(|_| FAILED)?.is_some() {
        return Err("Graceful Sway shutdown timed out. Sway exited before escalation.");
    }
    child.kill().map_err(|_| FAILED)?;
    if !reaped(child).map_err(|_| FAILED)? {
        return Err("Sway shutdown timed out after forced termination.");
    }
    Err("Graceful Sway shutdown timed out. The owned child exited after escalation.")
}

fn launch_application(
    id: u64,
    socket: &Path,
    pid: u32,
    uid: u32,
    display: &str,
    signals: &linux::Signals,
    terminals: &mut terminal::Terminals,
) -> Result<Child, &'static str> {
    const FAILED: &str = "Cannot open application. Check installation and permissions, then retry.";
    let entry = Catalog::local().resolve(id).ok_or(UNAVAILABLE)?;
    let home = env::home_dir().filter(|p| p.is_absolute()).ok_or(FAILED)?;
    let name = terminal::display(display.as_bytes()).ok_or(FAILED)?;
    let stream = terminal::connect(socket, name, pid, uid)?;
    let mut command = Command::new(entry.program);
    command
        .args(entry.args)
        .current_dir(&home)
        .env_clear()
        .env("PATH", applications::PATH)
        .env("LANG", "C.UTF-8")
        .env("HOME", home)
        .env(
            "XDG_RUNTIME_DIR",
            socket.parent().and_then(Path::parent).ok_or(FAILED)?,
        )
        .env("XDG_SESSION_TYPE", "wayland")
        .env("WAYLAND_DISPLAY", name)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    for key in applications::VARIABLES {
        if let Some(value) = env::var_os(key) {
            command.env(key, value);
        }
    }
    linux::wayland(&mut command, stream).map_err(|_| FAILED)?;
    // Leave the floating Home on workspace one. A tiled application there
    // could otherwise open behind the required Home window.
    ipc::run(socket, pid, uid, "workspace number 2")?;
    let arm = terminals.empty() && !terminals.keep_confirmation;
    if arm {
        ipc::protect_exit(socket, pid, uid, true)?;
    }
    match signals.application(&mut command) {
        Ok(child) => {
            terminals.keep_confirmation = true;
            Ok(child)
        }
        Err(_) => {
            if arm {
                let _ = ipc::protect_exit(socket, pid, uid, false);
            }
            let _ = ipc::run(socket, pid, uid, "workspace number 1");
            Err(FAILED)
        }
    }
}

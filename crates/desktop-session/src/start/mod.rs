mod ipc;
mod linux;
mod runtime;

#[cfg(test)]
mod tests;

use crate::readiness::{self, LocalSession, SWAY};
use std::io::{self, Write};
use std::os::unix::fs::MetadataExt;
use std::path::Path;
use std::process::{Child, Command, ExitCode, Stdio};
use std::time::{Duration, Instant};
use std::{env, thread};

const STARTUP: Duration = Duration::from_secs(10);
const OUTPUT_ERROR: &str = "Cannot write desktop session status.";

pub fn run() -> ExitCode {
    match start(&mut io::stdout().lock()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            let _ = writeln!(io::stderr(), "{message}");
            ExitCode::FAILURE
        }
    }
}

fn start(out: &mut impl Write) -> Result<(), &'static str> {
    let local = readiness::for_start()?;
    let supplied = env::var_os("XDG_RUNTIME_DIR");
    let path = runtime::standard_path(local.uid, supplied.as_deref().map(Path::new))?;
    let _reservation = runtime::reserve(&path, local.uid)?;
    let executable = Path::new(SWAY)
        .symlink_metadata()
        .map_err(|_| "Cannot inspect the Sway executable.")?;
    if !executable.is_file() || executable.uid() != 0 || executable.mode() & 0o6022 != 0 {
        return Err("Sway must be a trusted, unprivileged system executable.");
    }
    runtime::with_config(&path, &mut io::stderr(), |config, socket| {
        let mut command = sway(&local, &path, config, socket);
        supervise(&mut command, socket, local.uid, STARTUP, out)
    })?;
    writeln!(out, "Desktop session ended.").map_err(|_| OUTPUT_ERROR)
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
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    if let Some(home) = env::var_os("HOME") {
        command.env("HOME", home);
    }
    command
}

fn supervise(
    command: &mut Command,
    socket: &Path,
    uid: u32,
    timeout: Duration,
    out: &mut impl Write,
) -> Result<(), &'static str> {
    writeln!(out, "Starting desktop session...").map_err(|_| OUTPUT_ERROR)?;
    let deadline = Instant::now() + timeout;
    let mut child = command.spawn().map_err(|_| "Cannot launch Sway.")?;
    let result = ipc::wait(&mut child, socket, uid, deadline).and_then(|()| {
        writeln!(out, "Desktop session ready.").map_err(|_| OUTPUT_ERROR)?;
        // No polling, worker or further IPC while the desktop is active.
        let status = child.wait().map_err(|_| "Cannot wait for Sway to exit.")?;
        if !status.success() {
            return Err("Sway exited abnormally.");
        }
        Ok(())
    });
    if result.is_err() && !stop(&mut child) {
        let _ = writeln!(
            io::stderr(),
            "Cleanup incomplete. Cannot confirm Sway has exited."
        );
    }
    result
}

fn pause(deadline: Instant) {
    thread::sleep(
        Duration::from_millis(25).min(deadline.saturating_duration_since(Instant::now())),
    );
}

fn reaped(child: &mut Child) -> bool {
    let deadline = Instant::now() + Duration::from_secs(1);
    loop {
        match child.try_wait() {
            Ok(Some(_)) => return true,
            Ok(None) if Instant::now() < deadline => pause(deadline),
            _ => return false,
        }
    }
}

fn stop(child: &mut Child) -> bool {
    if linux::terminate(child).is_ok() && reaped(child) {
        return true;
    }
    // Never signal a PID if we have lost the ability to establish ownership.
    if matches!(child.try_wait(), Ok(None)) {
        let _ = child.kill();
    }
    reaped(child)
}

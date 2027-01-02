//! One direct child per accepted request. No listener or terminal server.
use super::{ipc, linux, pause, runtime::Storage};
use std::os::unix::fs::{FileTypeExt, MetadataExt};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};
use std::{env, io};

const FOOT: &str = "/usr/bin/foot";
pub(super) const LIMIT: &str = "Close a terminal before opening another (limit 32).";
pub(super) const UNAVAILABLE: &str = "Foot unavailable. Check installation and permissions of /usr/bin/foot, then retry Super+Enter.";
const DISPLAY: &str = "Cannot verify Sway's Wayland connection. Retry Super+Enter.";
const FAILED: &str =
    "Cannot start Foot. Check the login home and Foot installation, then retry Super+Enter.";

pub(super) fn available() -> bool {
    desktop_session::applications::foot_available()
}

pub(super) fn display(message: &[u8]) -> Option<&str> {
    let name = std::str::from_utf8(message).ok()?.strip_suffix('\n')?;
    let number = name.strip_prefix("wayland-")?;
    (!number.is_empty() && number.len() <= 10 && number.bytes().all(|c| c.is_ascii_digit()))
        .then_some(name)
}

fn command(config: &Path, runtime: &Path, ipc: &Path, display: &str, home: &Path) -> Command {
    let mut cmd = Command::new(FOOT);
    cmd.arg("--config")
        .arg(config)
        .current_dir(home)
        .env_clear()
        .env("HOME", home)
        .env("PATH", "/usr/local/bin:/usr/bin:/bin")
        .env("LANG", "C.UTF-8")
        .env("XDG_RUNTIME_DIR", runtime)
        .env("XDG_SESSION_TYPE", "wayland")
        .env("WAYLAND_DISPLAY", display)
        .env("SWAYSOCK", ipc)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    for name in ["USER", "LOGNAME"] {
        if let Some(value) = env::var_os(name) {
            cmd.env(name, value);
        }
    }
    cmd
}

pub(super) fn prepare(
    storage: &mut Storage,
    socket: &Path,
    name: &str,
) -> Result<Command, &'static str> {
    if !available() {
        return Err(UNAVAILABLE);
    }
    let home = env::home_dir().filter(|p| p.is_absolute()).ok_or(FAILED)?;
    let config = storage
        .foot_config()
        .map_err(|_| "Cannot verify private foot.ini. Exit and inspect session storage.")?;
    let runtime = socket.parent().and_then(Path::parent).ok_or(DISPLAY)?;
    Ok(command(&config, runtime, socket, name, &home))
}

pub(super) fn connect(
    socket: &Path,
    name: &str,
    pid: u32,
    uid: u32,
) -> Result<std::os::unix::net::UnixStream, &'static str> {
    let runtime = socket.parent().and_then(Path::parent).ok_or(DISPLAY)?;
    let path = runtime.join(name);
    let meta = path.symlink_metadata().map_err(|_| DISPLAY)?;
    if !meta.file_type().is_socket() || meta.uid() != uid {
        return Err(DISPLAY);
    }
    linux::connect_child(&path, pid, uid).map_err(|_| DISPLAY)
}

#[derive(Default)]
pub(super) struct Terminals {
    children: Vec<Child>,
    // Detached applications can still have unsaved work.
    pub keep_confirmation: bool,
}

impl Terminals {
    pub(super) fn request(
        &mut self,
        message: &[u8],
        build: impl FnOnce(&str) -> Result<Command, &'static str>,
        socket: &Path,
        pid: u32,
        uid: u32,
        signals: &linux::Signals,
    ) -> Result<(), &'static str> {
        // Ignore any other compositor stdout. It is never logged or executed.
        let Some(name) = display(message) else {
            return Ok(());
        };
        if self.children.len() >= 32 {
            return Err(LIMIT);
        }
        let mut cmd = build(name)?;
        let stream = connect(socket, name, pid, uid)?;
        linux::wayland(&mut cmd, stream).map_err(|_| DISPLAY)?;
        ipc::run(socket, pid, uid, "workspace number 2")
            .map_err(|_| "Cannot switch to the terminal workspace. Retry Super+Enter.")?;
        if self.children.is_empty() && !self.keep_confirmation {
            ipc::protect_exit(socket, pid, uid, true)
                .map_err(|_| "Cannot enable terminal exit confirmation. Retry Super+Enter.")?;
        }
        if let Err(error) = self.spawn(signals, &mut cmd) {
            if self.children.is_empty() && !self.keep_confirmation {
                let _ = ipc::protect_exit(socket, pid, uid, false);
            }
            return Err(error);
        }
        Ok(())
    }

    fn spawn(&mut self, signals: &linux::Signals, cmd: &mut Command) -> Result<(), &'static str> {
        self.children.push(signals.spawn(cmd).map_err(|_| FAILED)?);
        Ok(())
    }

    // Report a transition to zero clients, not every child exit.
    pub(super) fn reap(&mut self, err: &mut impl io::Write) -> io::Result<(bool, bool)> {
        let had_windows = !self.children.is_empty();
        let mut failed = false;
        let mut i = 0;
        while i < self.children.len() {
            if let Some(status) = self.children[i].try_wait()? {
                if status.code() == Some(230) || status.code().is_none() {
                    failed = true;
                    let _ = writeln!(
                        err,
                        "Foot exited unexpectedly ({status}). Check Foot and retry Super+Enter."
                    );
                }
                self.children.swap_remove(i).wait()?; // cached by try_wait above
            } else {
                i += 1;
            }
        }
        Ok((had_windows && self.children.is_empty(), failed))
    }

    pub(super) fn shutdown(&mut self) -> Result<(), &'static str> {
        shutdown(&mut self.children)
    }

    pub(super) fn empty(&self) -> bool {
        self.children.is_empty()
    }
}

pub(super) fn shutdown(children: &mut Vec<Child>) -> Result<(), &'static str> {
    // Both deadlines are shared across all windows. Never signal a
    // shell, descendant, process group or PID obtained from Sway.
    for force in [false, true] {
        for child in &mut *children {
            if force {
                if matches!(child.try_wait(), Ok(None)) {
                    let _ = child.kill();
                }
            } else {
                let _ = linux::terminate(child);
            }
        }
        let deadline = Instant::now() + Duration::from_millis(450);
        loop {
            children.retain_mut(|child| !matches!(child.try_wait(), Ok(Some(_))));
            if children.is_empty() {
                return if force {
                    Err("Client shutdown timed out. Forced closure may have lost work.")
                } else {
                    Ok(())
                };
            }
            if Instant::now() >= deadline {
                break;
            }
            pause(deadline);
        }
    }
    Err("Cleanup incomplete. Cannot confirm all owned application processes exited.")
}

#[cfg(test)]
mod tests {
    use super::*;
    use desktop_session::applications::trusted_foot as trusted;

    #[test]
    fn executable_checks_reject_missing_paths_links_and_directories() {
        assert!(trusted(Path::new("/usr/bin/true")));
        assert!(!trusted(Path::new("/usr/bin/true/missing")));
        assert!(!trusted(Path::new("/proc/self/exe")));
        assert!(!trusted(Path::new("/usr/bin")));
        assert!(UNAVAILABLE.contains("/usr/bin/foot"));
    }

    #[test]
    fn requests_only_accept_a_single_numbered_wayland_basename() {
        assert_eq!(display(b"wayland-7\n"), Some("wayland-7"));
        for data in [
            b"wayland-\n".as_slice(),
            b"wayland-1\nwayland-2\n",
            b"../wayland-1\n",
            b"wayland-1;exit\n",
            b"wayland-1\0\n",
            b"wayland-1",
            b"\xff\n",
        ] {
            assert_eq!(display(data), None);
        }
    }

    #[test]
    fn foot_uses_literal_paths_no_shell_command_and_no_server_flags() {
        let config = Path::new("/tmp/a $x; echo/foot.ini");
        let home = Path::new("/tmp/$(false) test");
        let cmd = command(
            config,
            Path::new("/tmp/run"),
            Path::new("/tmp/ipc"),
            "wayland-2",
            home,
        );
        assert_eq!(cmd.get_program(), "/usr/bin/foot");
        assert_eq!(
            cmd.get_args().collect::<Vec<_>>(),
            ["--config".as_ref(), config.as_os_str()]
        );
        assert_eq!(cmd.get_current_dir(), Some(home));
        assert!(cmd.get_envs().all(|(name, _)| matches!(
            name.to_str().unwrap(),
            "LANG"
                | "HOME"
                | "LOGNAME"
                | "USER"
                | "PATH"
                | "XDG_RUNTIME_DIR"
                | "XDG_SESSION_TYPE"
                | "WAYLAND_DISPLAY"
                | "SWAYSOCK"
        )));
    }
}

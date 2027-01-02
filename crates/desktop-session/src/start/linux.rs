//! Linux ABI boundary for Unix IPC, synchronous signals and child lifetime.
#![allow(unsafe_code)]

use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::net::UnixStream;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Child, Command};
use std::time::Instant;
use std::{io, ptr};

const SIGHUP: i32 = 1;
const SIGINT: i32 = 2;
const SIGTERM: i32 = 15;
const SIGCHLD: i32 = 17;
const TRACKED: [i32; 4] = [SIGHUP, SIGINT, SIGTERM, SIGCHLD];

// Linux x86_64 libc sigset_t (glibc and musl). Use libc to populate it.
#[repr(C)]
pub(super) struct Signals([u64; 16]);

#[repr(C)]
struct Address {
    family: u16,
    path: [u8; 108],
}

#[repr(C)]
#[derive(Default)]
struct Credentials {
    pid: i32,
    uid: u32,
    gid: u32,
}

unsafe extern "C" {
    fn socket(domain: i32, kind: i32, protocol: i32) -> i32;
    fn connect(fd: i32, addr: *const Address, len: u32) -> i32;
    fn getsockopt(fd: i32, level: i32, name: i32, value: *mut Credentials, len: *mut u32) -> i32;
    fn kill(pid: i32, signal: i32) -> i32;
    fn sigemptyset(set: *mut Signals) -> i32;
    fn sigaddset(set: *mut Signals, signal: i32) -> i32;
    fn pthread_sigmask(how: i32, set: *const Signals, old: *mut Signals) -> i32;
    fn signal(number: i32, disposition: usize) -> usize;
    fn signalfd(fd: i32, set: *const Signals, flags: i32) -> i32;
    fn poll(fds: *mut PollFd, count: usize, timeout: i32) -> i32;
    fn fcntl(fd: i32, op: i32, ...) -> i32;
    fn sigtimedwait(
        set: *const Signals,
        info: *mut std::ffi::c_void,
        timeout: *const [i64; 2],
    ) -> i32;
    fn prctl(option: i32, ...) -> i32;
    fn getppid() -> i32;
    fn execve(path: *const i8, argv: *const *const i8, envp: *const *const i8) -> i32;
}

impl Signals {
    fn block() -> io::Result<Self> {
        const SIG_BLOCK: i32 = 0;
        let mut set = Self([0; 16]);
        // SAFETY: writable, aligned sigset_t and valid signal numbers.
        unsafe {
            sigemptyset(&mut set);
            for number in TRACKED {
                sigaddset(&mut set, number);
            }
            let error = pthread_sigmask(SIG_BLOCK, &set, ptr::null_mut());
            if error != 0 {
                return Err(io::Error::from_raw_os_error(error));
            }
        }
        Ok(set)
    }

    // Only for the single-purpose start process. Keep signals blocked through
    // cleanup and process exit. The invoking shell's state is independent.
    pub(super) fn install() -> Result<Self, &'static str> {
        const ERROR: &str = "Cannot prepare desktop session signals.";
        let set = Self::block().map_err(|_| ERROR)?;
        for number in TRACKED {
            // SAFETY: SIG_DFL (0) replaces inherited ignores, including
            // SIGCHLD auto-reaping. No asynchronous handler is installed.
            if unsafe { signal(number, 0) } == usize::MAX {
                return Err(ERROR);
            }
        }
        Ok(set)
    }

    pub(super) fn check(&self) -> Result<(), &'static str> {
        // SAFETY: valid blocked set, optional info omitted, zero timespec.
        let number = unsafe { sigtimedwait(self, ptr::null_mut(), &[0, 0]) };
        if number == -1 && io::Error::last_os_error().kind() == io::ErrorKind::WouldBlock {
            return Ok(());
        }
        Self::event(number)
    }

    pub(super) fn descriptor(&self) -> io::Result<OwnedFd> {
        const SFD_CLOEXEC: i32 = 0o2000000;
        // SAFETY: valid blocked set. -1 creates a fresh descriptor.
        let fd = unsafe { signalfd(-1, self, SFD_CLOEXEC) };
        if fd < 0 {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: transfer sole ownership of the new descriptor.
        Ok(unsafe { OwnedFd::from_raw_fd(fd) })
    }

    fn event(number: i32) -> Result<(), &'static str> {
        match number {
            SIGCHLD => Ok(()), // Always confirm with Child::try_wait.
            SIGINT => Err("Desktop session interrupted by SIGINT."),
            SIGTERM => Err("Desktop session interrupted by SIGTERM."),
            SIGHUP => Err("Desktop session interrupted by SIGHUP."),
            _ => Err("Cannot wait for desktop session signals."),
        }
    }

    pub(super) fn spawn(&self, command: &mut Command) -> io::Result<Child> {
        self.prepare(command);
        command.spawn()
    }

    // Do not let execvp fall back to /bin/sh for an unrecognized executable.
    pub(super) fn application(&self, command: &mut Command) -> io::Result<Child> {
        use std::ffi::CString;
        let argv = std::iter::once(command.get_program())
            .chain(command.get_args())
            .map(|s| CString::new(s.as_bytes()))
            .collect::<Result<Vec<_>, _>>()?;
        let envp = command
            .get_envs()
            .filter_map(|(key, value)| {
                let mut pair = key.to_owned();
                pair.push("=");
                pair.push(value?);
                Some(CString::new(pair.as_bytes()))
            })
            .collect::<Result<Vec<_>, _>>()?;
        if argv.len() > 65 || envp.len() > 32 {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        self.prepare(command);
        // SAFETY: the closure owns all strings across fork. Fill fixed,
        // null-terminated pointer arrays on the child stack. execve is
        // async-signal-safe and returns only on failure. Never reach execvp.
        unsafe {
            command.pre_exec(move || {
                let mut args = [ptr::null(); 66];
                let mut vars = [ptr::null(); 33];
                for (slot, s) in args.iter_mut().zip(&argv) {
                    *slot = s.as_ptr();
                }
                for (slot, s) in vars.iter_mut().zip(&envp) {
                    *slot = s.as_ptr();
                }
                execve(args[0], args.as_ptr(), vars.as_ptr());
                Err(io::Error::last_os_error())
            });
        }
        command.spawn()
    }

    fn prepare(&self, command: &mut Command) {
        const PR_SET_PDEATHSIG: i32 = 1;
        const SIG_UNBLOCK: i32 = 1;
        let parent = std::process::id() as i32;
        let set = Self(self.0);
        // SAFETY: after fork use only the Linux prctl syscall wrapper,
        // getppid, pthread_sigmask and raw errno construction. No allocation,
        // locks or Rust runtime cleanup. The captured set is owned and valid.
        unsafe {
            command.pre_exec(move || {
                if prctl(PR_SET_PDEATHSIG, SIGTERM as u64, 0u64, 0u64, 0u64) != 0 {
                    return Err(io::Error::last_os_error());
                }
                // If reparented before arming, no death signal was queued.
                if getppid() != parent {
                    return Err(io::Error::from_raw_os_error(3)); // ESRCH
                }
                let error = pthread_sigmask(SIG_UNBLOCK, &set, ptr::null_mut());
                if error != 0 {
                    return Err(io::Error::from_raw_os_error(error));
                }
                Ok(())
            });
        }
    }
}

#[repr(C)]
struct PollFd {
    fd: i32,
    events: i16,
    revents: i16,
}

// signalfd only wakes poll. Signals::check consumes pending signals before
// the next child status check, including exits racing with the wait.
pub(super) fn wait(
    signals: &OwnedFd,
    requests: &impl AsRawFd,
    home: &impl AsRawFd,
    shell: Option<&std::os::unix::net::UnixDatagram>,
    deadline: Option<Instant>,
) -> io::Result<()> {
    // poll ignores negative descriptors. Only shell startup needs a timer.
    let timeout = deadline.map_or(-1, |end| {
        end.saturating_duration_since(Instant::now())
            .as_millis()
            .saturating_add(1)
            .min(i32::MAX as u128) as i32
    });
    let mut fds = [
        signals.as_raw_fd(),
        requests.as_raw_fd(),
        home.as_raw_fd(),
        shell.map_or(-1, AsRawFd::as_raw_fd),
    ]
    .map(|fd| PollFd {
        fd,
        events: 1,
        revents: 0, // POLLIN
    });
    // SAFETY: the array is writable for fds.len() entries.
    if unsafe { poll(fds.as_mut_ptr(), fds.len(), timeout) } < 0 {
        return Err(io::Error::last_os_error());
    }
    // The optional client's receive/status check handles its own failures.
    if fds[..3].iter().any(|fd| fd.revents & !1 != 0) {
        return Err(io::ErrorKind::BrokenPipe.into());
    }
    Ok(())
}

// Pass the verified connection itself to libwayland. A path replacement
// between verification and exec cannot redirect this client.
pub(super) fn wayland(command: &mut Command, stream: UnixStream) -> io::Result<()> {
    const F_SETFD: i32 = 2;
    stream.set_nonblocking(false)?;
    command.env("WAYLAND_SOCKET", stream.as_raw_fd().to_string());
    // SAFETY: the closure owns the stream. fcntl is async-signal-safe and
    // changes only the child's copy of the descriptor after fork.
    unsafe {
        command.pre_exec(move || {
            if fcntl(stream.as_raw_fd(), F_SETFD, 0i32) < 0 {
                return Err(io::Error::last_os_error());
            }
            Ok(())
        });
    }
    Ok(())
}

pub(super) fn connect_child(path: &Path, pid: u32, uid: u32) -> io::Result<UnixStream> {
    const AF_UNIX: i32 = 1;
    const SOCK_STREAM: i32 = 1;
    const SOCK_NONBLOCK: i32 = 0o4000;
    const SOCK_CLOEXEC: i32 = 0o2000000;
    const SOL_SOCKET: i32 = 1;
    const SO_PEERCRED: i32 = 17;

    let mut addr = Address {
        family: AF_UNIX as u16,
        path: [0; 108],
    };
    let bytes = path.as_os_str().as_bytes();
    if bytes.len() >= addr.path.len() || bytes.contains(&0) {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    addr.path[..bytes.len()].copy_from_slice(bytes);

    // SAFETY: Linux socket takes integer arguments. Transfer the new descriptor
    // exactly once so every subsequent error also closes it.
    let fd = unsafe { socket(AF_UNIX, SOCK_STREAM | SOCK_NONBLOCK | SOCK_CLOEXEC, 0) };
    if fd < 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: fd is a fresh, owned Unix stream descriptor.
    let stream = unsafe { UnixStream::from_raw_fd(fd) };
    // SAFETY: addr is a fully initialized Linux sockaddr_un with a trailing NUL.
    if unsafe { connect(stream.as_raw_fd(), &addr, size_of::<Address>() as u32) } != 0 {
        return Err(io::Error::last_os_error());
    }

    let mut peer = Credentials::default();
    let mut len = size_of::<Credentials>() as u32;
    // SAFETY: the writable ucred and socklen_t buffers match the supplied size.
    if unsafe {
        getsockopt(
            stream.as_raw_fd(),
            SOL_SOCKET,
            SO_PEERCRED,
            &mut peer,
            &mut len,
        )
    } != 0
    {
        return Err(io::Error::last_os_error());
    }
    if len != size_of::<Credentials>() as u32
        || peer.pid <= 0
        || peer.pid as u32 != pid
        || peer.uid != uid
    {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    Ok(stream)
}

pub(super) fn terminate(child: &mut Child) -> io::Result<()> {
    send(child, SIGTERM)
}

fn send(child: &mut Child, number: i32) -> io::Result<()> {
    if child.try_wait()?.is_none() {
        let pid = child.id() as i32;
        // SAFETY: positive PID only. This supervisor is the sole reaper and
        // the child remains unreaped, so the kernel cannot reuse its PID.
        if pid <= 0 || unsafe { kill(pid, number) } != 0 {
            return Err(io::Error::last_os_error());
        }
    }
    Ok(())
}

#[cfg(test)]
pub(super) mod test {
    use super::*;

    pub(crate) fn supervisor(command: &mut Command) -> Child {
        // SAFETY: block before exec so every test harness thread inherits
        // the mask. Simulate a caller ignoring SIGTERM and SIGCHLD. Only
        // async-signal-safe mask/disposition changes in the forked child.
        unsafe {
            command.pre_exec(|| {
                Signals::block()?;
                signal(SIGTERM, 1);
                signal(SIGCHLD, 1);
                Ok(())
            });
        }
        command.spawn().unwrap()
    }

    pub(crate) fn interrupt(child: &mut Child, name: &str) {
        let number = match name {
            "int" => SIGINT,
            "hup" => SIGHUP,
            _ => SIGTERM,
        };
        send(child, number).unwrap();
    }

    pub(crate) fn ignore_term() {
        // SAFETY: SIG_IGN in the isolated test compositor only.
        unsafe { signal(SIGTERM, 1) };
    }

    pub(crate) fn signal_self() {
        // SAFETY: only the calling test subprocess, never a process group.
        assert_eq!(unsafe { kill(std::process::id() as i32, SIGTERM) }, 0);
    }
}

//! Small Linux ABI boundary. Stable Rust lacks nonblocking Unix connect,
//! SO_PEERCRED and graceful child signalling.
#![allow(unsafe_code)]

use std::io;
use std::os::fd::{AsRawFd, FromRawFd};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::process::Child;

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
    const SIGTERM: i32 = 15;
    if child.try_wait()?.is_none() {
        let pid = child.id() as i32;
        // SAFETY: positive PID only. This supervisor is the sole reaper and
        // the child remains unreaped, so the kernel cannot reuse its PID.
        if pid <= 0 || unsafe { kill(pid, SIGTERM) } != 0 {
            return Err(io::Error::last_os_error());
        }
    }
    Ok(())
}

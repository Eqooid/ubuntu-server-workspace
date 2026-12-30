use super::{linux, pause};
use std::io::{self, Read, Write};
use std::os::unix::fs::{FileTypeExt, MetadataExt};
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::process::Child;
use std::time::{Duration, Instant};

// i3-ipc header, empty payload, GET_BINDING_MODES (8), native x86_64 order.
const REQUEST: &[u8; 14] = b"i3-ipc\0\0\0\0\x08\0\0\0";
const EARLY: &str =
    "Sway exited before desktop readiness was confirmed. Check the seat and graphics setup.";
const TIMEOUT: &str = "Timed out waiting for Sway readiness.";
const IPC_FAILED: &str = "Sway IPC readiness request failed.";

fn remaining(deadline: Instant) -> Result<Duration, &'static str> {
    deadline
        .checked_duration_since(Instant::now())
        .filter(|d| !d.is_zero())
        .ok_or(TIMEOUT)
}

fn read_until(
    stream: &mut UnixStream,
    mut buffer: &mut [u8],
    deadline: Instant,
    signals: &linux::Signals,
) -> Result<(), &'static str> {
    while !buffer.is_empty() {
        // Bound interruption latency even if the verified peer stops midway
        // through a reply. Never renew the overall startup deadline.
        signals.check()?;
        stream
            .set_read_timeout(Some(remaining(deadline)?.min(Duration::from_millis(50))))
            .map_err(|_| IPC_FAILED)?;
        match stream.read(buffer) {
            Ok(0) => return Err(IPC_FAILED),
            Ok(n) => buffer = &mut buffer[n..],
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
                ) => {}
            Err(_) => return Err(IPC_FAILED),
        }
    }
    Ok(())
}

fn exchange(
    stream: &mut UnixStream,
    deadline: Instant,
    signals: &linux::Signals,
) -> Result<(), &'static str> {
    stream.set_nonblocking(false).map_err(|_| IPC_FAILED)?;
    stream
        .set_write_timeout(Some(remaining(deadline)?.min(Duration::from_millis(50))))
        .map_err(|_| IPC_FAILED)?;
    stream.write_all(REQUEST).map_err(|_| IPC_FAILED)?;
    let mut header = [0; 14];
    read_until(stream, &mut header, deadline, signals)?;
    let mut body = [0; 64];
    let length = u32::from_ne_bytes(header[6..10].try_into().unwrap()) as usize;
    if header[..6] != REQUEST[..6] || header[10..] != REQUEST[10..] || length > body.len() {
        return Err(IPC_FAILED);
    }
    read_until(stream, &mut body[..length], deadline, signals)?;
    // This configuration defines no additional binding modes. Accept either
    // compact or spaced JSON, without accepting arbitrary response text.
    let mode = std::str::from_utf8(&body[..length])
        .ok()
        .and_then(|s| s.trim().strip_prefix('[')?.strip_suffix(']'));
    if mode.map(str::trim) != Some("\"default\"") {
        return Err(IPC_FAILED);
    }
    Ok(())
}

fn alive(child: &mut Child) -> Result<(), &'static str> {
    match child.try_wait() {
        Ok(None) => Ok(()),
        Ok(Some(_)) => Err(EARLY),
        Err(_) => Err("Cannot inspect the Sway child process."),
    }
}

pub(super) fn wait(
    child: &mut Child,
    path: &Path,
    uid: u32,
    deadline: Instant,
    signals: &linux::Signals,
) -> Result<(), &'static str> {
    loop {
        signals.check()?;
        alive(child)?;
        if Instant::now() >= deadline {
            return Err(TIMEOUT);
        }
        let connection = path.symlink_metadata().and_then(|meta| {
            if !meta.file_type().is_socket() || meta.uid() != uid {
                return Err(io::ErrorKind::PermissionDenied.into());
            }
            linux::connect_child(path, child.id(), uid)
        });
        match connection {
            Ok(mut stream) => {
                let reply = exchange(&mut stream, deadline, signals);
                signals.check()?;
                alive(child)?;
                if Instant::now() >= deadline {
                    return Err(TIMEOUT);
                }
                return reply;
            }
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::NotFound
                        | io::ErrorKind::ConnectionRefused
                        | io::ErrorKind::WouldBlock
                ) =>
            {
                pause(deadline)
            }
            Err(_) => return Err("Cannot verify the Sway IPC socket and child identity."),
        }
    }
}

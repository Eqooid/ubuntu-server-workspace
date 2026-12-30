use super::{linux, pause};
use std::io::{self, Read, Write};
use std::os::unix::fs::{FileTypeExt, MetadataExt};
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::process::Child;
use std::time::Instant;

// i3-ipc header, empty payload, GET_BINDING_MODES (8), native x86_64 order.
const REQUEST: &[u8; 14] = b"i3-ipc\0\0\0\0\x08\0\0\0";
const EARLY: &str = "Sway exited before desktop readiness was confirmed.";
const TIMEOUT: &str = "Timed out waiting for Sway readiness.";

fn remaining(deadline: Instant) -> io::Result<std::time::Duration> {
    deadline
        .checked_duration_since(Instant::now())
        .filter(|d| !d.is_zero())
        .ok_or_else(|| io::ErrorKind::TimedOut.into())
}

fn read_until(stream: &mut UnixStream, mut buffer: &mut [u8], deadline: Instant) -> io::Result<()> {
    while !buffer.is_empty() {
        stream.set_read_timeout(Some(remaining(deadline)?))?;
        let count = stream.read(buffer)?;
        if count == 0 {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        buffer = &mut buffer[count..];
    }
    Ok(())
}

fn exchange(stream: &mut UnixStream, deadline: Instant) -> io::Result<()> {
    stream.set_nonblocking(false)?;
    stream.set_write_timeout(Some(remaining(deadline)?))?;
    stream.write_all(REQUEST)?;
    let mut header = [0; 14];
    read_until(stream, &mut header, deadline)?;
    let mut body = [0; 64];
    let length = u32::from_ne_bytes(header[6..10].try_into().unwrap()) as usize;
    if header[..6] != REQUEST[..6] || header[10..] != REQUEST[10..] || length > body.len() {
        return Err(io::ErrorKind::InvalidData.into());
    }
    read_until(stream, &mut body[..length], deadline)?;
    // This configuration defines no additional binding modes. Accept either
    // compact or spaced JSON, without accepting arbitrary response text.
    let mode = std::str::from_utf8(&body[..length])
        .ok()
        .and_then(|s| s.trim().strip_prefix('[')?.strip_suffix(']'));
    if mode.map(str::trim) != Some("\"default\"") {
        return Err(io::ErrorKind::InvalidData.into());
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
) -> Result<(), &'static str> {
    loop {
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
                let reply = exchange(&mut stream, deadline);
                alive(child)?;
                if Instant::now() >= deadline {
                    return Err(TIMEOUT);
                }
                return reply.map_err(|_| "Sway IPC readiness request failed.");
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

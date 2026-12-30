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
    signals: Option<&linux::Signals>,
) -> Result<(), &'static str> {
    while !buffer.is_empty() {
        // Bound interruption latency even if the verified peer stops midway
        // through a reply. Never renew the overall startup deadline.
        if let Some(signals) = signals {
            signals.check()?;
        }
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
    signals: Option<&linux::Signals>,
    request: &[u8],
) -> Result<(), &'static str> {
    stream.set_nonblocking(false).map_err(|_| IPC_FAILED)?;
    stream
        .set_write_timeout(Some(remaining(deadline)?.min(Duration::from_millis(50))))
        .map_err(|_| IPC_FAILED)?;
    stream.write_all(request).map_err(|_| IPC_FAILED)?;
    let mut header = [0; 14];
    read_until(stream, &mut header, deadline, signals)?;
    let mut body = [0; 64];
    let length = u32::from_ne_bytes(header[6..10].try_into().unwrap()) as usize;
    if header[..6] != REQUEST[..6] || header[10..] != request[10..14] || length > body.len() {
        return Err(IPC_FAILED);
    }
    read_until(stream, &mut body[..length], deadline, signals)?;
    let reply = std::str::from_utf8(&body[..length])
        .map_err(|_| IPC_FAILED)?
        .trim();
    let inner = |left, right| reply.strip_prefix(left).and_then(|s| s.strip_suffix(right));
    let valid = if request == REQUEST {
        inner('[', ']').is_some_and(|s| {
            s.split(',')
                .map(str::trim)
                .eq([r#""default""#, r#""work""#, r#""confirm""#])
        })
    } else {
        inner('[', ']')
            .and_then(|s| s.trim().strip_prefix('{')?.strip_suffix('}'))
            .and_then(|s| s.split_once(':'))
            .is_some_and(|(key, value)| key.trim() == r#""success""# && value.trim() == "true")
    };
    if !valid {
        return Err(IPC_FAILED);
    }
    Ok(())
}

pub(super) fn protect_exit(
    path: &Path,
    pid: u32,
    uid: u32,
    work: bool,
) -> Result<(), &'static str> {
    run(
        path,
        pid,
        uid,
        if work { "mode work" } else { "mode default" },
    )
}

// RUN_COMMAND (0). Accept only literals from the supervisor, never client data.
pub(super) fn run(
    path: &Path,
    pid: u32,
    uid: u32,
    command: &'static str,
) -> Result<(), &'static str> {
    let mut request = Vec::from(&b"i3-ipc"[..]);
    request.extend_from_slice(&(command.len() as u32).to_ne_bytes());
    request.extend_from_slice(&[0; 4]);
    request.extend_from_slice(command.as_bytes());
    let mut stream = linux::connect_child(path, pid, uid).map_err(|_| IPC_FAILED)?;
    exchange(
        &mut stream,
        Instant::now() + Duration::from_millis(250),
        None,
        &request,
    )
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
                let reply = exchange(&mut stream, deadline, Some(signals), REQUEST);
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

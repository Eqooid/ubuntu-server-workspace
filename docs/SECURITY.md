# Security boundaries

## Current CLI

Run as an ordinary user. The executable requests no elevation and performs no system configuration, logging, telemetry or shell execution. It opens no network connections or listeners. Help, version and argument errors launch no children.

Only the documented help and version flags and the commands `check` and `start` are accepted. Invalid OS strings are rejected before lossy conversion for display. Diagnostics escape controls, quotes and non-ASCII characters to prevent terminal instructions or forged lines. The first rejected argument appears on stderr. Keep secrets out of arguments and never record credentials or complete environments in logs.

The [readiness check](ARCHITECTURE.md#t06-read-only-checks) uses fixed paths under `/usr/bin` for `loginctl`, `udevadm` and GNU `test`. Each query runs through GNU `timeout` with a two-second deadline and one second of termination grace. Arguments are passed directly with a cleared environment, C locale, closed input and discarded helper errors. Reads are limited to 64 KiB per source. Device queries accept up to 256 matching nodes per directory and the session scan covers up to 512 processes. Unavailable required evidence blocks success.

The check reports fixed diagnostic text. It opens no device streams, graphical sockets or runtime directory entries. It never runs Sway, changes permissions, cleans up files or reserves a session. Startup validates again because system state can change.

## Manual startup

The [foreground controller](ARCHITECTURE.md#t07-foreground-session) trusts the Ubuntu system directories and the logged-in account. It opens the standard runtime directory with directory-only and no-follow flags, then verifies ownership and mode 0700 on the descriptor before locking. An alternate runtime path cannot select a different lock. Advisory locking cannot constrain arbitrary programs running as the same user.

The launcher checks for a root-owned regular Sway executable without set-ID bits or group/other write access. It passes structured arguments and clears the environment. It supplies a fixed PATH and locale, the verified seat and runtime path, HOME when available and a new private SWAYSOCK path. Inherited display, socket, loader, backend, renderer and driver overrides are discarded. Sway output is suppressed to avoid exposing untrusted diagnostics.

The launcher exclusively creates `desktop-session-<supervisor-pid>/config` under the runtime directory. It checks the device and inode of the open directory and file before unlinking the config and removes only an empty session directory. Sway manages its own [IPC path](https://github.com/swaywm/sway/blob/1.9/sway/ipc-server.c#L79-L116). The controller never unlinks IPC or Wayland sockets, searches by process name to terminate a session or reuses a stale directory.

Unsafe Rust is denied except in `src/start/linux.rs`. Stable Rust lacks the required nonblocking Unix connect, [SO_PEERCRED](https://man7.org/linux/man-pages/man7/unix.7.html) and SIGTERM interfaces. The wrapper owns its socket descriptor, verifies credentials before sending data and restricts signalling to a positive unreaped child PID. The IPC probe rejects symlinks and oversized replies and shares one deadline across connection attempts and reads.

T07 has no third-party crates. Review future dependencies for provenance, maintenance, vulnerabilities, enabled features and transitive exposure before approval.

## Controls required for later tasks

- Reject privileged graphical startup. Preserve device permissions. Launch fixed executables with structured arguments and avoid arbitrary shell evaluation.
- Verify ownership and permissions of private per-user runtime directories. Create files safely, reject unsafe links and never reuse foreign state.
- Track process identities and owned files. Limit cleanup to the current invocation. Never terminate by name or disrupt independent workloads.
- Require confirmation of the specific target, impact and operation before destructive work. Separate approved privileged preparation, narrow elevation, execution and verification. Avoid permanent root processes.
- For future opt-in SSH operations, verify host identity, require deliberate first trust and stop on key changes. Keep credentials in existing OS or SSH facilities. Never silently fall back to the local host.

These future controls follow [specification §§10 and 14](PROJECT_MASTER_SPECIFICATION.md).

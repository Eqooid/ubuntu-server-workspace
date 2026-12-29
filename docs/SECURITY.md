# Security boundaries

## Current CLI

Run as an ordinary user. The executable requests no elevation and performs no system configuration, file management, logging, telemetry or shell execution. It opens no network connections or listeners. Help, version and argument errors launch no children.

Only the documented help and version flags and the single command `check` are accepted. Invalid OS strings are rejected before lossy conversion for display. Diagnostics escape controls, quotes and non-ASCII characters to prevent terminal instructions or forged lines. The first rejected argument appears on stderr. Keep secrets out of arguments and never record credentials or complete environments in logs.

The [readiness check](ARCHITECTURE.md#t06-read-only-checks) uses fixed paths under `/usr/bin` for `loginctl`, `udevadm` and GNU `test`. Each query runs through GNU `timeout` with a two-second deadline and one second of termination grace. Arguments are passed directly with a cleared environment, C locale, closed input and discarded helper errors. Reads are limited to 64 KiB per source. Device queries accept up to 256 matching nodes per directory and the session scan covers up to 512 processes. Unavailable required evidence blocks success.

Only fixed diagnostic text is reported. No device streams, graphical sockets or runtime directory entries are opened. The check never runs Sway, changes permissions, cleans up files or reserves a session. A later startup must validate again because system state can change.

The binary and integration tests forbid unsafe Rust. T06 has no third-party crates. Review future dependencies for provenance, maintenance, vulnerabilities, enabled features and transitive exposure before approval.

## Controls required for later tasks

- Reject privileged graphical startup. Preserve device permissions. Launch fixed executables with structured arguments and avoid arbitrary shell evaluation.
- Verify ownership and permissions of private per-user runtime directories. Create files safely, reject unsafe links and never reuse foreign state.
- Track process identities and owned files. Limit cleanup to the current invocation. Never terminate by name or disrupt independent workloads.
- Require confirmation of the specific target, impact and operation before destructive work. Separate approved privileged preparation, narrow elevation, execution and verification. Avoid permanent root processes.
- For future opt-in SSH operations, verify host identity, require deliberate first trust and stop on key changes. Keep credentials in existing OS or SSH facilities. Never silently fall back to the local host.

These future controls follow [specification §§10 and 14](PROJECT_MASTER_SPECIFICATION.md).

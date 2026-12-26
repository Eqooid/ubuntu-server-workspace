# Security boundaries

## Current CLI

Run as an ordinary user. The executable reads OS arguments, writes informational text or a diagnostic and exits. It requests no elevation and performs no system configuration, file management, logging, telemetry, shell execution or child process launch. It opens no network connections or listeners.

Only the documented help and version flags are accepted. Invalid OS strings are rejected before lossy conversion for display. Diagnostics escape controls, quotes and non-ASCII characters to prevent terminal instructions or forged lines. The first rejected argument appears on stderr. Keep secrets out of arguments and never record credentials or complete environments in logs.

The binary and integration tests forbid unsafe Rust. T01 has no third-party crates. Review future dependencies for provenance, maintenance, vulnerabilities, enabled features and transitive exposure before approval.

## Controls required for later tasks

- Reject privileged graphical startup. Preserve device permissions. Launch fixed executables with structured arguments and avoid arbitrary shell evaluation.
- Verify ownership and permissions of private per-user runtime directories. Create files safely, reject unsafe links and never reuse foreign state.
- Track process identities and owned files. Limit cleanup to the current invocation. Never terminate by name or disrupt independent workloads.
- Require confirmation of the specific target, impact and operation before destructive work. Separate approved privileged preparation, narrow elevation, execution and verification. Avoid permanent root processes.
- For future opt-in SSH operations, verify host identity, require deliberate first trust and stop on key changes. Keep credentials in existing OS or SSH facilities. Never silently fall back to the local host.

These future controls follow [specification §§10 and 14](PROJECT_MASTER_SPECIFICATION.md). T01 has no session, remote or privileged operation to secure.

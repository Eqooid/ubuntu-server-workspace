# Architecture

## CLI execution path

The shell remains the primary interface. The default workspace member is `crates/desktop-session`. A small standard-library CLI establishes FR-02 and keeps help usable on a displayless host. There is no session state to store, supervise or share.

1. `src/main.rs` reads native OS arguments and skips the executable name.
2. `src/cli.rs` accepts one help or version flag or the single command `check`. No arguments select help. Parsing performs no process I/O.
3. The entry point writes help or the Cargo package version to stdout and returns 0. It escapes the first invalid argument for stderr and returns 2. A failed stdout write returns 1. Only `check` enters readiness inspection.

## T06 read-only checks

`src/readiness` reports ordered findings and selects the [output stream and exit status](../README.md#runtime-readiness). Its Linux modules collect a single snapshot and evaluate the following evidence.

- OS release and build architecture identify the target platform. Server installation role and boot behavior need independent confirmation. Neither the default boot target nor display manager presence determines readiness.
- Procfs supplies real and effective UIDs, controlling device and foreground process group. Redirection does not change the controlling VT. The VT must match both the kernel foreground VT and logind's TTY and VT number.
- `loginctl show-session self` identifies the caller independently of environment variables. Require matching ownership, local active user class, text session and seat. `show-seat` must report the same active session with VT and graphics capability. Inherited SSH indicators trigger a warning. A remote login, pseudo-terminal or missing authoritative evidence blocks readiness.
- A graphical session type, registered display or competing active seat owner blocks readiness. A standalone Sway can still appear as a text login. Check the caller's cgroup v2 process list for the same user, controlling VT and Sway executable. Ignore stale runtime files, display variables and unrelated sessions. The snapshot can miss changes, other cgroups or unregistered compositors. T07 still needs atomic duplicate prevention and owned compositor verification.
- Require a canonical absolute runtime directory owned by the effective UID, mode 0700 and read, write and search access. Check the fixed Sway path for a regular executable file without running it.
- Enumerate numbered DRM and input character devices. One batched `udevadm info` query associates seat-tagged primaries and input events with the active seat. An omitted `ID_SEAT` denotes the systemd default seat. Check connector status only for matching cards. Access assessment relies on logind eligibility. No device is acquired, no events are read and no rendering path is selected.

Unit tests exercise simulated terminal, session, device and permission states. Integration tests cover CLI streams, untrusted hints and stale runtime state. No graphical libraries or session lifecycle operations are involved.

## Development tooling

`tools/workspace-benchmark` is a separate, manually invoked development executable. It reads Linux counters during a bounded window, writes local evidence and exits. Neither package depends on the other. The production CLI never starts the observer.

## Approved direction for later tasks

The CLI will remain available for diagnostics and explicit control. A future controller will recheck prerequisites, reserve the session, track owned children and verify compositor readiness before launching clients. Shutdown and recovery must use bounded waits, reap owned children, remove only owned state and return control to the original shell.

An existing Wayland compositor will handle input, focus and windows. The terminal and native Rust session information window will be clients. Keep graphics and rendering dependencies isolated from informational operations. Sway and Foot are evaluation candidates. Selection and supervision details require evidence.

The GUI will present session state and keyboard-accessible controls. A possible later TUI may offer keyboard selection over shared operations without graphics. Neither interface may own independent host services. Work launched inside a session terminal can end with it. Existing server workloads and access through other consoles or SSH must survive session failure.

See [specification §§4–8 and 21](PROJECT_MASTER_SPECIFICATION.md) for lifecycle, interface boundaries and exclusions.

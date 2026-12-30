# Architecture

## CLI execution path

The shell remains the primary interface. The default workspace member is `crates/desktop-session`. A small standard-library CLI establishes FR-02 and keeps help usable on a displayless host.

1. `src/main.rs` reads native OS arguments and skips the executable name.
2. `src/cli.rs` accepts one help or version flag or the single command `check` or `start`. No arguments select help. Parsing performs no process I/O.
3. The entry point writes help or the Cargo package version to stdout and returns 0. It escapes the first invalid argument for stderr and returns 2. A failed stdout write returns 1. Both commands enter readiness inspection on Linux. Only `start` can launch graphics.

## T06 read-only checks

`src/readiness` reports ordered findings and selects the [output stream and exit status](../README.md#runtime-readiness). Its Linux modules collect a single snapshot and evaluate the following evidence.

- OS release and build architecture identify the target platform. Server installation role and boot behavior need independent confirmation. Neither the default boot target nor display manager presence determines readiness.
- Procfs supplies real and effective UIDs, controlling device and foreground process group. Redirection does not change the controlling VT. The VT must match both the kernel foreground VT and logind's TTY and VT number.
- `loginctl show-session self` identifies the caller independently of environment variables. Require matching ownership, local active user class, text session and seat. `show-seat` must report the same active session with VT and graphics capability. Inherited SSH indicators trigger a warning. A remote login, pseudo-terminal or missing authoritative evidence blocks readiness.
- A graphical session type, registered display or competing active seat owner blocks readiness. A standalone Sway can still appear as a text login. Check the caller's cgroup v2 process list for the same user, controlling VT and Sway executable. Ignore stale runtime files, display variables and unrelated sessions. The snapshot can miss changes, other cgroups or unregistered compositors.
- Require a canonical absolute runtime directory owned by the effective UID, mode 0700 and read, write and search access. Check the fixed Sway path for a regular executable file without running it.
- Enumerate numbered DRM and input character devices. One batched `udevadm info` query associates seat-tagged primaries and input events with the active seat. An omitted `ID_SEAT` denotes the systemd default seat. Check connector status only for matching cards. Access assessment relies on logind eligibility. No device is acquired, no events are read and no rendering path is selected.

Unit tests exercise simulated terminal, session, device and permission states. Integration tests cover CLI streams, untrusted hints and stale runtime state. No graphical libraries or session lifecycle operations are involved.

## T07 foreground session

1. `src/start` runs the shared inspection with stricter SSH and keyboard requirements. Both exit shortcuts need a keyboard. The check command retains its original warnings.
2. The controller requires `XDG_RUNTIME_DIR` to match `/run/user/<uid>` and takes an exclusive nonblocking `File::try_lock` on that directory. The kernel arbitrates simultaneous starts. There is no PID file or lock file to reclaim. The supervisor holds the descriptor through cleanup and explicitly unlocks it before closing.
3. A fresh mode-0700 subdirectory contains a mode-0600 copy of the embedded experiment configuration. The controller launches only `/usr/bin/sway -c <absolute-config-path>`. Sway chooses its renderer and manages the display, input and Wayland sockets. XWayland, swaybg and swaynag stay disabled.
4. Within ten seconds of launch the controller must connect to the new private IPC path, verify the kernel peer PID and UID against the unreaped child and account, and receive a valid [GET_BINDING_MODES reply](https://manpages.ubuntu.com/manpages/noble/man7/sway-ipc.7.html) containing only the default mode. It checks child status again before announcing readiness. This proves IPC responsiveness. Display output, keyboard delivery and renderer selection need physical verification.
5. The controller blocks in `Child::wait` until Sway exits. An early exit or unsuccessful status fails the command. Startup failure requests SIGTERM for the owned child, allows one second for reaping and, if still running, uses `Child::kill` with another second to reap. Cleanup failures have separate diagnostics. Normal success follows reaping, configuration cleanup and return to the original shell.

The lock coordinates cooperating launchers on the same runtime filesystem. Supervisor death releases it even if Sway survives. A surviving session may be detected by the console checks, but those checks cannot guarantee exclusion after a crash. Verify the existing session and use its exit bindings before retrying. Unexpected termination may leave private files or compositor sockets. No automatic recovery or stale-file deletion is claimed.

## Development tooling

`tools/workspace-benchmark` is a separate, manually invoked development executable. It reads Linux counters during a bounded window, writes local evidence and exits. Neither package depends on the other. The production CLI never starts the observer.

## Approved direction for later tasks

Shutdown and recovery qualification remains for T08. Future clients must start only after compositor readiness and remain within the controller's ownership boundary.

An existing Wayland compositor will handle input, focus and windows. The terminal and native Rust session information window will be clients. Keep graphics and rendering dependencies isolated from informational operations. Sway and Foot are evaluation candidates. Selection and supervision details require evidence.

The GUI will present session state and keyboard-accessible controls. A possible later TUI may offer keyboard selection over shared operations without graphics. Neither interface may own independent host services. Work launched inside a session terminal can end with it. Existing server workloads and access through other consoles or SSH must survive session failure.

See [specification §§4–8 and 21](PROJECT_MASTER_SPECIFICATION.md) for lifecycle, interface boundaries and exclusions.

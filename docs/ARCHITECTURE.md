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
3. A fresh mode-0700 subdirectory contains a mode-0600 copy of the embedded session configuration. The controller launches `/usr/bin/sway -c <absolute-config-path>`. Sway chooses its renderer and manages the display, input and Wayland sockets. XWayland, swaybg and swaynag stay disabled.
4. Within ten seconds of launch the controller must connect to the new private IPC path, verify the kernel peer PID and UID against the unreaped child and account, and receive a valid [GET_BINDING_MODES reply](https://manpages.ubuntu.com/manpages/noble/man7/sway-ipc.7.html) matching the configured modes. It checks child status again before announcing readiness. This proves IPC responsiveness. Display output, keyboard delivery and renderer selection need physical verification.
5. The supervisor remains in the shell's foreground job. It never reads keyboard input, changes terminal settings or signals a process group. Sway handles the exit bindings and the display transition. T08 extends the wait and cleanup below.

## T08 shutdown and recovery

Only `start` blocks SIGINT, SIGTERM, SIGHUP and SIGCHLD. A hangup can mean the controlling terminal disappeared. The single foreground supervisor checks pending signals after the bounded preflight and during startup. IPC reads use intervals of at most 50 ms within the original ten-second deadline. T09 extends the active wait to block on [signalfd](https://man7.org/linux/man-pages/man2/signalfd.2.html) and terminal requests together. SIGCHLD prompts a child status check. There is no worker, asynchronous handler or idle timer.

The controller records the open storage and direct child as each becomes available. All outcomes use the same cleanup. A reaped child needs no signal. Otherwise the supervisor requests SIGTERM, waits up to one second and checks ownership again before using SIGKILL on a still-unreaped child. It allows another second to reap. These waits check status at intervals of at most 25 ms. Further interrupts stay blocked through cleanup and cannot shorten or restart the deadlines. Reaping failure leaves the files for inspection. The reservation spans cleanup and closes on return. Cleanup errors are reported independently of the initiating failure.

Only a successful exit after readiness and completed cleanup returns 0. An early exit, crash, startup failure, supervisor interruption, shutdown timeout or incomplete cleanup returns 1. Invalid arguments return 2. A zero exit from Sway alone cannot identify which action requested it.

Before exec the child requests [parent-death SIGTERM](https://man7.org/linux/man-pages/man2/PR_SET_PDEATHSIG.2const.html) and checks the original parent PID after arming. A changed parent aborts launch. The creating thread lives for the whole session. Ordinary exec preserves the request. Privileged exec, file capabilities or credential changes can clear it. This is best effort. A blocked or unresponsive compositor can outlive the supervisor and no escalation remains after supervisor death.

SIGKILL, power loss and kernel failure cannot run normal cleanup. The lock coordinates cooperating launchers on the same runtime inode. The descriptor closes on exec in Sway, so supervisor death releases the lock independently of Sway's exit. Console checks can miss a surviving compositor. Follow the [manual recovery procedure](../README.md#shutdown-and-recovery) before retrying. The launcher never scavenges old configurations or sockets.

## T09 standalone terminals

The [production configuration](../crates/desktop-session/src/start/sway.conf) extends the experiment's controls. The historical experiment stays unchanged. Binding events alone do not supply the Wayland display chosen inside Sway. Instead each non-repeating launch binding runs the same literal `/usr/bin/printenv WAYLAND_DISPLAY` via [Sway exec](https://github.com/swaywm/sway/blob/1.9/sway/commands/exec_always.c). A private Unix datagram pair on compositor stdout carries the display name. This short-lived helper exits immediately. No named endpoint or client discovery scan is required.

After readiness, the supervisor checks the display peer, switches Sway from `default` to `work` before the first launch and spawns standalone Foot with the verified connection. Up to 32 direct children can be tracked. A failed launch permits retry. The last close restores `default`. These fixed mode commands require successful replies from the verified Sway IPC peer within 250 ms each. The `work` exit chords select `confirm` and warn in Foot title bars. Escape cancels and another exit chord invokes Sway's own exit. Empty-session exit remains direct. Keyboard confirmation stays inside Sway.

On interruption the supervisor stops accepting requests and sends TERM to its Foot children before stopping Sway. On compositor exit it reaps or stops remaining terminals. All windows share 450 ms for graceful exit and 450 ms for reaping after targeted escalation. Forced closure or incomplete cleanup fails the session. Every direct child uses the parent-death safeguard. Shell jobs can hang up or detach and are outside the direct-child guarantee. No name or group sweeps are performed.

## Development tooling

`tools/workspace-benchmark` is a separate, manually invoked development executable. It reads Linux counters during a bounded window, writes local evidence and exits. Neither package depends on the other. The production CLI never starts the observer.

## Approved direction for later tasks

T08 received conditional acceptance. [Exceptional recovery and T09 native validation](DEVELOPMENT.md#t08-shutdown-and-recovery) remain open. Future clients must start only after compositor readiness and remain within the controller's ownership boundary.

Sway handles input, focus and windows. Foot is the first supported terminal. A future native Rust session information window will also be a client. Keep graphics and rendering dependencies isolated from informational operations. Release qualification still requires physical evidence.

The GUI will present session state and keyboard-accessible controls. A possible later TUI may offer keyboard selection over shared operations without graphics. Neither interface may own independent host services. Work launched inside a session terminal can end with it. Existing server workloads and access through other consoles or SSH must survive session failure.

See [specification §§4–8 and 21](PROJECT_MASTER_SPECIFICATION.md) for lifecycle, interface boundaries and exclusions.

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

## T10 Workspace Home

`desktop-session` remains the default workspace member. Its standard-library library target defines the two-byte datagrams used by the supervisor and the separate `workspace-home` binary. Only the latter builds the graphical crates. No help, version, check or inactive path opens a display.

After T06 preflight the supervisor checks the [installed or development executable](SECURITY.md#t10-home-boundary) and takes the existing reservation. After verified Sway readiness it asks that peer to run T09's fixed printenv helper once. The first valid numbered display is verified against the owned Sway child. Home inherits that connected stream and a private control endpoint. The original ten-second deadline includes startup of both processes. Home acknowledges readiness after XDG configure, a shared-memory commit and the first frame callback. The supervisor checks child liveness and acknowledges the active session. A frame callback alone cannot establish physical visibility.

The foreground supervisor blocks on signalfd, Sway requests and Home together. Home actions reuse the same bounded standalone Foot launch, child tracking and exit protection as keyboard requests. Sway selects workspace 2 before launch. Returning to workspace 1 restores the compact floating window with app ID `org.eqooid.WorkspaceHome`. The floating rule only matches that ID. A failed launch or last terminal close requests a return to Home. Super+H and Super+T switch manually. This arrangement assumes the project's single-seat, single-output Sway configuration.

Home's close and exit actions ask the supervisor to check its live terminal list. With children present it requests a separate confirmation. The safe choice is focused and covers the original click position. The two Sway exit chords still function independently in their original modes. On voluntary Home exit, interruption or failure the supervisor sends shutdown before stopping terminals and Sway. It allows Home 200 ms per stage before targeted TERM, KILL and final reap. Escalation is reported. When Home exits first during compositor teardown the controller allows up to 300 ms for Sway's own exit status. A surviving compositor with a failed client triggers cleanup and failure. No watchdog polls during active use.

The client dispatches XKB keyboard events, pointer frames, output scale, XDG configure and supervisor replies in one blocking event loop. It paints only on changes, coalesces updates behind one frame callback and waits for release when both shared-memory buffers are busy. The renderer and hit testing share logical geometry. See [performance](PERFORMANCE.md#t10-workspace-home) and [security](SECURITY.md#t10-home-boundary).

## T13 Desktop Shell Foundation

T13 implements [FR-13](PROJECT_MASTER_SPECIFICATION.md#fr-13--supervised-shell) for incremental development. The foreground supervisor keeps the T07–T10 checks, reservation, Sway configuration, Home handshake and ten-second session deadline. “Desktop session ready” still describes Sway and Home. After sending Home its Active reply, the supervisor attempts one optional `workspace-shell` launch. It reuses the validated display name and verifies a **new** connection to the same unreaped Sway child. Both clients share the [launch and retirement code](../crates/desktop-session/src/start/client.rs).

The [shell supervisor](../crates/desktop-session/src/start/shell.rs) starts a separate two-second deadline immediately before spawn. Its control descriptor joins the existing signal, request and Home wait. Home actions and Foot requests remain available during startup. The first frame callback on any live surface permits one Ready message. The supervisor checks the deadline and child status and replies Active. The wait then has no timer. A frame callback establishes protocol progress only.

The [client](../crates/workspace-shell/src/main.rs) binds the compositor, shared memory, outputs and zwlr_layer_shell_v1. Each new output gets a bottom-layer surface up to eight concurrent surfaces. An empty input region, no keyboard interactivity and zero exclusive zone leave input and window geometry alone. The initial commit has no buffer. SCTK acknowledges each configure serial before dispatch. After the first configure, the client attaches a transparent 1×1 ARGB8888 buffer, damages that pixel and requests one frame callback. Each attachment has an independent buffer object backed by the same immutable slot. SCTK destroys the object on release. Suggested dimensions never control allocation. Scale, transform and repeated configure events require no new pixels.

One thread dispatches queued events before blocking on Wayland and the private channel. Output removal or layer closure retires that role before the surface. With no surfaces the client waits for new outputs. It never recreates a closed layer on a timer. Missing initial output or callback expires the startup deadline.

An unavailable executable, unverified display, missing protocol, early exit, timeout or unexpected command produces an immediate diagnostic. After activation, Sway may disconnect either client before its own exit is observable. Home and Shell share one 300 ms grace period for Sway to exit. The supervisor checks signals and Sway status first. If Sway remains active and only Shell has exited, the supervisor reports the loss, retires the optional child and keeps Home, terminals and independent Sway exit bindings. There is no restart. Loss of required Home or Sway follows T10 recovery. An inability to confirm child ownership or reaping requires controlled cleanup.

On exit the supervisor stops accepting requests and sends Shutdown to the shell, including during startup. The client drops its surfaces and pool, flushes teardown requests and closes descriptors on return. Connection loss also releases local resources. A child blocked in registry discovery may need escalation. Each graphical child gets 200 ms for graceful shutdown, then 200 ms after targeted TERM and 200 ms after targeted KILL. Only an unreaped direct child can be signalled. Escalation during fallback is retained as a cleanup error for session exit. Final cleanup also covers Home, Foot, Sway, private files and reservation as before.

## T14 Desktop Background

T14 replaces the T13 transparent pixel in the same optional process. The [shell](../crates/workspace-shell/src/main.rs) creates one Background role per output (up to eight), anchored on all four edges with zero requested width and height. Exclusive zone −1 extends behind future reserved areas without reserving any space. The empty input region and default keyboard interactivity of None keep pointer and focus with other surfaces. Home remains required. Foot, Sway bindings and session ownership are unchanged.

After the initial empty commit, SCTK acknowledges every configure. The latest positive logical dimensions and integer scale determine the physical XRGB8888 size. A new configuration or scale that changes that tuple triggers a render. The compositor handles rotation and fractional resampling. One initial frame callback per surface establishes progress. Output removal and layer closure retire the role and surface. Shutdown uses the T13 control path.

The [renderer](../crates/workspace-shell/src/wallpaper.rs) decodes once per batch of changed outputs. It samples pixel centers with nearest neighbour directly into shared memory and releases temporary RGB data before sleeping. A later resize or hotplug may require a fresh decode. Duplicate configurations, callbacks and releases alone never redraw. There is no file monitor, animation, helper process or idle timer.

Use one centered scale and round the raster bounds. Fill when at least 90% of each source dimension remains visible, limiting the crop to about 5% per edge. Otherwise fit the full image and fill margins with Background `#171B20`. The threshold keeps the cat, sun and tall tower visible on 16:10 and preserves the water on ultrawide displays. Nearest neighbour preserves the source palette. At noninteger ratios individual pixel runs can differ by one pixel.

Each commit uses a fresh immutable slot. The shell drops its local mapping immediately and SCTK defers buffer destruction until release. At most two outstanding slots per surface and sixteen overall include pending releases after hot removal. If both are busy, only the latest requested size waits. Unsupported output sizes leave the previous commit in place or wait for a valid first configure under the existing startup deadline. See [limits](SECURITY.md#t14-wallpaper) and [memory observations](PERFORMANCE.md#t14-desktop-background).

## T15 Top Panel and Taskbar

Home still starts first. After the existing wallpaper handshake the optional shell creates one Top role on the first live background output. Top, left and right anchors, width zero, height 32 and exclusive zone 32 request a full-width strip in logical coordinates. The background keeps zone -1. Only a configured role attaches pixels. Integer buffer scale applies once. The compositor resamples fractional scales. A panel configure, scale change or interaction never dirties the background. Dropping the role releases the reservation on close, unplug or shutdown. After removal the panel can follow a remaining or newly announced output. The design targets one seat and one display.

The shell dispatches Wayland, supervisor messages and nonblocking Sway IPC on the same thread. It subscribes before requesting GET_TREE. One tree supplies workspace membership and focus together, including floating Home and nested containers. Ignore the hidden scratch output. Workspace, window, mode and output events invalidate the snapshot. Bindings carry the navigation request. Shutdown and protocol errors retire the connection. Bursts coalesce behind one outstanding request. An event during a snapshot causes another query. Equal models leave the pixels alone.

The left strip displays real workspaces. The center lists current-workspace views, with the app and title together and a container ID when several views share the strip. Empty workspaces have no task labels. Labels use measured advances and ellipses. When space is scarce, cycle each region independently with the trailing chevron. Keyboard focus reveals the relevant page automatically. At very small widths the app label takes priority over the title. The launcher insertion point precedes workspaces and the status region starts at the trailing edge. Both have zero width. No clock, menu, widget or dock is present.

Pointer hit testing uses the last painted logical rectangles. Activation requires matching press and release. The keyboard defaults to None. Super+F6 in default and work modes emits a fixed Sway binding event via nop. Only a mapped panel with a keyboard and a snapshot can request temporary exclusive focus. Left and Right or Tab traverse targets, Enter or Space selects, Escape or a second Super+F6 cancels. The shell waits for keyboard leave before validating the selected window. Confirmation mode retains its own Escape and independent exits. Existing Home, terminal, adjacent focus and exit bindings retain their meanings.

## T16 Application Launcher

The [launcher](APPLICATION_LAUNCHER.md) takes the T15 insertion point before workspaces. One temporary Overlay surface shares the panel output, event loop, fonts and keyboard focus. The optional client indexes Desktop Entries only on open. The supervisor independently resolves a selection, verifies the display and arms exit confirmation before spawning an external child. A launch can outlive the shell. Home remains required at startup. The CLI boot and informational commands do no application discovery.

## Development tooling

`tools/workspace-benchmark` is a separate, manually invoked development executable. It reads Linux counters during a bounded window, writes local evidence and exits. Neither package depends on the other. The production CLI never starts the observer.

## Approved direction for later tasks

T08 received conditional acceptance. [Exceptional recovery](DEVELOPMENT.md#t08-shutdown-and-recovery) remains open. Two physical sessions verified normal startup and cleanup for [conditionally accepted T10](DEVELOPMENT.md#t10-workspace-home). Future clients must start only after compositor readiness and remain within the controller's ownership boundary. Work launched inside a session terminal can end with it. Existing server workloads and access through other consoles or SSH must survive session failure.

See [specification §§4–8 and 21](PROJECT_MASTER_SPECIFICATION.md) for lifecycle, interface boundaries and exclusions.

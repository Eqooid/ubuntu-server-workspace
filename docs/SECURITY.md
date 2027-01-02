# Security boundaries

## Current CLI

Run as an ordinary user. The executable requests no elevation and performs no system configuration, logging or telemetry. It opens no network connections or listeners. Help, version and argument errors launch no children.

Only the documented help and version flags and the commands `check` and `start` are accepted. Invalid OS strings are rejected before lossy conversion for display. Diagnostics escape controls, quotes and non-ASCII characters to prevent terminal instructions or forged lines. The first rejected argument appears on stderr. Keep secrets out of arguments and never record credentials or complete environments in logs.

The [readiness check](ARCHITECTURE.md#t06-read-only-checks) uses fixed paths under `/usr/bin` for `loginctl`, `udevadm` and GNU `test`. Each query runs through GNU `timeout` with a two-second deadline and one second of termination grace. Arguments are passed directly with a cleared environment, C locale, closed input and discarded helper errors. Reads are limited to 64 KiB per source. Device queries accept up to 256 matching nodes per directory and the session scan covers up to 512 processes. Unavailable required evidence blocks success.

The check reports fixed diagnostic text. It opens no device streams, graphical sockets or runtime directory entries. It never runs Sway, changes permissions, cleans up files or reserves a session. Startup validates again because system state can change.

## Manual startup

The [foreground controller](ARCHITECTURE.md#t07-foreground-session) trusts the Ubuntu system directories and the logged-in account. It opens the standard runtime directory with directory-only and no-follow flags, then verifies ownership and mode 0700 on the descriptor before locking. An alternate runtime path cannot select a different lock. Advisory locking cannot constrain arbitrary programs running as the same user.

The launcher checks for a root-owned regular Sway executable without set-ID bits or group/other write access. It passes structured arguments and clears the environment. It supplies a fixed PATH and locale, the verified seat and runtime path, HOME when available and a new private SWAYSOCK path. Inherited display, socket, loader, backend, renderer and driver overrides are discarded. The launcher reports the failing stage and distinguishes nonzero exits from signal deaths. Sway stderr goes to the null device. The private request channel receives stdout in bounded datagrams and discards unrelated output without displaying or logging it.

The launcher exclusively creates `desktop-session-<supervisor-pid>-<random>/config` under the locked runtime directory. The suffix avoids stale names after PID reuse. Creation and removal use open parent directories through procfs. Before unlinking, the controller checks device and inode against the open runtime directory, private directory and configuration. An absent name counts as removed only when the original descriptor shows zero links. Replacements and unexpected contents fail cleanup. The final name check and unlink are separate operations, so the logged-in account must remain trusted against concurrent tampering.

Only an empty private directory may be removed. Sway manages its own [IPC path](https://github.com/swaywm/sway/blob/1.9/sway/ipc-server.c#L79-L116). The controller never unlinks IPC or Wayland sockets, searches by process name to terminate a session or reuses a stale directory.

Unsafe Rust is denied except in `src/start/linux.rs`. The Linux wrapper covers nonblocking Unix connect, [SO_PEERCRED](https://man7.org/linux/man-pages/man7/unix.7.html), signal handling and [parent-death containment](ARCHITECTURE.md#t08-shutdown-and-recovery). It owns its socket descriptor and verifies credentials before sending data. The IPC probe rejects symlinks and oversized replies and shares one deadline across connection attempts and reads.

The supervisor restores default dispositions for the four tracked signals, including SIGCHLD to prevent inherited auto-reaping. The child unblocks those signals before exec. Only the supervisor waits for its direct child. A positive unreaped PID remains reserved until reaped. A wait error prevents signalling when ownership cannot be established. No PID file, process group, new session leader or resident helper is needed.

### T09 terminal boundary

Sway's shell evaluates one fixed printenv command. No paths, environment contents or user arguments are interpolated. Only a single numbered Wayland basename from the private channel is accepted. The supervisor verifies the socket type, owner and kernel peer against the unreaped Sway child before passing the connected descriptor via `WAYLAND_SOCKET`. Only that descriptor is made inheritable for the client. Display and IPC names are supplied to the new shell for its own clients.

Each request checks `/usr/bin/foot` for a root-owned regular executable without set-ID bits or group/other write access. The supervisor passes a private, exclusively created mode-0600 `foot.ini` as one argument after `--config`. It checks the open file identity and contents before reuse. Both configurations share the original directory safeguards. Foot receives the login home, user names when available, fixed PATH and locale and session-specific display variables. Foot selects the account shell. Its interactive startup files and commands run with the user's permissions. The controller receives no terminal input or shell output. Independently started programs remain outside supervisor ownership.

### T10 Home boundary

On Linux the supervisor uses its actual executable path. Installed `/usr/bin/desktop-session` selects only `/usr/lib/ubuntu-server-workspace/workspace-home`. Its private directory and client require root ownership. Other absolute `desktop-session` paths use only the sibling client and also permit the logged-in owner. Neither PATH, the working directory nor a fallback search selects Home.

The launcher rejects symlinks and group/other write access on the client and its immediate directory. The client must be a regular executable without set-ID bits. The metadata check and exec are separate. Use trusted ancestors and keep the development pair outside shared writable directories. The private configuration, reservation, SSH rejection, child identity and parent-death rules above still apply.

Only the locale is set in Home's cleared environment. Standard input carries an unnamed connected Unix datagram socket. Standard output carries the verified Wayland connection. Neither descriptor is a shell or a terminal. Home validates connected endpoints, makes no display lookup, executes no children and receives no Sway IPC path. The helper for discovering the display is the same literal printenv invocation as in T09. The supervisor uses fixed mode and workspace commands. No UI string becomes a command.

Each direction numbers its ordered datagrams modulo 256 and accepts exactly two bytes, a sequence and an enumerated operation. A third receive byte detects oversize. A wrong sequence, unknown operation or unexpected state fails the exchange. Sequence checks detect duplication. Access control comes from private descriptor inheritance and the trusted account. Only the supervisor decides whether a terminal is live and whether confirmation is outstanding. A wedged client cannot disable independent Sway exit shortcuts. A malicious process already running as the same account is outside this boundary.

Host display reads the kernel hostname once and accepts up to 64 printable non-space ASCII bytes. Other values show as unavailable. Nothing transmits the hostname. Treat optional local previews as machine-specific. Font parsing is confined to fixed system paths and limited file sizes. No remote fonts, clipboard, public listener, runtime network or telemetry are involved. See the [resolved dependency review](DEPENDENCY_REVIEW.md#t10-workspace-home).

### T13 shell boundary

The T10 selection rules also cover the fixed name `workspace-shell`. The installed path would be `/usr/lib/ubuntu-server-workspace/workspace-shell`. The preview package remains unchanged. Development selection uses only a sibling of the running supervisor. An absent or untrusted shell leaves Home available. Protect all ancestors and keep matching builds together. The same-user check-to-exec limitation still applies.

The optional child inherits a second independently peer-verified Wayland stream on stdout and its own unnamed datagram endpoint on stdin. It makes no environment-based display lookup, opens no listener and receives no Sway IPC path. The only accepted client message is one Ready during startup. Replies are Active once and Shutdown at any stage. Home operations on this channel trigger fallback. Exit code 3 identifies a missing Layer Shell protocol. The supervisor discards client stderr and reports fixed messages. Output names, display paths and protocol text never become commands. The shell selects no input devices and starts no processes.

### T14 wallpaper

The only new startup status is ReadyGraphite, accepted instead of Ready once under the same deadline. It triggers one fixed supervisor diagnostic and the same Active reply. No error strings or paths cross the channel. If a later resize encounters an invalid asset after readiness, the shell silently falls back for that and subsequent draws. Restart the session after restoring the trusted asset.

Resolve the fixed filename relative to the running executable. Standard Cargo `target/debug` and `target/release` builds use the project asset tree. Other development directories use `assets/wallpapers/` beside the binaries. The private installed shell path selects only `/usr/share/ubuntu-server-workspace/wallpapers/` for future packaging. Never consult the current directory, environment, network or another installation. Protect the entire development tree including its ancestors. The asset directories and file must belong to root or the development executable owner, with no group or other write bits. Installed assets require root ownership. Reject directory links, open the file nonblocking without following its final symlink and check the opened regular file. As with development binaries this assumes trusted ancestors and no hostile same-user replacement.

Accept 1 byte through 4 MiB of input, cap decoder allocations separately at 4 MiB and check dimensions before reserving RGB storage. Only static, opaque, non-interlaced RGB8 up to 4096 per axis and 4,194,304 pixels is supported. Check CRCs, Adler-32 and completion through IEND. Ignore text and ICC profiles. Missing, unreadable, untrusted, corrupt or unsupported files yield solid `#171B20` without retries. A checked output buffer is limited to 8192 per axis and 40 MiB. A shared-memory creation failure follows the optional shell failure path to Home.

### T15 panel boundary

T15 extends the T13 environment only for the optional shell. The supervisor supplies its private absolute IPC path as WORKSPACE_SWAY_SOCKET. The shell checks socket type and owner, connects nonblocking and compares PID, UID and GID from SO_PEERCRED with the supervisor-verified Wayland stream before writing anything. No ambient SWAYSOCK lookup, listener, helper, logging of labels or process ownership inference. The trusted account and parent directory assumptions still apply.

Require the native i3-ipc header, expected reply or subscribed event kind and 1 byte through 2 MiB of JSON. Use the parser's recursion limit and cap tree descent at 32, workspaces at 256 and container traversal at 4096 tracked IDs. Reject duplicate, nonpositive or out-of-range IDs. Replace control and directional formatting characters. Bound workspace names, application identifiers and titles to 48, 64 and 256 Unicode scalar values before adding ellipses. Render as plain text only. The shared font cache covers printable ASCII and substitutes a question mark for other glyphs.

Recheck a selection in a fresh tree. Only a canonical decimal workspace number or an exact positive con_id enters a fixed focus operation. Occupied named workspaces use a view ID. Empty nonnumeric workspaces cannot be selected by name. A close between verification and command execution can still cause a command to fail. Never replay it. No command can close a window or terminate an application.

Limit dispatch to 32 messages per turn. A partial frame or outstanding reply has a two-second deadline. On errors clear the model, hit map, pending selection and keyboard focus. Allow one reconnect per shell lifetime with the same peer checks, new subscription and fresh snapshot. Otherwise show unavailable information. Missing fonts, unsupported geometry (below 160 logical pixels wide, above 8192 physical pixels wide or outside integer scales 1 through 4) or a failed panel buffer disable the panel while leaving the wallpaper available. Shell loss keeps the T13 fallback. No independent restart loop.

### T16 launcher boundary

After the readiness handshake only the shell channel accepts a ten-byte launch datagram. It carries a sequence number, a Home, Foot or external tag and a little-endian 64-bit selector. Built-ins require a zero payload. Check framing, direction, sequence and active state before dispatch. Shell text, commands and paths never cross this boundary. Malformed requests retire the optional client. A single selection can be in flight from the UI.

The external selector uses Rust's DefaultHasher over the winning path, entry contents, resolved program, arguments and localized name. It detects stale selections across the matching builds. It provides no authentication. The supervisor repeats the [entire discovery policy](APPLICATION_LAUNCHER.md#entry-policy) and takes the command exclusively from a fresh eligible entry. A compromised client can request eligible actions. Treat installation of a desktop file as granting a launch choice to the user. Trust the local account, data roots, executable directories and their ancestors. Protect them against replacement. This does not sandbox application behavior or defend against a malicious account, hash collision or same-user replacement between checks and exec.

The ordinary-user supervisor verifies a new Wayland connection and passes its descriptor. It clears the environment, supplies a fixed PATH, runtime, Wayland session and display, home and selected XDG and locale values. No inherited display, bus address, control endpoint or Sway IPC variable. Standard streams go to null. The Linux wrapper builds bounded C strings before fork, restores signal behavior, arms the existing parent-death safeguard and calls execve directly. Invalid formats return errors without an implicit shell fallback. An explicit interpreter in a supported executable script still runs that script. Diagnostics omit entry text, search terms, arguments and child output.

Home focus uses a fixed app ID criterion. Window identity only guides focus. Cleanup uses unreaped Child handles. See the [Sway criteria reference](https://man.archlinux.org/man/sway.5.en#CRITERIA) for the all-windows title warning. The supervisor never signals a window ID, detached program or process group. Independent shortcuts and Home require confirmation after an external launch even if the direct process exits. The existing shutdown grace period and Home fallback apply on shell loss.

## Controls required for later tasks

- Reject privileged graphical startup. Preserve device permissions. Launch fixed executables with structured arguments and avoid arbitrary shell evaluation.
- Verify ownership and permissions of private per-user runtime directories. Create files safely, reject unsafe links and never reuse foreign state.
- Track process identities and owned files. Limit cleanup to the current invocation. Never terminate by name or disrupt independent workloads.
- Require confirmation of the specific target, impact and operation before destructive work. Separate approved privileged preparation, narrow elevation, execution and verification. Avoid permanent root processes.
- For future opt-in SSH operations, verify host identity, require deliberate first trust and stop on key changes. Keep credentials in existing OS or SSH facilities. Never silently fall back to the local host.

These future controls follow [specification §§10 and 14](PROJECT_MASTER_SPECIFICATION.md).

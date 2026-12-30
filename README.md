# Ubuntu Server Workspace

[Eqooid/ubuntu-server-workspace](https://github.com/Eqooid/ubuntu-server-workspace) develops a lightweight desktop for x86_64 Ubuntu Server 24.04 LTS. The server boots to a shell and independent workloads continue without a desktop.

**T10 · 0.1.0-dev** adds Workspace Home, a native Rust Wayland window. The owner reports that [T09 terminal validation](docs/DEVELOPMENT.md#t09-terminal-validation) passed. The owner [conditionally accepted T10](docs/DEVELOPMENT.md#t10-workspace-home) after two successful physical sessions. Visual review, additional scaling checks, independent interaction checks and formal performance qualification remain open. T08 and NV01 conditions remain open. This development build has no production or hardware certification. Licensing remains undecided.

The planned v0.1.0 release adds manual startup from a local console, an existing Wayland compositor, terminal access, one native Rust window and clean return to the shell.

## Build and run

Use stable Rust with edition 2024 support, Cargo, a native linker and development libraries. Building Home also requires `pkg-config` and `libxkbcommon-dev`. The default `cargo build --release --locked` still builds just the CLI. Build both production executables together and keep them side by side in a trusted directory. See [development](docs/DEVELOPMENT.md) for prerequisites.

```sh
cargo build --workspace --locked
cargo build --workspace --release --locked
cargo build --release --locked -p desktop-session -p workspace-home
./target/release/desktop-session
./target/release/desktop-session --version
./target/release/desktop-session check
```

No arguments, `-h` or `--help` display help. Use `-V` or `--version` for the package version.

## Runtime readiness

Run `desktop-session check` in the foreground as an ordinary user on the active local virtual terminal (VT). You can run diagnostics over SSH, but a remote session cannot qualify, even with graphics device permissions.

| Exit | Meaning |
|---|---|
| 0 | Help, version, successful check or orderly desktop exit. Status goes to stdout. |
| 1 | Unsupported platform, failed or uncertain prerequisite, duplicate session, startup, output or cleanup failure, interruption or abnormal exit. Diagnostics go to stderr. |
| 2 | Unknown or extra argument. A usage diagnostic goes to stderr. |

The report stays on one stream. `[PASS]` and `[WARN]` allow success. `[FAIL]` and `[UNKNOWN]` block readiness. Follow the indicated next step and rerun the check. No installation, repair or graphical startup occurs.

The check requires x86_64 Ubuntu 24.04, matching non-root IDs, an active local logind text session on the foreground VT, a graphical seat without a detected conflict, a private accessible `XDG_RUNTIME_DIR`, a primary DRM device on that seat and executable `/usr/bin/sway`. Confirmed disconnection of all known outputs blocks readiness. Missing connector information or a missing render node produces a warning.

The active seat also needs at least one keyboard, mouse, touchpad, touchscreen or trackball identified by udev. Generic key events, power and sleep buttons, and lid switches alone are insufficient. If only pointer or touch input is confirmed, the check warns because the experimental exit shortcuts need a keyboard. Logind can mediate access without direct input permissions.

A pass is a snapshot. Renderer, modesetting, input operation and compositor startup remain unverified. See [inspection details](docs/ARCHITECTURE.md) and [native verification](docs/DEVELOPMENT.md#native-verification).

## Manual desktop startup

From an active local text VT on a prepared Ubuntu Server host, run `desktop-session start` as an ordinary user. The command performs its own checks. It also requires the login's private `/run/user/<uid>` runtime directory and a detected keyboard. SSH indicators block startup. Keep the command in the foreground.

Expect Workspace Home with the local hostname, Sway connection, shortcuts and two actions. The launcher verifies Sway and waits for Home's first frame callback. A second start cannot take over the reservation. Home requires `libxkbcommon0` and local fonts such as `fonts-dejavu-core`. The read-only `check` command retains its T06 checks. Only `start` checks the sibling executable. Do not run Home directly.

Use **Tab** or **Shift+Tab** to move focus and **Enter** or **Space** to activate. Click a button or drag away to cancel. **Exit Desktop** and window close request the same controlled shutdown. With terminals open, Home focuses **Cancel** first. Press **Esc** to cancel or select **Exit Desktop** again to confirm. A second window close cannot confirm.

### Using Foot

Terminal access requires the Ubuntu `foot` package at `/usr/bin/foot`. Review the [proposed package transaction](docs/DEPENDENCY_REVIEW.md#t09-foot-on-the-physical-host) before separately authorized installation. No server mode or additional font is required.

| Action | Control |
|---|---|
| Show Workspace Home | **Super+H** |
| Return to open terminals | **Super+T** |
| Open from Home | **Open Terminal** |
| Open a new terminal | **Super+Enter** or **Ctrl+Alt+T** |
| Open another while working | Either shortcut or **Ctrl+Shift+N** |
| Focus the adjacent tile | **Super+Left** or **Super+Right** |
| Close one shell | Type `exit` or use **Ctrl+D** at an empty shell prompt |
| Exit the desktop | **Super+Shift+E** or **Ctrl+Alt+Shift+Q** |
| With terminals open | Repeat the exit shortcut to confirm or press **Esc** to cancel |

Each request opens a separate interactive shell in your home directory. Home floats on workspace 1. Terminals tile on workspace 2. Closing the last terminal returns to Home. If opening fails, check Home's feedback and the launcher's stderr on the original VT, which may be hidden until exit. Check the package and permissions, then retry the shortcut. The launcher never installs packages or restarts a failed terminal automatically.

**Save work before leaving.** Confirmed exit, interruption or a compositor crash can close every session terminal and hang up its shell and jobs. Keep independent server workloads outside these terminals.

The embedded [Sway configuration](crates/desktop-session/src/start/sway.conf) and [Foot configuration](crates/desktop-session/src/start/foot.ini) use private runtime copies. Startup leaves persistent user and system configuration alone.

## Shutdown and recovery

The launcher reaps Home, its terminals and Sway and removes private configurations before reporting success. If Home fails unexpectedly, the supervisor ends the session and reports the failure on the original VT. Check the sibling build, permissions, local fonts, libraries and display size before retrying. There is no restart loop. Home gets 200 ms each for normal exit, TERM and forced shutdown. SIGINT, SIGTERM or a terminal hangup (SIGHUP) interrupts the launcher and returns 1 even if Sway then exits cleanly. Owned terminals share a 450 ms grace period and another 450 ms after forced termination. Sway retains its separate one-second grace and one-second escalation deadlines.

If the display or keyboard stops responding, use an alternate text VT or existing SSH access. Check the original shell, VT, account, process start times, parent relationship and exact executable and configuration arguments. Prefer the exit shortcut if Sway still responds. Only with authorization and a uniquely identified live supervisor, request SIGTERM for that single supervisor. If it died and Sway survived, independently verify the orphan against the original session before requesting authorized termination of that one process. Stop if ownership is uncertain.

A killed supervisor cannot run cleanup. Check for surviving processes, device holders and leftover files immediately and again after 60 seconds. Leave unknown files, sockets and locks alone. A fresh start uses a new private directory and requires no stale-file deletion. Retry from the original local VT only after confirming the old session is gone and `desktop-session check` succeeds. See [ownership and recovery limits](docs/ARCHITECTURE.md#t08-shutdown-and-recovery).

## Environment audit

Run `bash scripts/audit-environment.sh` as an ordinary Linux user. The standalone T02 audit reports visible hardware, console, session and recovery information without starting graphics. Follow the [two-pass audit guide](docs/ENVIRONMENT_AUDIT.md) to compare SSH with the VirtualBox console.

## Development benchmark

Run `./scripts/benchmark.sh --quick` on Linux for a 15-second system sample. The independent T03 utility records development measurements before graphical provisioning. See [benchmarking](docs/BENCHMARKING.md) for prerequisites, coverage and interpretation.

## Local checks

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --locked
```

## Repository guide

The default workspace member is [crates/desktop-session](crates/desktop-session). Its `src/` holds the entry point, parser and unit tests. Its `tests/` runs the compiled CLI.

- [Approved master specification](docs/PROJECT_MASTER_SPECIFICATION.md)
- [Architecture and future boundaries](docs/ARCHITECTURE.md)
- [Graphical dependency review](docs/DEPENDENCY_REVIEW.md)
- [Standalone Sway experiment and conditional NV01 acceptance on physical hardware](docs/SWAY_EXPERIMENT.md)
- [Development workflow](docs/DEVELOPMENT.md)
- [Performance budgets and T01 measurements](docs/PERFORMANCE.md)
- [Security boundaries](docs/SECURITY.md)
- [Agent instructions](AGENTS.md)

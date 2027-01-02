# Ubuntu Server Workspace

[Eqooid/ubuntu-server-workspace](https://github.com/Eqooid/ubuntu-server-workspace) develops a lightweight desktop for x86_64 Ubuntu Server 24.04 LTS. The server boots to a shell and independent workloads continue without a desktop.

**0.1.0 — Developer Preview.** The owner conditionally accepted the installed preview for private local use. Public release remains on hold. See the [release review](docs/RELEASE.md) and [changelog](CHANGELOG.md).

**0.2.0 development — Desktop Shell Experience.** [Master specification v1.1](docs/PROJECT_MASTER_SPECIFICATION.md) defines the [shell requirements](docs/PROJECT_MASTER_SPECIFICATION.md#24-desktop-shell-experience) and [T13–T22 roadmap](docs/PROJECT_MASTER_SPECIFICATION.md#202-planned-milestones-for-020). The optional [T14 background](docs/ARCHITECTURE.md#t14-desktop-background) displays Pixel Horizon — Steel Blue Edition offline, with a solid graphite fallback. Home still opens automatically. Each later milestone needs separate approval. The installation instructions cover 0.1.0.

## Quick start

Follow the [installation and removal guide](docs/INSTALLATION.md) to obtain and verify the owner-provided files. Review APT's proposal before accepting. No source checkout or compiler is required.

```sh
sudo apt install --no-install-recommends ./ubuntu-server-workspace_0.1.0_amd64.deb
```

From the active physical text console as an ordinary user, run the check first. Start only if it succeeds.

```sh
desktop-session check
desktop-session start
```

Use **Super+Enter** for a terminal and **Super+H** for Home. Save work before **Super+Shift+E** to exit. Confirm if terminals are open.

## Developer builds

The [package build procedure](docs/RELEASE.md#build-and-inspect) covers the preview pair. For source development see [prerequisites](docs/DEVELOPMENT.md). The default `cargo build --release --locked` builds just the CLI. Keep the three matching binaries and the `assets/wallpapers/` tree together in a separate trusted directory. See [validation and fallback](docs/DEVELOPMENT.md#t14-desktop-background).

```sh
cargo build --workspace --locked
cargo build --workspace --release --locked
cargo build --release --locked -p desktop-session -p workspace-home -p workspace-shell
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

Expect Workspace Home with the local hostname, Sway connection, shortcuts and two actions. The launcher verifies Sway and waits for Home's first frame callback. A second start cannot take over the reservation. Only `start` checks the [Home executable](docs/SECURITY.md#t10-home-boundary). Do not run Home directly.

Use **Tab** or **Shift+Tab** to move focus and **Enter** or **Space** to activate. Click a button or drag away to cancel. **Exit Desktop** and window close request the same controlled shutdown. With terminals open, Home focuses **Cancel** first. Press **Esc** to cancel or select **Exit Desktop** again to confirm. A second window close cannot confirm.

### Using Foot

APT supplies `/usr/bin/foot`. See the [upstream package behavior](docs/DEPENDENCY_REVIEW.md#t09-foot-on-the-physical-host). The launcher uses standalone Foot.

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

**Development builds with the [T15 panel](docs/ARCHITECTURE.md#t15-top-panel-and-taskbar).** Click a workspace on the left or a window in the current workspace. The underline marks the active item. A small square marks an occupied workspace. Use `>` to page through a crowded region. **Super+F6** enters panel navigation. Use Left, Right or Tab, then Enter or Space to focus the selection. Escape cancels. If window information is unavailable, use the original shortcuts above.

**T16 development builds.** Click **Applications** or press **Super+F6**, move left to the grid and press **Enter**. Type to search, move with Up and Down and press Enter to open. Click a row to launch it. Escape returns keyboard control to Sway. Reopen to refresh installed applications. See [supported entries and limitations](docs/APPLICATION_LAUNCHER.md). The installed 0.1.0 preview has no panel or launcher.

**Save work before leaving.** Confirmed exit, interruption or a compositor crash can close applications and hang up terminal jobs. In T16, after launching an external application, exit requires confirmation for the rest of that session. Keep independent server workloads outside the desktop.

The embedded [Sway configuration](crates/desktop-session/src/start/sway.conf) and [Foot configuration](crates/desktop-session/src/start/foot.ini) use private runtime copies. Startup leaves persistent user and system configuration alone.

## Shutdown and recovery

The launcher reaps Home, its terminals and Sway and removes private configurations before reporting success. If Home fails unexpectedly, the supervisor ends the session and reports the failure on the original VT. Check the package or development pair, permissions, local fonts, libraries and display size before retrying. There is no restart loop. Home gets 200 ms each for normal exit, TERM and forced shutdown. SIGINT, SIGTERM or a terminal hangup (SIGHUP) interrupts the launcher and returns 1 even if Sway then exits cleanly. Owned terminals share a 450 ms grace period and another 450 ms after forced termination. Sway retains its separate one-second grace and one-second escalation deadlines.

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

- [Master specification v1.1](docs/PROJECT_MASTER_SPECIFICATION.md) and [Developer Preview closure](docs/PROJECT_MASTER_SPECIFICATION.md#201-developer-preview-closure)
- [Architecture and future boundaries](docs/ARCHITECTURE.md)
- [Graphical dependency review](docs/DEPENDENCY_REVIEW.md)
- [Standalone Sway experiment and conditional NV01 acceptance on physical hardware](docs/SWAY_EXPERIMENT.md)
- [Development workflow](docs/DEVELOPMENT.md)
- [Performance budgets and historical measurements](docs/PERFORMANCE.md)
- [Security boundaries](docs/SECURITY.md)
- [Agent instructions](AGENTS.md)

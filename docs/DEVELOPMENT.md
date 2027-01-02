# Local development

## Prerequisites

Use an ordinary account on x86_64 Ubuntu Server 24.04 LTS. For a native GNU build, provide a C linker driver such as GCC and the C development libraries (typically Ubuntu's build-essential package). Use current stable Rust with edition 2024 and `File::try_lock` support, Cargo, rustfmt and Clippy. The minimal rustup profile in `rust-toolchain.toml` selects these tools locally. A minimum compiler version has yet to be qualified.

Check availability before building. Provision missing tools separately with permission. Rustup may need network access to fetch missing toolchain components.

```sh
cc --version
rustc --version
cargo --version
cargo fmt --version
cargo clippy --version
```

The compiled CLI runs offline without Rust, a display, root, Docker or background services. The separate graphical member needs the [T10 build and runtime prerequisites](DEPENDENCY_REVIEW.md#t10-workspace-home).

For the private Developer Preview, follow the [native Debian build and verification procedure](RELEASE.md#build-and-inspect). End users can use [APT installation](INSTALLATION.md) directly.

## Workflow and local verification

Read [the specification](PROJECT_MASTER_SPECIFICATION.md) and [agent instructions](../AGENTS.md). Confirm scope and expected behavior. The default build selects the application in `crates/desktop-session`. Use `--workspace` to include Workspace Home, Workspace Shell and the independent development tool in `tools/workspace-benchmark`. Run these commands from the virtual workspace root.

```sh
cargo build --release --locked
cargo build --release -p desktop-session --locked
cargo build --release --locked -p desktop-session -p workspace-home
cargo build --release -p workspace-benchmark --locked
cargo build --workspace --locked
./target/debug/desktop-session --help
cargo test --locked -p desktop-session --bin desktop-session
cargo test --locked -p desktop-session --test cli
cargo fmt --all
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo build --workspace --release --locked
env -u DISPLAY -u WAYLAND_DISPLAY -u XDG_SESSION_TYPE -u XDG_RUNTIME_DIR ./target/release/desktop-session -V
cargo tree --workspace --locked
cargo metadata --locked --no-deps --format-version 1
bash -n scripts/benchmark.sh
./scripts/benchmark.sh --help
git status --short
git diff --check
```

Check both streams and exit codes against the [README](../README.md). Inspect untracked files separately. Record the environment, measurements, actual results and open checks. Explicit cross-target builds add the target triple under `target/`. Unix-only tests use raw OS bytes. WSL results cannot establish physical Ubuntu Server compatibility.

## T02 environment audit

Check syntax with `bash -n scripts/audit-environment.sh`. Run `bash scripts/audit-environment.sh` first through existing SSH access, then from a local virtual console in the same VM. Keep SSH open. Compare the terminal, seat, runtime directory and device access using the [audit procedure and findings template](ENVIRONMENT_AUDIT.md). Review findings privately before sharing. A completed report leaves graphical compatibility pending.

## T03 benchmark verification

Linux integration tests include real 15-second quick runs in isolated directories. For optimized verification, use `./scripts/benchmark.sh --quick` and inspect the printed report path. A group-writable checkout uses private user state as described in the [benchmark guide](BENCHMARKING.md). Keep generated evidence private and outside Git.

## Cross-platform shell scripts

Directly executable Bash scripts require a valid shebang, LF endings, no UTF-8 BOM and Git mode `100755`. Windows filesystem attributes alone cannot establish the executable bit stored in Git. From Windows, substitute the script path for `<script>` and verify the index after staging.

```sh
git add <script>
git update-index --chmod=+x <script>
git ls-files --stage <script>
git diff --cached --summary
```

On Linux verify the checkout and syntax. Run ShellCheck when installed.

```sh
git ls-files --stage <script>
test -x <script>
bash -n <script>
```

Test direct execution on Linux when available using a documented invocation with appropriate side effects, such as `./scripts/benchmark.sh --help`. Explicit Bash invocation alone cannot verify executable mode.

## Native verification

### T06 diagnostics after GitHub review

Use a separately authorized native Ubuntu Server 24.04 x86_64 checkout. Keep an existing SSH connection open. Use the same ordinary account and revision for both runs. Build with `cargo build --release --locked -p desktop-session`. Record the Git revision, toolchain, executable size and exit status. Keep sensitive machine details private.

1. From SSH, run `./target/release/desktop-session check` followed immediately by `echo "$?"`. Expect status 1 and a diagnostic on stderr, including when the same account holds DRM permissions through another login.
2. Sign in directly on a local text VT. Compare `tty`, `cat /sys/class/tty/tty0/active`, `loginctl show-session self` and `loginctl show-seat <seat>` using the seat reported for this login. Confirm the expected private runtime directory, DRM primary, display, input and installed Sway executable with the [audit guide](ENVIRONMENT_AUDIT.md).
3. Run the same check in the foreground. Expect status 0 and a report on stdout when required evidence is present. Repeat with `</dev/null` to verify independence from standard input. Review warnings and investigate failures without changing device permissions.
4. Run `env -u XDG_RUNTIME_DIR ./target/release/desktop-session check` and expect status 1. Run `./target/release/desktop-session check extra` and expect 2. Verify help and version still return 0. Confirm the original console, SSH and independent workloads remain available.

Do not launch graphics for this procedure. Actual renderer, KMS, input and compositor startup require separate verification.

### T07 manual startup after GitHub review and separate authorization

Automated Linux tests use private directories, ordinary child processes and a test executable that answers Sway IPC requests. They require no graphical hardware. The unsupported-platform CLI branch needs a non-Linux test run.

1. On the authorized Ubuntu host, rerun the workspace checks and the T06 procedure. Confirm a working keyboard, an alternate VT and an independent SSH recovery channel. Record the shell PID, active VT, current runtime entries and independent workloads privately.
2. From SSH, verify `desktop-session start` returns 1 without launching Sway. From the active local VT, use the absolute release executable path outside the checkout. Verify `start extra` returns 2 and `start` with an unset runtime directory returns 1.
3. Run `desktop-session start` in the foreground on the local VT. Expect an empty graphical output. From the recovery channel inspect the supervisor, its single Sway child and the private IPC path. Verify readiness output after returning to the shell if it was hidden by the VT transition. A second authorized start from another local VT must fail and leave the first session usable. An SSH rejection alone cannot establish lock behavior.
4. Use Super+Shift+E. Immediately check `echo "$?"` for 0, confirm the original shell and VT, then check for surviving owned processes, config, IPC and Wayland files immediately and after 60 seconds. Confirm SSH and independent workloads remain available. Repeat with Ctrl+Alt+Shift+Q and verify a new reservation succeeds.
5. If a session fails, preserve the diagnostics privately and inspect ownership before retrying. Never delete unknown sockets or kill processes by name. Leave fault injection, interruption and crash qualification to T08.

### T08 shutdown and recovery

The owner accepted T07 on physical Ubuntu hardware with 65 passing tests, zero third-party Rust dependencies, a 632,736-byte release executable and approximately 649 KiB supervisor idle PSS. Normal graphical startup, exit, original shell and terminal continuity, and immediate and delayed cleanup were verified. Preserve that result as a T07 reference. Compare binary sizes only for matching compiler, target and build settings.

Run `cargo test --locked -p desktop-session --bin desktop-session start::` for the Linux lifecycle cases. These headless tests use private directories, a simulated IPC peer, isolated supervisor processes and bounded waits. They exercise signals, forced shutdown, parent death, reservation reuse and unrelated resources without launching Sway. They cannot establish real console or graphics recovery.

On the Windows checkout under WSL2, stable Rust 1.101.0 with `rust-lld` and target `x86_64-unknown-linux-musl` produced a 757,928-byte T07 release executable at `2ed6d06` and a 774,856-byte T08 release executable (+16,928 bytes, 2.23%). All 67 workspace tests passed in that Linux environment.

**T08 conditionally accepted at `e12ad94`.** On physical Ubuntu all 67 tests passed and the release executable measured 649,832 bytes. Normal keyboard shutdown returned 0. The observer expired before exit, leaving shutdown latency and immediate cleanup unmeasured. Checks around +24 and +60 seconds found no residue. A second reservation succeeded. Controlled SIGTERM to the verified supervisor returned 1 in 75.77 ms with cleanup observed at +20 ms and +60 seconds. Original shell, keyboard, tty1, SSH and nine monitored services were preserved at the observed boundaries. Supervisor PSS was 633 and 724 KiB respectively. These snapshots do not qualify full performance or uninterrupted workload health. Other physical interruption, crash, timeout and escalation scenarios remain open.

After GitHub review and separate owner authorization on physical Ubuntu Server, repeat the T06 and T07 checks above. Record the toolchain, build settings, size, idle PSS, shutdown latency and comparison conditions. For each separately approved interruption or crash case, record the original session identities, triggering event, receipt of diagnostics, exit status, escalation if any and actual recovery steps. Include startup interruption, active interruption, unexpected compositor exit and supervisor loss. Never assume a surviving PID belongs to the trial.

Verify keyboard and VT recovery, original shell continuity, a fresh reservation, SSH access and independent workload health. Inspect processes, device holders, runtime directories, locks and sockets immediately and after 60 seconds. Record residuals and visibility limits. Follow [manual recovery guidance](../README.md#shutdown-and-recovery) if uncertain. Fault injection and real compositor termination require explicit authorization.

### T09 terminal validation

WSL2 verification with the same musl toolchain as T08 produced an 809,520-byte release executable (+34,664 bytes). All 72 tests passed. Simulated clients exercise the actual printenv request channel, mode commands, failed spawn and retry, independent close, reopen and cleanup. Windows-native compilation remains unverified.

**Owner-reported T09 native result at `244f5c6`.** All 72 tests passed on physical Ubuntu. Standalone Foot integration, independent terminal lifecycle and successful headless recovery were verified. The following procedure remains available for regression checks. Earlier conditional acceptance limits still apply.

After independent review and separate authorization for native installation and validation:

1. Repeat the [package and unit review](DEPENDENCY_REVIEW.md#t09-foot-on-the-physical-host). Before provisioning, check that missing Foot warns and permits desktop exit. After owner-controlled installation, inspect user units and run `/usr/bin/foot --check-config --config crates/desktop-session/src/start/foot.ini`. Repeat workspace checks and SSH rejection.
2. On the physical foreground VT with alternate recovery available, record the T07 baseline and run `desktop-session start`. Confirm no terminal until requested. Exercise both launch shortcuts, Ctrl+Shift+N, focus, interactive typing, Ctrl+C, copy/paste, independent shell exit, last close and reopen. Check separate standalone processes, no Foot server and no XWayland.
3. With disposable terminals, test both desktop exit shortcuts, the warning, Escape cancellation and repeat confirmation. Repeat T08 continuity and cleanup checks including Foot, its shells, sockets and configurations. Record PSS snapshots against provisional supervisor/Sway/one Foot targets below 1/100/20 MiB respectively. Preserve T11 and all existing release gates.

**Static visual review (§§15–16).** Native tiled terminals provide interactive text. Title bars identify focus and warn about unsaved work. The owner-suggested opaque Graphite and Steel Blue colors, 8 px padding, 14/20 monospace text and local fallback keep the layout compact. No extra panels, illustrative elements, effects or animated dashboards are needed. Verify actual fonts, contrast, keyboard access, scaling and idle costs on hardware.

### T10 Workspace Home

**Automated verification, WSL Ubuntu x86_64 GNU, Rust 1.101.0.** Formatting, warning-denied Clippy, workspace debug and release builds and the production pair build passed. Both locked and ordinary workspace tests passed with 81 tests (53 in desktop-session, 22 in workspace-benchmark and 6 in workspace-home). The six client tests also passed with the light palette. An initial Clippy finding on constant-sized pixel chunks was corrected. The separate simulated Wayland check initially treated released pool destruction as a redraw. Decoding those messages identified only pool and buffer destruction. Both debug and release clients passed the corrected check. See [measurements and limits](PERFORMANCE.md#t10-workspace-home). No real graphical session or formal performance trial was run.

For FR-05 through FR-12 build the production pair with `cargo build --release --locked -p desktop-session -p workspace-home`. Retain both files in the same trusted directory. The default CLI build alone still supports help, version and diagnostics. For the light palette use `cargo build --release --locked -p workspace-home --features light`. Rebuild without the feature for the default dark palette.

Run the workspace checks above. Linux fixtures simulate Sway, Home and Foot with private paths and children. For offline inspection set `HOME_PREVIEW_DIR` to an existing private directory outside version control and run `cargo test --locked -p workspace-home fallback_and_offline_rendering -- --nocapture`. The renderer test writes raw BGRA files at 640×420, 360×320 and 1280×840 when supported fonts are present. The session label represents the connected view under test. The hostname belongs to the rendering machine. Never use these files as physical validation evidence.

**Native validation · 2026-12-30 · Conditionally accepted by the owner**

On physical Ubuntu Server 24.04.5 LTS x86_64 at `f2f841720bdb7d57f697db042fb1bc4ac8b36b20`, stable Rust 1.101.0 passed formatting, warning-denied Clippy, 81/81 workspace tests and the debug, release and production pair builds. Startup through SSH was rejected with status 1.

Both owner-launched sessions on tty1 started Sway and Workspace Home and exited normally with status 0. Sway reported a 640 × 395 Home window on a 1920 × 1080 output at 100% scale. The second session showed two tiled Foot windows with independent shells. Closing them one at a time left Home running and focused.

Immediate and approximately +60 s checks after each exit found no surviving observed desktop processes, abandoned runtime files or session sockets. The reservation was available. The original shell PID, TTY and terminal settings were preserved. Follow-up checks confirmed foreground shell recovery and SSH access. All 22 monitored services remained active with unchanged restart counts and activation timestamps at the observed boundaries.

**Conditions.** The owner reported smooth operation. Physical visual review is deferred because no photos were captured. Additional scales and independent verification of each keyboard, pointer and exit path remain pending. The [native measurements](PERFORMANCE.md#native-t10-observations) are preliminary. Formal performance qualification remains assigned to T11.

**Physical regression procedure for separately authorized runs**

1. Review [native prerequisites](DEPENDENCY_REVIEW.md#t10-workspace-home), verify the release pair, executable permissions and libraries, repeat the workspace checks and confirm SSH start rejection. Keep SSH and an alternate VT available. Record the original shell, seat, workloads and runtime entries.
2. From the foreground local VT run `desktop-session check` then `desktop-session start`. Verify one floating Home, correct hostname and no automatic terminal. Check both focus directions, Enter, Space, Escape, pointer hover, drag cancellation, focus loss, resizing and text at supported scales. Compare both palettes, font coverage and title contrast.
3. Open disposable terminals by button and both launch chords. Check Ctrl+Shift+N, interactive typing, independent close, reopening, Super+H, Super+T and last-close return. With disposable work check Home exit, window close, safe cancellation and explicit confirmation. Exercise each independent Sway exit chord on separate starts. Verify errors and retry with a separately prepared missing-Foot fixture if available.
4. Check the exit status, original shell, VT, keyboard, reservation reuse, SSH and independent workloads. Inspect owned clients, compositor, runtime files, sockets and device holders immediately and at +60 seconds. Record residuals. Follow [recovery guidance](../README.md#shutdown-and-recovery) on failure. Fault injection requires separate authorization.

**Visual review against §§15–16.** The compact native window uses one aligned list, graphite surfaces, steel blue focus and two labeled outline actions. Identity and host distinguish the system. Connection text identifies the session. Shortcuts and inline feedback aid keyboard use and recovery. The two actions cover the entire workflow. Compact mode removes alternate chords first. No dashboard cards, decoration, gradients, animation or polling are present. Fixed role colors have automated checks for ≥4.5 normal text, ≥7 primary text and ≥3 focus and button boundaries. The two-pixel ring has a two-pixel gap. Offline previews support layout review. Resource compliance and physical appearance remain unverified.

Integer buffer scaling uses the compositor's scale. Fractional output may resample. Check 100%, 125%, 150%, 175% and 200% where available. The fixed English interface has no editable text, complex shaping, user font discovery, automatic high-contrast preference, screen reader tree or AT-SPI actions. Keyboard and visible focus tests cannot certify assistive technology compatibility. Preserve these gaps for owner review before qualification.

### Outstanding qualification

Check the [T05 decision and NV01 obligations](SWAY_EXPERIMENT.md) before relying on graphical behavior. Run the relevant native checks under separate authorization when a task depends on unresolved hardware behavior. All NV01 items are required before final release qualification. T11 and the existing release gates still apply.

### T13 Desktop Shell Foundation

The owner authorized T13 implementation for the 0.2.0 roadmap. The workspace version and installed 0.1.0 preview stay unchanged. See [lifecycle](ARCHITECTURE.md#t13-desktop-shell-foundation), [dependency decision](DEPENDENCY_REVIEW.md#t13-workspace-shell) and [performance limits](PERFORMANCE.md#t13-shell-foundation).

Run the workspace checks above. For focused Linux verification use `cargo test --locked -p desktop-session --bin desktop-session start::` and `cargo test --locked -p workspace-shell`. The latter drives the actual child through anonymous sockets. It checks wire ordering, configure acknowledgement, release, idle traffic, hotplug, role closure, invalid messages and disconnection. No compositor or graphical login is required. Run `python3 -B -m unittest discover -s tools/workspace-benchmark/native` for the existing analysis and console tests.

**Headless verification on 2027-01-01.** Ubuntu 24.04.1 under WSL2, x86_64 GNU, stable Rust 1.101.0 and the cached T10 build prerequisites. Formatting, warning-denied Clippy and 95 locked Rust tests passed. The five shell integration tests include intentional disconnections that can print a broken pipe diagnostic. All 12 Python analysis and console tests passed. The existing 0.1.0 archive initially failed a byte comparison against the Windows CRLF checkout. All four package tests passed with Git's LF copies of the unchanged installation guide and changelog. No package was rebuilt or installed.

**Native smoke procedure after independent review and separate authorization**

1. Build with `cargo build --locked --release -p desktop-session -p workspace-home -p workspace-shell`. Keep the three binaries from one revision in a fresh trusted directory outside installed paths. Verify ownership, permissions and exact paths. Never run either client directly.
2. At the active physical console as an ordinary user, record the revision, VT, original shell PID, terminal settings, output scale and a harmless independent workload. Keep recovery access available. Run the development supervisor by absolute path with `check` then `start`. Never start through SSH.
3. Confirm the development process paths and parentage, Home focus, unchanged usable output area and no unexpected shell exit or timeout diagnostic. Verify pointer and keyboard controls, Foot launch and close, Super+H, Super+T and Home exit. Observe settled frame requests separately. A live process alone cannot verify rendering.
4. In separate runs use a fresh trusted directory with only the matching supervisor and Home to verify fallback. Exercise both independent Sway exit shortcuts, cancellation with a disposable terminal and confirmed exit after saving work. Verify that fallback preserves terminal use. Reserve deliberate child loss and exceptional recovery for separately approved cases.
5. Record stderr and exit status, original terminal settings and shell, restored console, reservation reuse, private state and surviving children immediately and after 60 seconds. Confirm unrelated work and recovery access remain available. Record missing evidence explicitly.

**Specification §§15–16 review.** The [shared Rust tokens](../crates/workspace-shell/src/lib.rs) provide dark and light semantic colors, type scales, local font fallbacks, spacing, borders, focus, outline icons and dimensions including the future 32 px panel. Dark shell overrides apply to their mapped roles. Home retains its preview palette. Tests check selected text and indicator contrast against four backgrounds in both themes. Future visible components still require adjacent-pair, keyboard, pointer, scaling and accessibility checks.

1. Native Wayland is used. Physical appearance awaits review.
2. Home remains the only project window. The transparent layer verifies protocol progress without taking input or space.
3. No visible layout, typography, control or state changed. The tokens follow §15.
4. The layer uses one pixel. No text renderer, decoration or animation is needed.
5. Runtime compliance is unknown until measured. The fixture checks a brief static interval only.
6. No dashboard patterns or design exceptions were introduced.

### T14 Desktop Background

**Pixel Horizon — Steel Blue Edition** implements [§15.7](PROJECT_MASTER_SPECIFICATION.md#157-default-wallpaper-for-020) within the existing FR-13 shell, behind FR-14 Home. The owner supplied this ChatGPT-generated [original PNG](../assets/wallpapers/pixel-horizon-steel-blue.png), confirmed redistribution rights and explicitly authorized repository publication. Its embedded provenance identifies ChatGPT and gpt-image. Metadata is preserved and was not independently authenticated. The [OpenAI terms](https://openai.com/policies/terms-of-use/#content) address rights between OpenAI and the generating user. This record grants no separate downstream license and makes no exclusivity or mascot claim.

Original and repository copy are 1672×941, opaque RGB8, 1,443,736 bytes. Verify with `sha256sum assets/wallpapers/pixel-horizon-steel-blue.png`. Expected SHA-256 is `261863982a9cdabde03a8287ff73ebcca1ba16eebaffdc6821ed2acbd246ef45`. The source passed chunk CRC, decompression and full decoder checks. Keep the file unchanged.

**Headless development checks.** Run the workspace checks and T13 fixtures above. The shell tests stage the child in a private directory, clear its environment and start it over anonymous sockets from `/`. They exercise real PNG startup, graphite readiness, split and duplicate configure events, integer scale changes, deferred resize, release, shutdown and hotplug. A fragmented message exposed a transient WouldBlock exit during development. The event loop now waits for the remaining bytes. See [rendering](ARCHITECTURE.md#t14-desktop-background), [asset trust](SECURITY.md#t14-wallpaper), [dependency decision](DEPENDENCY_REVIEW.md#t14-static-png) and [measurements](PERFORMANCE.md#t14-desktop-background).

**Results on 2027-01-01.** Ubuntu 24.04.1 WSL2, x86_64 GNU and Rust 1.101.0. Formatting, warning-denied Clippy, 102 locked Rust tests and locked debug and release builds passed. All 12 Python analysis and console tests and four archive regressions passed using the existing 0.1.0 archive and Git's LF copies of its unchanged documentation. A local peer captured the release client's shared memory for seven sizes. An independent pixel comparison checked each sample against the source or graphite margins. Generated previews remain outside version control. No package transaction or physical test was performed.

**Native validation remains pending separate authorization.** Follow the T13 smoke procedure above with the three matching development binaries and the unchanged `assets/wallpapers/` tree beside them. Use an ordinary local console, offline. At 1920×1080 verify visibility behind Home and Foot, focus, pointer pass-through, unchanged work area, the cat, sun, reflections and skyline. Where supported, repeat on wide and narrow outputs at 100, 125, 150, 175 and 200 percent. Check hotplug, resolution changes and settled frame activity. Repeat with missing and corrupt assets in separate disposable copies. Expect one startup diagnostic and solid graphite with Home, Foot and exit controls intact. Record original console restoration, cleanup and outstanding issues. Keep the installed preview untouched.

**Specification §§15–16 review**

1. Native Layer Shell buffers preserve the source pixel artwork. Physical composition awaits review.
2. The single background provides the approved desktop identity. Exposed margins use the same solid fallback.
3. The seven [fixture sizes](PERFORMANCE.md#t14-desktop-background) use uniform scaling. The 1080p, 16:10 and ultrawide previews preserve the principal subjects. No focusable controls or text changed.
4. There are no overlays, widgets, timers or extra processes to remove.
5. The fixture covers static behavior and a client memory comparison. Full §13 verification remains open.
6. No dashboard patterns or visual exceptions were introduced.

### T15 Top Panel and Taskbar

Run the workspace checks above with the T10 build prerequisites. Use `cargo test --locked -p workspace-shell` for layout, IPC, input and wire fixtures. They cover the approved wallpaper and fallback, a real child with private Wayland and IPC peers, subscription races, focus identity, empty spaces, title changes, buffer release, reconnect and retirement. The panel wire test needs local fonts. Layout fixtures use logical widths for 1024x768, 1280x720, 1366x768, 1920x1080, 2560x1440, 3440x1440 and 3840x2160 at 100, 125, 150, 175 and 200 percent plus narrower stress cases. Only width affects horizontal layout.

For offline review set PANEL_PREVIEW_DIR to an existing private directory and run `cargo test --locked -p workspace-shell offline_panel`. The actual CPU renderer emits six simulated BGRA strips, each 32 rows high. Narrow is 480 wide and the others 1920. Combine with the T10 Home fixture and T14 wallpaper pixels for composition review. The simulated terminal interiors and title bars do not exercise Foot or Sway. Keep Home hostname data and all preview files local.

**Headless verification on 2027-01-01.** All 111 locked Rust tests, 12 Python regressions and four archive checks passed on Ubuntu WSL2 with stable Rust 1.101.0. Archive checks used the existing 0.1.0 file and LF documentation from the main archive. A separate simulated seat drove the release binary through binding events, keyboard interactivity on and off and a pointer click. The peer observed the expected con_id focus command. Home strip bytes matched the release shared-memory capture. No real compositor, seat or physical workstation was exercised.

**Native validation requires separate authorization.** Use the matching development triplet, private assets and T13 console procedure above. Keep the installed preview unchanged.

1. At 1920x1080 and 100 percent verify one panel above tiled Foot and floating Home. Inspect the usable area, top edge, cursor and wallpaper. Verify the lack of panel redraws at rest.
2. Open several terminals, change titles and close one. Check click targets, duplicate labels, active marks and title clearing on an empty workspace. Hover while typing. Enter with Super+F6, traverse in both directions, activate a specific view and confirm Escape returns typing to the original application.
3. Check Super+H, Super+T, both terminal chords, work mode shortcuts, exit confirmation, cancellation and independent exits. Verify Home returns after the last terminal.
4. Exercise output changes and supported scales. Check narrow paging, pointer alignment, focus visibility, fallback fonts and contrast. Verify reserved area reclamation when the panel closes and original console restoration on exit. Record missing counters or platform gaps separately.

**Visual review under specification sections 15 and 16**

1. The native strip uses the graphite panel surface, compact local type and square navigation tabs.
2. Workspace labels select spaces. Occupancy marks, application text, titles and container IDs identify targets. Chevrons expose overflow.
3. Underlines, pressed edges and keyboard rings distinguish state. Contrast checks include selected, pressed and hovered surfaces. Physical fractional scaling, accessible technology integration and non-ASCII shaping remain unverified or unavailable.
4. Duplicate titles equal to the application name are omitted. Future controls consume no space.
5. [Client measurements](PERFORMANCE.md#t15-top-panel-and-taskbar) cover isolated development only. Desktop qualification remains open.
6. No decoration, dashboard, bottom dock or design exception was added.

### T16 Application Launcher

The [launcher guide](APPLICATION_LAUNCHER.md) covers entry eligibility, activation, interaction, resource limits and recovery. Run the workspace checks above. For Linux fixtures under WSL, use RUST_TEST_THREADS=1 if the filesystem reports Text file busy. The following optional tests render simulated entries through the production menu and panel painters, measure a simulated Wayland peer with 512 local entries and time a matching search with a warm font cache. Use a private, untracked preview directory.

```sh
mkdir -p target/t16-previews
LAUNCHER_PREVIEW_DIR="$PWD/target/t16-previews" cargo test --release --locked -p workspace-shell --bin workspace-shell offline_launcher
LAUNCHER_OBSERVE=1 cargo test --release --locked -p workspace-shell --test wayland panel_reservation -- --nocapture
cargo test --release --locked -p workspace-shell --bin workspace-shell full_index_search -- --nocapture
```

The eight PNG fixtures show a populated menu, matching query, no results, keyboard selection, truncation, scroll position, minimal Home and Foot, and failed activation with Retry. They do not enumerate or launch real desktop applications. The owner HTML reference was unavailable in the development checkout. The review used the written geometry and visual requirements.

**Visual review under specification sections 15 and 16**

1. The compact panel grid and aligned native menu use the established dark palette and local type.
2. Search, selection, clear, scroll position, key hints and recovery controls each support finding or opening an application.
3. The search focus ring, selected edge and hover fill distinguish states. The 36 px controls, 20 px icons and 12 px search padding follow the T16 brief. Contrast tests cover panel, menu, selection and hover. Review native focus, fractional scaling, missing glyphs and assistive access separately.
4. Narrow layouts omit the Applications text before shrinking essential panel targets. Results use one line and measured ellipses.
5. [Isolated development measurements](PERFORMANCE.md#t16-application-launcher) leave physical desktop budgets open.
6. The menu uses no ornamental cards, gradients, shadows, animations or remote assets.

**Native checks require separate authorization.** Keep the installed preview unchanged. Use the T13 console procedure with matching development clients and the approved asset.

1. At 100, 125, 150, 175 and 200 percent where supported, compare the empty, minimal, populated, long-name and overflow layouts with the approved reference. Check focus visibility, font fallback, pointer alignment, the 32 px reservation and unchanged tiled geometry on repeated open and close.
2. Type in an existing terminal, enter the launcher via Super+F6 and cancel with Escape. Verify typing resumes in the same terminal. Check mouse toggle, scroll, press cancellation, clearing, Unicode edits and empty results. Verify every existing Home, terminal and exit chord in its applicable mode.
3. Use private XDG roots and reviewed harmless entries. Check higher-priority masks, removals, changed permissions, malformed icons, retry and refresh. Verify Home focuses its existing window, Foot starts independently and an approved Wayland application opens on workspace 2. Check failure of incompatible applications with XWayland disabled.
4. Save work. Confirm both exit chords and Home require confirmation after an external launch, including after its direct child exits. Test cancellation, last-terminal return, optional shell loss, compositor loss and orderly shutdown. Verify console restoration, direct-child cleanup and survival of an independent workload. Record resource observations separately from T21.

## Code and dependency review

Write clear English and idiomatic safe Rust. Keep parsing separate from I/O, return expected errors explicitly and avoid panics on external input. Use native arguments, escape diagnostics and keep changes focused.

The supervisor uses the Rust standard library and a small Linux ABI wrapper. See [security boundaries](SECURITY.md) for that wrapper and the Ubuntu utilities used by diagnostics. Keep Cargo.lock under version control and let Cargo generate it. Later dependencies need separate approval and the review in specification §8. Explain alternatives, source, maintenance, license, security, default features, transitive cost, binary size, runtime impact and removal. Review lockfile changes alongside the manifest.

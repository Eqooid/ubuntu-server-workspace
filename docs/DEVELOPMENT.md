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

The compiled application needs an ordinary shell environment with compatible system libraries. It runs offline without Rust, a display, root, Docker or background services.

## Workflow and local verification

Read [the specification](PROJECT_MASTER_SPECIFICATION.md) and [agent instructions](../AGENTS.md). Confirm scope and expected behavior. The default build selects the application in `crates/desktop-session`. Use `--workspace` to include the independent development tool in `tools/workspace-benchmark`. Run these commands from the virtual workspace root.

```sh
cargo build --release --locked
cargo build --release -p desktop-session --locked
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

WSL2 verification with the same musl toolchain as T08 produced an 809,520-byte release executable (+34,664 bytes). All 72 tests passed. Simulated clients exercise the actual printenv request channel, mode commands, failed spawn and retry, independent close, reopen and cleanup. Windows-native compilation and physical T09 behavior remain unverified.

After independent review and separate authorization for native installation and validation:

1. Repeat the [package and unit review](DEPENDENCY_REVIEW.md#t09-foot-on-the-physical-host). Before provisioning, check that missing Foot warns and permits desktop exit. After owner-controlled installation, inspect user units and run `/usr/bin/foot --check-config --config crates/desktop-session/src/start/foot.ini`. Repeat workspace checks and SSH rejection.
2. On the physical foreground VT with alternate recovery available, record the T07 baseline and run `desktop-session start`. Confirm no terminal until requested. Exercise both launch shortcuts, Ctrl+Shift+N, focus, interactive typing, Ctrl+C, copy/paste, independent shell exit, last close and reopen. Check separate standalone processes, no Foot server and no XWayland.
3. With disposable terminals, test both desktop exit shortcuts, the warning, Escape cancellation and repeat confirmation. Repeat T08 continuity and cleanup checks including Foot, its shells, sockets and configurations. Record PSS snapshots against provisional supervisor/Sway/one Foot targets below 1/100/20 MiB respectively. Preserve T11 and all existing release gates.

**Static visual review (§§15–16).** Native tiled terminals provide interactive text. Title bars identify focus and warn about unsaved work. The owner-suggested opaque Graphite and Steel Blue colors, 8 px padding, 14/20 monospace text and local fallback keep the layout compact. No extra panels, illustrative elements, effects or animated dashboards are needed. Verify actual fonts, contrast, keyboard access, scaling and idle costs on hardware.

### Outstanding qualification

Check the [T05 decision and NV01 obligations](SWAY_EXPERIMENT.md) before relying on graphical behavior. Run the relevant native checks under separate authorization when a task depends on unresolved hardware behavior. All NV01 items are required before final release qualification. T11 and the existing release gates still apply.

## Code and dependency review

Write clear English and idiomatic safe Rust. Keep parsing separate from I/O, return expected errors explicitly and avoid panics on external input. Use native arguments, escape diagnostics and keep changes focused.

T09 uses the Rust standard library and a small Linux ABI wrapper. See [security boundaries](SECURITY.md) for that wrapper and the Ubuntu utilities used by diagnostics. Keep Cargo.lock under version control and let Cargo generate it. Later dependencies need separate approval and the review in specification §8. Explain alternatives, source, maintenance, license, security, default features, transitive cost, binary size, runtime impact and removal. Review lockfile changes alongside the manifest.

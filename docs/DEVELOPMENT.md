# Local development

## Prerequisites

Use an ordinary account on x86_64 Ubuntu Server 24.04 LTS. For a native GNU build, provide a C linker driver such as GCC and the C development libraries (typically Ubuntu's build-essential package). Use stable Rust supporting edition 2024 with Cargo, rustfmt and Clippy. The minimal rustup profile in `rust-toolchain.toml` selects these tools locally. A minimum compiler version has yet to be qualified.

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

### Outstanding qualification

Check the [T05 decision and NV01 obligations](SWAY_EXPERIMENT.md) before relying on graphical behavior. Run the relevant native checks under separate authorization when a task depends on unresolved hardware behavior. All NV01 items are required before final release qualification. T11 and the existing release gates still apply.

## Code and dependency review

Write clear English and idiomatic safe Rust. Keep parsing separate from I/O, return expected errors explicitly and avoid panics on external input. Use native arguments, escape diagnostics and keep changes focused.

T06 uses only the Rust standard library, including for tests. See [security boundaries](SECURITY.md) for the Ubuntu utilities used by diagnostics. Keep Cargo.lock under version control and let Cargo generate it. Later dependencies need separate approval and the review in specification §8. Explain alternatives, source, maintenance, license, security, default features, transitive cost, binary size, runtime impact and removal. Review lockfile changes alongside the manifest.

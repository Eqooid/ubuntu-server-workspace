# Ubuntu Server Workspace

[Eqooid/ubuntu-server-workspace](https://github.com/Eqooid/ubuntu-server-workspace) develops a lightweight desktop for x86_64 Ubuntu Server 24.04 LTS. The server boots to a shell and independent workloads continue without a desktop.

**T01 · 0.1.0-dev** provides a headless command-line foundation. It displays help and version information, diagnoses invalid arguments and exits. It cannot start a graphical session. This is a development build with no production or hardware certification. Licensing remains undecided.

The planned v0.1.0 release adds manual startup from a local console, readiness checks, an existing Wayland compositor, terminal access, one native Rust window and clean return to the shell. Specific graphical tools still need evaluation.

## Build and run

Use stable Rust with edition 2024 support, Cargo, a native linker and development libraries. Local checks also need rustfmt and Clippy. See [development](docs/DEVELOPMENT.md) for prerequisites.

```sh
cargo build --workspace --locked
cargo build --workspace --release --locked
./target/release/desktop-session
./target/release/desktop-session --version
```

No arguments, `-h` or `--help` display help. Use `-V` or `--version` for the package version. Successful commands write to stdout and exit 0. Unknown or extra arguments produce a diagnostic on stderr and exit 2.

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
- [Standalone Sway experiment, conditional closure and deferred native qualification](docs/SWAY_EXPERIMENT.md)
- [Development workflow](docs/DEVELOPMENT.md)
- [Performance budgets and T01 measurements](docs/PERFORMANCE.md)
- [Security boundaries](docs/SECURITY.md)
- [Agent instructions](AGENTS.md)

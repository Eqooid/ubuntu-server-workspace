# Performance

## Full desktop budgets — untested

The [approved specification §§13, 18.2 and 23](PROJECT_MASTER_SPECIFICATION.md) defines accounting, repeatable trials and release gates. T01 has no graphical session. All desktop targets remain unmeasured.

| Metric | Optimization goal | Review or hard requirement |
|---|---|---|
| Additional idle RAM | ≤150 MiB | Review above 250 MiB. Each run's mean must be strictly below 300,000,000 bytes (about 286.10 MiB) |
| Average combined idle CPU | ≤0.5% of one logical CPU | Strictly below 1% of one logical CPU |
| Additional dedicated VRAM, one 1080p display | ≤128 MiB | Review above 256 MiB when measurable |
| Startup and shutdown | ≤3 seconds each | Measure separately |
| Headless operation | Zero resident project desktop processes | No polling or graphical overhead |
| Session exit | Zero surviving desktop-owned processes | Check immediately and after 60 seconds |
| Rendering | No unnecessary continuous rendering | Zero application-requested frames while settled and static |

Count the controller, compositor, Rust client, one idle terminal and attributable helpers. Use aggregate proportional set size (PSS) plus positive attributable shared-service PSS changes relative to the installed CLI baseline. Compare exact bytes. Sum user and system CPU time including children, divide by wall time and multiply by 100. Follow §18.2 for baseline, settling, sampling and at least five independent full cycles.

## T01 executable measurements

Measured 2026-12-26 on Ubuntu 24.04.1 LTS under WSL, x86_64, with the workspace on a Windows-mounted filesystem. The host lacked a C compiler driver. Validation used the stable Rust musl target and bundled rust-lld in an isolated toolchain.

| Observation | Measured value |
|---|---|
| Compiler | rustc 1.101.0 (4fe83d837 2026-12-22) |
| Cargo | 1.101.0 (6b5fa4792 2026-12-16) |
| Debug executable, dev profile | 5,081,016 bytes |
| Release executable, optimized | 573,224 bytes |
| Third-party crates | 0 direct, 0 transitive, 0 development, 0 build |
| Release help elapsed wall time, GNU time | 0.03 s |
| Release help peak RSS, GNU time | 372 kbytes |
| Termination | All eight release cases exited within the five-second test timeout. Five returned 0 and three returned 2. |

### Reproduction

With the x86_64 Linux musl standard library available, run from the workspace root in a shell with Rust on PATH.

```sh
export CARGO_BUILD_TARGET=x86_64-unknown-linux-musl
export CARGO_TARGET_X86_64_UNKNOWN_LINUX_MUSL_LINKER=rust-lld
rustc --version
cargo --version
cargo tree --workspace
cargo build --workspace --locked
cargo build --workspace --release --locked
stat -c %s target/$CARGO_BUILD_TARGET/debug/desktop-session target/$CARGO_BUILD_TARGET/release/desktop-session
/usr/bin/time -v target/$CARGO_BUILD_TARGET/release/desktop-session --help
```

GNU time reports one invocation at hundredth-second wall-clock resolution. CPU times rounded to 0.00 s. Process launch, filesystem and virtualization costs affect this sample. Peak RSS is a process counter distinct from session PSS. No extrapolation or estimated desktop figures are supplied. Native GNU build figures are unavailable here. Physical hardware, host baseline, graphical startup, idle usage and session cleanup remain untested.

## T01 native Ubuntu Server VM executable measurements

The owner supplied this historical T01 acceptance evidence on 2026-12-27 for commit `35e81d7`. The VirtualBox guest ran Ubuntu Server 24.04.5 LTS, target `x86_64-unknown-linux-gnu`, Rust 1.101.0 and Cargo 1.101.0. These figures describe the application executable only.

| Observation | Owner measurement |
|---|---|
| Debug / release executable | 4,768,768 / 453,928 bytes |
| Peak RSS for `--help` / `--version` | 1,920 / 1,920 KiB |
| GNU time elapsed | 0.00 s, below displayed resolution |
| Approximate Cargo artifacts | 26 MiB total, 25 MiB debug, 504 KiB release |
| Source and documentation excluding Git and build artifacts | Approximately 132 KiB |
| Third-party Rust dependencies | 0 |
| Passed checks | 6 unit tests, 5 integration tests, 9 manual CLI scenarios |
| Remaining application processes observed | 0 |

## T03 approved system baselines

Pending independent review and target measurement. Record approved pre-graphical and installed CLI results separately with revision, environment, run IDs, coverage, overhead and limitations. Follow the [benchmark methodology](BENCHMARKING.md).

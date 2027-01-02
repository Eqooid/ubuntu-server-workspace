# Performance

## Full desktop budgets

The [master specification §§13, 18.2 and 23](PROJECT_MASTER_SPECIFICATION.md#13-performance-budget) defines accounting, repeatable trials and release gates. The table and measurements below concern **0.1.0**. See [T11 native qualification](#t11-native-qualification) for the physical measurements and remaining gaps. For **0.2.0** use the [proposed development targets](PROJECT_MASTER_SPECIFICATION.md#132-proposed-020-targets) with the same hard limits. Formal repeated qualification belongs to T21.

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

GNU time reports one invocation at hundredth-second wall-clock resolution. CPU times rounded to 0.00 s. Process launch, filesystem and virtualization costs affect this sample. Peak RSS is a process counter distinct from session PSS. No extrapolation or estimated desktop figures are supplied. This WSL run did not cover the native GNU build, physical hardware, host baseline, graphical startup, idle usage or session cleanup.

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

T03a native verification reproduced both T01 `desktop-session` executable sizes and both peak RSS values above, with zero third-party Rust dependencies. These checks found no size or peak RSS regression on the tested toolchain. Cargo artifact storage is separate from executable size.

## T03 — Approved pre-graphical CLI development reference

The owner approved run `1798373770741656704-0` from the native Ubuntu verification on 2026-12-27 UTC. The measurements and hashes below come from that verification. This documentation update did not rerun the benchmark or rehash the private reports.

| Reference | Value |
|---|---|
| Application / profile | `0.1.0-dev` / `baseline` |
| Measured source revision | `8072c0a0438b0edecbe50c4c213814c040d9a97e` |
| Benchmark executable | Native Linux release, 717,752 bytes |
| Executable SHA-256 | `98b37e457f50d6479fda24aaf77866ad9565aec4335eb7e5efeeb2ad61c84238` |
| Rust / Cargo | 1.101.0 / 1.101.0 |

### Guest and measurement conditions

| Component | Verified configuration |
|---|---|
| Guest | Ubuntu Server 24.04.5 LTS, Linux `6.8.0-155-generic`, x86_64 |
| Virtualization | Oracle VirtualBox, 4 logical CPUs |
| RAM | 4096 MiB allocated, 3915.2383 MiB visible |
| Storage | ext4 root filesystem, swap disabled |
| Graphics (T02 host inspection) | VBoxSVGA, 16 MiB video memory, 3D acceleration disabled |
| Session | Remote SSH, display manager missing and inactive, 0 visible graphical sessions |
| Uptime | 414.64 seconds at measurement, minimum 120 seconds |

The owner independently confirmed an active local `tty1` session on `seat0` with type `tty`, `Remote=no`, `Active=yes`, both `DISPLAY` and `WAYLAND_DISPLAY` unset and no active display manager. The observed sessions were headless despite the configured default `graphical.target`.

Docker, containerd, SSH, systemd-logind, ModemManager and udisks2 remained operational as existing guest workloads. No services were stopped, timers disabled, caches manually cleared or system settings changed for the run.

### Procedure and sample quality

The update notifier finished at 12:14:35 UTC, about 95 seconds before invocation. Final preflight at 12:15:10 UTC preceded 60 seconds of quiet settling. Following the [benchmark methodology](BENCHMARKING.md), the operator invoked the verified release binary directly from the workspace root without Cargo compilation.

```sh
./target/release/workspace-benchmark --baseline
```

The invocation ran from 12:16:10.726046 to 12:21:11.098920 UTC and exited with code 0. These timestamps include setup and reporting. Performance statistics use the sampling window below.

| Sampling | Result |
|---|---:|
| Requested / measured duration | 300 / 300.005453 seconds |
| Interval | 1 second |
| Expected / observed / valid samples | 300 / 300 / 300 |
| Invalid / missed / delayed over 100 ms | 0 / 0 / 0 |
| Maximum deadline lateness | 52.2277 ms |
| Scheduled process inventories every 5 seconds | 60/60 |

### Guest CPU

| Busy CPU or category | Percent of guest capacity |
|---|---:|
| Weighted busy CPU | 3.5565% |
| Interval minimum / maximum | 2.2959% / 9.6257% |
| Interval arithmetic mean | 3.5707% |
| Interval median / nearest-rank P95 | 3.0769% / 7.9787% |
| Mean user / system | 0.2236% / 3.3471% |
| Mean idle / I/O wait / steal | 96.4113% / 0.0180% / 0.0000% |

Across all four logical CPUs, 4,147 busy ticks out of 116,604 total ticks give `100 × 4147 / 116604 ≈ 3.5564817673%`, rounded to 3.5565%. The arithmetic mean weights each interval equally. The median and P95 describe the distribution of interval percentages. All guest workloads contribute to these figures.

### Guest memory and scheduling

| Metric | Result |
|---|---:|
| Total visible RAM | 3915.2383 MiB |
| Mean available RAM | 3439.8317 MiB |
| Mean estimated unavailable RAM | 475.4065 MiB |
| Mean free RAM | 3186.8481 MiB |
| Mean cached RAM | 438.2538 MiB |
| Swap used | 0 MiB |
| Mean visible processes / threads | 132.5167 / 206.8000 |
| Context switches per second | 207.696 |

Estimated unavailable memory is `MemTotal - MemAvailable` before rounding. It includes the operating system, kernel, services, other workloads and observer. It cannot establish application memory consumption or desktop budget compliance.

Process and thread counts came from the five-second inventories. Despite complete mandatory sampling, ordinary-user permissions limited PSS visibility to three readable processes at each boundary snapshot. Unavailable counters stayed missing.

### Observer overhead

| Observer metric | Measured | Development target |
|---|---:|---:|
| Average CPU, one logical CPU | 0.2067% | ≤0.5% |
| Peak RSS | 2.492 MiB | ≤16 MiB |
| Mean / P95 sampled RSS | 2.4189 / 2.4844 MiB | — |
| Benchmark processes remaining after exit | 0 | 0 |

Observer CPU uses one logical CPU as its denominator. The observer window lasted 300.011159 seconds, extending 5.706 ms beyond the 300.005453-second system window to include the final scheduled collection. It excludes compilation, initial environment setup, post-window inventory, report serialization and file writes. The system measurements retain observer overhead. Observer targets are separate from desktop CPU and PSS budgets.

### Preserved runs

| Run | Run ID | Classification |
|---|---|---|
| Automated quick | `1798371767422308391-0` | Automated verification |
| Automated standard | `1798371794780954363-0` | Development measurement |
| Initial baseline | `1798371892450232914-0` | Qualified development evidence |
| Owner quick smoke test | `1798373185653536324-0` | Owner smoke test |
| Stabilized baseline | `1798373770741656704-0` | Approved pre-graphical CLI development reference |

### Initial qualified baseline

Scheduled `apt-daily.service` activity overlapped approximately the first 36 seconds of the initial baseline. The run remains available as qualified evidence and is excluded from the approved reference.

| Initial measurement | Result |
|---|---:|
| Duration | 300.001626 seconds |
| Valid / invalid / missed / delayed samples | 300 / 0 / 0 / 1 |
| Maximum deadline lateness | 692.7686 ms |
| Median / P95 busy CPU | 3.3079% / 27.6056% |
| Mean available / estimated unavailable RAM | 3408.1125 / 507.1258 MiB |
| Observer CPU, one logical CPU / peak RSS | 0.2233% / 2.500 MiB |

| Scheduled samples | Busy ticks | Total ticks | Weighted busy CPU |
|---|---:|---:|---:|
| First 36 | 3,341 | 12,793 | 26.1158% |
| Remaining 264 | 3,862 | 102,538 | 3.7664% |
| All 300 | 7,203 | 115,331 | 6.2455% |

Summing each counter across both segments before division reproduces the full-run percentage. Both baselines used the same implementation. Differences in workload, uptime and cache conditions limit direct comparison and preclude attributing the lower CPU result to a code optimization.

### Reference evidence and verification

The stabilized report contained 69,975 bytes. The effective user owned the directory (mode `0700`) and files (mode `0600`). Native verification found the earlier reports unchanged. Raw reports remain private outside version control.

| File | Bytes | Recorded SHA-256 |
|---|---:|---|
| `environment.txt` | 2,034 | `3e4427e1296d6e6cbe55d573aef581eb9b76caa792cf9dfeba2b723dc4583c19` |
| `samples.csv` | 62,829 | `81ec4055d2a4da387657d7d6e14a0013563d56934c37fdaccd15c1d86da10163` |
| `summary.md` | 5,112 | `e61ea7b8769d4588d6f3cb2a6e2592a274df1e69fabfe320dd7990d920e53f67` |

Native Ubuntu compilation, rustfmt, Clippy without warnings, production CLI regression, secure fallback storage, Git executable modes and the owner's manual smoke test all passed. ShellCheck was unavailable.

| Automated tests | Unit passed | Integration passed | Failed |
|---|---:|---:|---:|
| `desktop-session` | 6 | 5 | 0 |
| `workspace-benchmark` | 13 | 9 | 0 |
| Total | 19 | 14 | 0 |

All 33 tests passed. Independent native validation covered 300 stabilized rows, 33 CSV columns and 28 summary metrics. Checks included sampling completeness, aggregate CPU counters, memory and swap calculations, nearest-rank P95 and aggregate context-switch rate. No unexplained discrepancies were reported.

### Limitations and pending measurements

- Results apply to this VirtualBox guest. Windows host workload was not independently measured. Full system journal access was restricted. Available evidence identified no significant maintenance overlap during the stabilized run. Routine sysstat collection occurred without a coincident delayed deadline.
- CPU tick resolution limits short-interval precision. The CSV alone cannot fully reconstruct aggregate observer CPU ticks. Ordinary-user PSS coverage limits attribution.
- T03 approval covers only the pre-graphical VM reference. Physical measurements are recorded separately under NV01.

## T05.3 — VirtualBox timing incidents

The two installed CLI attempts yielded 292/300 and 277/300 valid samples. Both are diagnostic only. See the [Sway experiment and NV01](SWAY_EXPERIMENT.md) for the timing incidents and outstanding measurements. T03 remains the historical VM reference. Differences between that VM and a native machine cannot establish a code optimization.

## NV01 standalone Sway

The owner conditionally accepted [NV01](SWAY_EXPERIMENT.md) after two standalone sessions on the physical Intel Core i5-10300H host with Intel UHD Graphics.

| Condition | Measurement | Result |
|---|---|---:|
| Pre-graphical CLI | Duration / valid samples | 300.0003 s / 300/300 |
| Pre-graphical CLI | Invalid / missed / delayed samples | 0 / 0 / 0 |
| Pre-graphical CLI | Weighted system CPU | 0.0467% |
| Pre-graphical CLI | Available / estimated unavailable RAM | 7272.94 / 534.00 MiB |
| Pre-graphical CLI | Observer CPU, one logical CPU / peak RSS | 0.1633% / 2.508 MiB |
| Standalone Sway | Valid idle samples | 300/300 |
| Standalone Sway | Compositor idle CPU | 0.00% at measurement resolution |
| Standalone Sway | Compositor idle PSS | 84.89 MiB |
| Standalone Sway | Observer CPU, one logical CPU | 0.4316% |

The completed CLI measurements were recovered and verified after an SSH interruption. The original exit status was unavailable. The available evidence lacks a post-installation CLI baseline, so no matched comparison or installation delta is reported.

Sway's idle PSS exceeded the 60 MiB optimization target and stayed below the 100 MiB review threshold. The compositor logs reported startup times of 1.562 s and 0.180 s. Full desktop resource use and end-to-end startup and shutdown times remain unverified.

T11 still requires at least five independent full cycles. Compare each desktop run against matched installed CLI conditions using the accounting above. Measure shutdown separately and check residual resources immediately and after 60 seconds. Retain anomalies and failed runs under the [benchmark methodology](BENCHMARKING.md) and [specification §§13, 18.2 and 23](PROJECT_MASTER_SPECIFICATION.md).

## T10 Workspace Home

Development measurements on 2026-12-30 under WSL Ubuntu 24.04, stable rustc and Cargo 1.101.0, x86_64-unknown-linux-gnu, Cargo release profile, GNU linker. The T09 reference was rebuilt from a clean archive of `244f5c6` with the same tools. Sizes are executable file bytes. Do not compare these values with historical musl builds or infer PSS.

| Executable | T09 bytes | T10 bytes | Change |
|---|---:|---:|---:|
| desktop-session | 674,608 | 685,752 | +11,144 (+1.65%) |
| workspace-home | absent | 2,769,480 | New separate client |

Home aims for ≤20 MiB idle PSS. Complete desktop targets remain ≤150 MiB, review above 250 MiB, strictly below 300,000,000 bytes and average CPU below 1% of a single logical CPU. Native PSS and CPU observations follow below. GPU use and end-to-end startup and shutdown timing remain unqualified. The T11 procedure and historical results above are unchanged.

The renderer keeps at most two independently released ARGB8888 buffers. Calculated pixel storage per 640×420 buffer is 1,075,200 bytes at 1× or 4,300,800 bytes at 2×. Limits are 8,192 logical pixels per dimension, scale 1–4 and 32 MiB per image before allocation. Unusable sizes fail the client instead of growing the pool. Old sizes retire on release. Large surfaces can exceed the idle target. Font input is capped at 4 MiB per file with a fixed set of up to 285 cached outlines. There is no second full-frame drawing image, idle refresh or live monitoring.

An isolated WSL wire fixture drove both debug and release binaries through configure, first frame callback, two busy buffers, deferred resize, release, pointer request, error response, close request and shutdown. After release it observed destruction of the old pool and buffer and no new draw in a brief static check. This verifies event behavior in the fixture only. Physical observations follow separately.

### Native T10 observations

On 2026-12-30 the owner [conditionally accepted T10](DEVELOPMENT.md#t10-workspace-home) at `f2f8417` after two physical Ubuntu Server sessions. The native GNU release executables measured **695,648 bytes** for `desktop-session` and **2,868,952 bytes** for `workspace-home`.

| Session and state | Supervisor PSS (MiB) | Home PSS (MiB) | Observed total PSS (MiB) | CPU window (s) | CPU (% of one core) |
|---|---:|---:|---:|---:|---:|
| 1 · Home only | 0.67 | 3.53 | 89.21 | 5.038 | 4.962 |
| 1 · One terminal | 0.67 | 3.48 | 102.99 | 5.062 | 1.185 |
| 2 · One terminal | 0.68 | 3.48 | 102.77 | 5.063 | 0.00 |
| 2 · Two terminals | 0.68 | 3.45 | 106.96 | 5.090 | 0.00 |
| 2 · All terminals closed | 0.69 | 3.53 | 89.37 | 5.044 | 0.00 |

Workspace Home ranged from 3.45–3.53 MiB and the supervisor from 0.67–0.69 MiB. Totals sum unrounded PSS for observed session processes, including Sway and any Foot and shell children present. These snapshots exclude potential shared-service deltas.

The three short idle samples in session 2 recorded 0.00% at the 100 Hz process accounting resolution. No CPU ticks were observed during those windows. The higher session 1 readings remain part of the record. Interaction may have contributed. These windows cannot establish sustained idle CPU, redraw frequency or release budget compliance. Formal performance qualification remains assigned to T11.

## T11 native qualification

**G5 UNVERIFIED · 2026-12-31.** Five independent physical trials passed the CPU and normal cleanup checks. Mean observed session PSS was 103.148 MiB. The ordinary account could not read four shared-service PSS counters, leaving complete RAM qualification open. Physical measurements follow the [native series procedure](BENCHMARKING.md#t11-native-series). Evidence from the development VM and WSL remains separate.

The physical Ubuntu Server 24.04.5 LTS workstation ran Linux 6.8.0-155-generic, x86_64, Intel Core i5-10300H (four cores, eight logical CPUs), 7,806.79 MiB visible RAM and 4,194,300 KiB swap. AC was online with 89,910,312,960 bytes available at preparation. Sway 1.9-1build2, wlroots 0.17.1, Mesa 25.2.8 and Foot 1.16.2-2ubuntu0.1 were installed. The connected internal display used i915. A second GPU used nouveau. No display manager was installed. Existing SSH, logind, D-Bus, networking, scheduled maintenance and other services stayed enabled.

Native stable Rust and Cargo 1.101.0 built the locked release workspace at `3a2d765` and a separate T09 supervisor at `244f5c6`. The full revision and executable hashes are in the private inventory. Formatting, warning-denied Clippy, 84 Rust tests, both builds and eight Python checks passed before the initial run.

### Installed CLI

The original physical shell recorded 300/300 valid intervals over 300.000349 s with zero invalid, missed or delayed samples and maximum lateness 0.428 ms. Weighted busy CPU was 0.09252% of machine capacity. Mean available RAM was 7,272.30 MiB and estimated unavailable RAM was 534.49 MiB. Swap use and page-in and page-out deltas were zero. The observer used 0.6766% of one CPU and 2.832 MiB peak RSS over 300.009086 s. Its CPU exceeded the 0.5% development goal. System totals retain that overhead.

The [NV01 pre-installation record](#nv01-standalone-sway) passed its stored integrity checks. The new installed CLI showed 0.49 MiB more estimated unavailable memory and about 0.046 percentage points more system CPU. Changes in kernel, workload, uptime and observer cost prevent attributing those differences solely to package installation.

### Graphical evidence

The original helper stopped during standalone readiness, leaving the compositor active. Only the start timestamp survived. A one-second IPC timeout was possible but the exact exception was unavailable. The sealed attempt is retained. The recovery observer verified the process start time, executable, configuration, socket peer and empty tree before measuring the already settled compositor. Sway disappeared between sample 143 and 144, before the observer could request exit. The cause is unknown. The 143 observed samples averaged 82.86 MiB PSS. The system window completed but the graphical window is invalid. A delayed check found the original foreground shell, free reservation, no residual desktop paths or compositor, working SSH and unchanged state for all 21 monitored services. Immediate cleanup and original exit latency are unknown.

At `6a3acd6` the console helper allows more time for the first IPC query, retries a cold start, records failures and attempts to close a verified empty compositor on error. Native formatting, Clippy, locked debug and release builds, 84 Rust tests and nine Python tests passed. The private CLI reference was copied after verifying both manifests and matching executable hashes.

On the retry Sway answered the IPC readiness query in 1.419 s. The 300.000419 s window had no missed or delayed deadlines. One system task stat read was unavailable. The Sway identity was stable throughout. System CPU was 0.1188%, observer CPU 0.8600% of one CPU and observer peak RSS 2.852 MiB. The 1920×1080 output ran at 120.002 Hz and scale 1. Five unique i915 clients showed no engine counter growth. Sway closed the connection before the exit reply. The helper stopped without capturing the exit status. Independent checks at +19.55 and +69.38 s found the original foreground shell, free reservation, no observed residue and unchanged services. Immediate cleanup for A remains unverified.

| Physical condition | T11 evidence |
|---|---|
| Installed CLI | 300/300 valid |
| A · Standalone Sway | Retry at `6a3acd6` recorded 300/300 valid intervals, 83.764 MiB mean and peak PSS, 91.434 MiB RSS and zero observed CPU ticks |
| B · T09 supervisor and Sway | 300/300 valid, mean 84.666 MiB PSS, zero observed CPU ticks |
| C · Current supervisor, Sway and Home | 300/300 valid, mean 89.146 MiB PSS, zero observed CPU ticks |
| D1–D5 · Complete desktop with one Foot and its shell | Five independent trials, 1,500/1,500 valid intervals |

At `f28cb7a` the B supervisor returned 0 after Sway closed IPC. Both cleanup checks passed. After C, the first terminal observation timed out because Sway reported the supervisor PID for both inherited Wayland connections. Independent inspection confirmed one focused Foot, its foreground Bash child without jobs, and Home. The verified session received normal confirmation and exit over its own IPC socket. The supervisor disappeared within 103 ms. Its original parent was no longer available to collect the status. Immediate and +60 s observations found no surviving owned processes or artifacts, a free reservation, the original foreground shell, working SSH and unchanged monitored services. This interrupted attempt supplies no complete desktop trial.

### Complete desktop trials

At `e6aa85e28c4b97d1be2b90bbc4f7f99c6c283e93` the driver identified Foot through the supervisor's direct children and checked the Wayland view separately. Native formatting, warning-denied Clippy, 84 locked Rust tests, 12 Python tests, Bash syntax and locked debug and release builds passed. Production sources and Cargo dependencies were unchanged. Hashes of the measured binaries matched the original inventory. The valid CLI, A, B and C windows were retained. Each D trial launched a fresh release supervisor from the original physical shell, verified Home, requested one disposable Foot with Bash, settled for 60 seconds and sampled for 300 seconds. No owner reaction time enters the reported latencies.

All nine retained windows had 300 expected and 300 valid one-second intervals, zero invalid or missed intervals and zero delays over 100 ms. B and C lasted 300.000429 and 300.000440 s with maximum lateness 0.459 and 0.447 ms. B and C used 0.1288% and 0.1179% of system capacity. Observer CPU was 0.8700% and 0.9000% of one logical CPU with 2.832 and 2.895 MiB peak RSS respectively. The four earlier conditions and five D trials had no swap use or swap traffic.

| Trial | Elapsed s | Max late ms | System busy % | Available MiB | Unavailable estimate MiB | Session mean and peak PSS MiB | RSS MiB | Desktop CPU % | VT scope % |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| D1 | 300.000509 | 0.534 | 0.14168 | 7177.26 | 629.53 | 103.220 | 132.297 | 0.000 | 0.95614 |
| D2 | 300.000446 | 0.469 | 0.12752 | 7169.24 | 637.55 | 103.280 | 132.457 | 0.000 | 0.94801 |
| D3 | 300.000437 | 0.452 | 0.11878 | 7162.37 | 644.42 | 103.207 | 132.344 | 0.000 | 0.94694 |
| D4 | 300.000426 | 0.457 | 0.12419 | 7170.46 | 636.33 | 103.079 | 132.129 | 0.000 | 0.95510 |
| D5 | 300.000426 | 0.455 | 0.12377 | 7169.65 | 637.14 | 102.953 | 131.891 | 0.000 | 0.95079 |

| Mean PSS in MiB | Supervisor | Sway | Home | Foot | Bash | Observed session bytes |
|---|---:|---:|---:|---:|---:|---:|
| D1 | 0.686 | 87.764 | 3.530 | 8.731 | 2.509 | 108,233,728 |
| D2 | 0.659 | 87.813 | 3.574 | 8.750 | 2.483 | 108,297,216 |
| D3 | 0.662 | 87.790 | 3.534 | 8.724 | 2.497 | 108,220,416 |
| D4 | 0.662 | 87.899 | 3.478 | 8.533 | 2.507 | 108,086,272 |
| D5 | 0.693 | 87.793 | 3.485 | 8.506 | 2.476 | 107,954,176 |

**Memory coverage.** Simultaneous PSS sums were constant within each trial. Across trials the minimum, median, mean, P95 and maximum were 102.953, 103.207, 103.148, 103.280 and 103.280 MiB. RSS is diagnostic and can repeat shared pages. Sway exceeded its 60 MiB goal but stayed below the 100 MiB review point. Home remained below 20 MiB. The observed session alone stayed below 150 MiB. Positive matched PSS changes for logind, udev, D-Bus and the user manager are unknown. All four denied rollup access throughout the reference and desktop windows. Approximate RSS for those services was 8.98, 8.05, 5.58 and 11.29 MiB during D. None was substituted for PSS or added to the totals. The complete 150 MiB target, 250 MiB investigation threshold and strict decimal byte limit cannot be decided.

Estimated unavailable system RAM increased by 95.04–109.93 MiB relative to CLI. Cached memory rose from 1112.80 MiB in CLI to 1290.13–1291.80 MiB during D. Cache is partly reclaimable and overlaps other counters. At the delayed checks Shmem returned to 1,964 KiB every time. Available memory fluctuated, with no progressive rise in session PSS. The long gap from the original CLI and the additional running fwupd service limit system-wide attribution. Five cycles cannot exclude slower leaks.

**CPU accounting.** The five PID and start-time identities were continuous in every trial. Each had zero net own and waited-child ticks at 100 Hz. Minimum, median, mean, P95 and maximum interval CPU were therefore all zero at this resolution. Sum tick deltas before dividing by tick frequency and actual monotonic wall time. Percentages use one logical CPU, except system busy which uses all eight CPUs. No observer cost was subtracted. The selected background processes consumed 0.0500%, 0%, 0.0067%, 0% and 0% of one CPU respectively. This sample excludes unrelated processes outside the selected roles.

The automated D4 CPU screen returned UNVERIFIED because two system task stat reads failed at slot 52. All five desktop counters were present at every slot. Independent review also checked the local login scope's cumulative cgroup CPU, which includes the observer, shell, coordinator and short-lived descendants. D4 charged 2,865,292 microseconds in 300,000,426,777 nanoseconds. Even the entire scope used less than 1% of one CPU. The same unrounded check passed for every trial. This supports PASS for the desktop CPU gate under the observed process ownership boundary. Work escaping the scope would require separate attribution.

### Latency, cleanup and overhead

Times are milliseconds. IPC and focused Home run from invocation. Foot runs from the binding-equivalent request to a focused window with an idle foreground shell. Cleanup runs from confirmed exit to supervisor termination. Shell return is the conservative boot-clock upper bound including driver return. These are observable readiness proxies. Scanout and prompt appearance were not timed.

| Trial | IPC | Home | Foot | Cleanup | Shell ≤ | Observer CPU % | Peak RSS MiB | Observer extra ms |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| D1 | 1459.99 | 1515.20 | 55.48 | 76.91 | 91.32 | 0.9600 | 3.000 | 11.66 |
| D2 | 1455.86 | 1511.61 | 38.34 | 102.72 | 124.27 | 0.9533 | 3.016 | 11.49 |
| D3 | 1446.51 | 1502.97 | 51.67 | 76.88 | 90.17 | 0.9500 | 3.000 | 11.77 |
| D4 | 1460.64 | 1517.10 | 83.70 | 77.11 | 98.07 | 0.9600 | 3.016 | 11.33 |
| D5 | 1452.32 | 1508.23 | 64.04 | 77.23 | 104.17 | 0.9533 | 2.992 | 11.65 |
| Minimum | 1446.51 | 1502.97 | 38.34 | 76.88 | 90.17 | | | |
| Median | 1455.86 | 1511.61 | 55.48 | 77.11 | 98.07 | | | |
| Mean | 1455.06 | 1511.02 | 58.65 | 82.17 | 101.60 | | | |
| Maximum | 1460.64 | 1517.10 | 83.70 | 102.72 | 124.27 | | | |

The observer duration includes the last scheduled reads. The extra time is the difference from the system window. Its CPU exceeded the 0.5% development goal on every trial. Peak RSS stayed below 16 MiB and no observer survived. Startup and shutdown showed no progressive increase. All five supervisors exited with status 0 after the Sway IPC connection closed. All ten immediate and delayed checks found the original shell PID, start time, foreground group, TTY and terminal settings intact, a free reservation and no surviving measured identities, desktop processes, project paths or sockets. SSH remained connected and all 21 original services retained state, activation timestamps and restart counts. The later checks were at least 60 seconds after the initial checks. These observations cover normal exit only.

**GPU.** All D boundaries reported 1920×1080 at 120.002 Hz, scale 1. Sway mapped EGL and GLES libraries and exposed i915 clients. The exact backend was not logged. Across five unique DRM client IDs, summed resident system-region counters stayed at 64,796 KiB, including 33,792 KiB reported shared. Aliased buffers across clients prevent interpreting the sum as unique physical memory. No GPU bytes were added to PSS. Render, copy, video and enhancement engine counters showed no increase. Intel RC6 residency increased about 298.2 s per 300.2 s boundary window. The nouveau device's suspended time advanced across each window. Dedicated VRAM and per-application frame requests were unavailable. The observations show no sustained measured engine work.

The 140 files in the private final manifest passed SHA-256 checks. Independent reduction verified raw sample indices, CPU counters, PSS totals, timestamps and cleanup records. Prior sealed attempts and the separate SSH and audit records remain outside Git.

| Acceptance check | Status | Evidence |
|---|---|---|
| Additional mean idle RAM strictly below 300,000,000 bytes per trial | UNVERIFIED | Session PSS measured, matched shared-service PSS inaccessible |
| Combined mean idle CPU strictly below 1% of one logical CPU per trial | PASS | Zero measured session ticks and every full scope below 1% |
| Five independent complete cycles | PASS | Five valid 300-second windows after settling |
| Inactive desktop and normal exit cleanup | PASS | Ten clean observations and preserved shell, SSH and monitored services |
| Startup and shutdown optimization targets | PASS | All measured proxies within three seconds |
| Desktop CPU optimization target | PASS | All measured desktop rates ≤0.5% at tick resolution |
| Static rendering and dedicated GPU memory | UNVERIFIED | No engine counter growth, missing frame counts and dedicated VRAM |
| Observer CPU development goal | FAIL | 0.9500–0.9600% during D, above 0.5% |
| G5 resources | UNVERIFIED | Missing shared-service PSS prevents full RAM qualification |

Keep G5 open pending adequate matched service accounting. No desktop hard-limit breach was observed. No thresholds, application behavior or release scope changed.

## T13 shell foundation

On 2027-01-01 both locked workspace builds passed under Ubuntu 24.04.1 WSL2, stable Rust 1.101.0, x86_64 GNU. File sizes from `cargo build --workspace --release --locked` before packaging follow. The benchmark tool remains separate.

| Release executable | Bytes on disk |
|---|---:|
| desktop-session | 698,992 |
| workspace-shell | 1,292,064 |
| workspace-home | 2,768,912 |
| workspace-benchmark | 743,328 |

The optional process adds Wayland connection and protocol state, one thread and a shared 64-byte slot pool for four bytes of immutable ARGB8888 content. These are design dimensions. Actual memory includes page rounding, mapped code, compositor resources and buffers awaiting release. Up to eight surfaces share the pixel. Only the first commit with content on each surface requests a callback. The shell has no idle timer. The supervisor returns to an indefinite event wait after the single readiness deadline clears.

The simulated peer verified that duplicate configure and buffer release caused no further frame requests in brief static checks. This leaves physical frame activity, startup, shutdown, CPU, GPU and PSS unmeasured. The fixture cannot establish performance qualification.

Retain [§13](PROJECT_MASTER_SPECIFICATION.md#13-performance-budget). Investigate shell idle PSS above 15 MiB. Development targets for desktop, desktop with terminal and desktop with Home and terminal are ≤130, ≤150 and ≤170 MiB respectively. Home is mandatory at T13 and wallpaper and panel are absent. T21 must measure the complete session with attributable services and retain the strict per-trial limits below 300,000,000 bytes and below 1% of one logical CPU, zero surviving owned processes and no unnecessary continuous redraws.

## T14 Desktop Background

**Measured on 2027-01-01.** Ubuntu WSL2, stable Rust 1.101.0, x86_64 GNU, locked workspace release build. The separate 1,443,736-byte PNG is excluded from executable sizes.

| Executable | T13 bytes | T14 bytes | Change |
|---|---:|---:|---:|
| workspace-shell | 1,292,064 | 1,483,592 | +191,528 |
| desktop-session | 698,992 | 699,872 | +880 |
| workspace-home | 2,768,912 | 2,768,904 | −8 |
| workspace-benchmark | 743,328 | 743,328 | 0 |

An isolated socket peer configured the release shell at 1920×1080, acknowledged its first frame and held the shared memory descriptor. After 120 ms without new traffic, a single matched observation from `/proc/PID/smaps_rollup` gave 1,008 KiB PSS for missing-file graphite and 1,135 KiB with the PNG (+127 KiB). Peak RSS from `VmHWM` was 10,492 and 15,352 KiB respectively. Each transferred buffer occupied 8,294,400 bytes. Another 120 ms after release produced no new drawing requests. The peer verified exact solid pixels for missing, empty, unreadable, writable-by-others, symlinked, oversized and corrupt input.

The observed client PSS difference was below the 12 MiB investigation threshold. The client had already unmapped its buffer. These samples exclude compositor, GPU and service costs and cannot establish desktop attribution or idle compliance. Preserve the 15 MiB shell and 130/150/170 MiB session development targets above. Repeat the matched solid and image comparison under Sway with shared pages counted once at T21.

**Calculated storage.** Each committed XRGB8888 buffer costs four bytes per physical pixel plus slot alignment to 64 bytes. Both solid and PNG paths incur this cost. During resize a second buffer can overlap the first. Temporary source RGB occupies 4.50 MiB for the approved image, plus input, decoder state and a bounded column lookup. No source raster stays cached while idle.

| Physical pixels | One buffer, MiB | Placement |
|---|---:|---|
| 1280×720 | 3.52 | Fill |
| 1366×768 | 4.00 | Fill |
| 1920×1080 | 7.91 | Fill |
| 1920×1200 | 8.79 | Fill with side crop |
| 2560×1440 | 14.06 | Fill |
| 3440×1440 | 18.90 | Fit with graphite sides |
| 3840×2160 | 31.64 | Fill |

## T15 Top Panel and Taskbar

Development comparison on 2027-01-01 in Ubuntu WSL2, x86_64 GNU, stable Rust 1.101.0. Rebuilt an archive of main at 84fe169 and the T15 workspace with the same locked release command, compiler and GNU linker. Values are executable file bytes. The PNG remains separate.

| Binary | T14 | T15 | Change |
|---|---:|---:|---:|
| workspace-shell | 1,483,592 | 2,891,880 | +1,408,288 |
| desktop-session | 699,872 | 699,872 | 0 |
| workspace-home | 2,768,904 | 2,769,984 | +1,080 |
| workspace-benchmark | 743,328 | 743,328 | 0 |

The shell change includes input handling, text and graphics, JSON parsing and the panel. The CLI still has no registry dependencies. These figures do not isolate an individual crate.

Three paired launches used the same 1920x1080 Pixel Horizon asset in private directories and a simulated Wayland peer. For T15 a simulated IPC peer supplied one workspace with floating Home. No real seat or application was running. After the first wallpaper callback and panel commit where applicable, wait 120 ms with no new wire traffic and read the release client's smaps_rollup Pss and status VmHWM. Release the buffers and check for another 120 ms of idle traffic.

| Shell counter, KiB | T14 samples | T15 samples |
|---|---|---|
| PSS | 1123, 1131, 1108 | 2880, 2859, 2855 |
| Peak RSS | 15328, 15384, 15324 | 16064, 16028, 16140 |

Median client PSS rose from 1123 to 2859 KiB (+1736 KiB, about 1.70 MiB). The peer retained the backing files after the client unmapped them. The wallpaper remained 8,294,400 bytes. The additional panel buffer measured 245,760 bytes. No new draws followed release in those intervals.

Calculated panel storage is four bytes per physical pixel, aligned to 64 bytes per slot. At 1920 logical pixels wide and scale two, one 3840x64 buffer needs 983,040 bytes. Two panel slots can overlap until release. The shell keeps reusable font outlines and builds fresh immutable buffers on changes. No continuous frame callbacks or idle refresh timer.

The fixture excludes Sway, real input, GPU and service costs. It cannot establish physical composition, full desktop memory, idle CPU or the 130/150/170 MiB goals. Retain the 15 MiB shell investigation threshold and T21 accounting requirements.

## T16 Application Launcher

Development observations on 2027-01-02 in Ubuntu WSL2, x86_64 GNU. Built approved main 5feb0b7 and T16 with stable Rust 1.101.0, the same local GNU linker and cargo build --workspace --release --locked. Sizes are executable file bytes. The wallpaper remains a separate unchanged asset.

| Binary | T15a rebuild | T16 | Change |
|---|---:|---:|---:|
| workspace-shell | 2,887,272 | 3,175,624 | +288,352 |
| desktop-session | 700,992 | 812,376 | +111,384 |
| workspace-home | 2,765,760 | 2,770,160 | +4,400 |
| workspace-benchmark | 743,328 | 743,328 | 0 |

The [offline tests](DEVELOPMENT.md#t16-application-launcher) drove the release shell using simulated Wayland, input and Sway IPC peers. A 1280×720 output used scale one, a solid background and 512 temporary Desktop Entries referencing one harmless executable. Opening includes directory discovery, a pointer click, simulated configure and the first committed menu buffer. PSS comes from the client's smaps_rollup after idle wire checks. There was no new surface traffic during the 60 ms quiet checks.

| Stage | Client PSS, KiB | Time to menu commit, ms |
|---|---:|---:|
| Panel before first open | 3,309 | — |
| First open | 3,521 | 21.33 |
| First close | 3,521 | — |
| Second open | 3,565 | 28.23 |
| Second close | 3,565 | — |

Relative to the initial T16 process, the second open and second close each measured +256 KiB. Allocator retention can persist after object release. A separate warm renderer test with 512 matching localized names measured 3.87 ms for editing, filtering, sorting and drawing visible rows. These are individual development samples. They exclude real seat and presentation latency, compositor, GPU, supervisor, application costs and full icon themes.

Calculated storage for one maximum 380×492 logical ARGB slot is 747,840 bytes at scale one or 2,991,360 bytes at scale two. Two slots may overlap until release. The client drops each local mapping after commit. The transient PNG cache holds up to 24 images of 128×128×4 bytes (1.5 MiB of pixels). Localized text may retain up to 4 MiB of font input plus bounded outlines until dismissal. An open menu at high scale can exceed the investigation target.

The 2 MiB closed and 8 MiB open incremental goals still need a paired baseline. The 100 ms warm-open and 50 ms search targets need representative native trials. Desktop totals of 130/150/170 MiB PSS remain unqualified. Formal qualification belongs to T21.

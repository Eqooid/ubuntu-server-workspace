# CLI performance baseline

## Purpose and scope

T03 records host activity before graphical provisioning. The server continues booting to a shell and existing workloads stay running. The [T02 audit](ENVIRONMENT_AUDIT.md) inventories capabilities. This tool measures system-wide behavior over time and gives limited process attribution. It cannot establish incremental desktop cost or qualify a release.

## Architecture and execution

`tools/workspace-benchmark` is a standalone standard-library Rust executable. Keeping it outside `desktop-session` prevents sampling, inventory commands and report I/O from entering the production path. It exits after one profile. Use an ordinary user on Linux with procfs and a trusted, user-owned checkout on a Linux filesystem.

```sh
cargo build --release -p workspace-benchmark
./scripts/benchmark.sh --help
./scripts/benchmark.sh --quick
./scripts/benchmark.sh --standard
./scripts/benchmark.sh --baseline
```

The Bash launcher resolves the repository root and runs a locked, offline release build for the benchmark binary only. It requires installed stable Rust, Cargo and a linker. Use `bash scripts/benchmark.sh --quick` if the executable bit is absent. Cargo exits before Bash replaces itself with the executable from the successful build's compiler-artifact message. This keeps Cargo outside the sampling window and preserves arguments and exit codes.

Cargo selects the actual target directory and target, including `CARGO_TARGET_DIR`, `CARGO_BUILD_TARGET` and Cargo configuration. The launcher accepts a single directly runnable Linux binary with an absolute, unescaped path, including spaces. Ambiguous artifacts, JSON-escaped paths and unsupported message layouts fail without guessing an older path. Cross-target runners are unsupported. Use a trusted build tree and avoid concurrent replacement. For reference runs, execute the verified release binary directly after stabilization, for example `./target/release/workspace-benchmark --quick` with default native settings.

### Report selection

The launcher works from the repository root. Direct execution uses the caller's working directory. The tool prints its chosen run path before sampling. Only the repository root's `benchmark-results/` has the project's Git ignore rule.

1. Prefer `./benchmark-results/` when the effective user owns the working directory and neither group nor others can write there. An existing unsafe local results path, file or symlink stops the run.
2. For an unsuitable working directory, including an Ubuntu checkout with mode 0775 and umask 0002, the tool announces fallback. It prefers `$XDG_STATE_HOME/ubuntu-server-workspace/benchmark-results/` with a suitable absolute state root. Missing, empty, relative or unsafe state settings lead to `$HOME/.local/state/ubuntu-server-workspace/benchmark-results/`. HOME must be absolute and cannot be the filesystem root.
3. Reject parent traversal and symlinks. State ancestors must be root-owned or user-owned. A root-owned sticky directory may protect an existing private subtree. The tool never creates a child directly in that shared directory. General user directories may be readable by others. Group write is allowed only on user-owned state ancestors with the effective group verified as a same-name local private group with no other listed members or primary users.
4. Application and results directories must be user-owned and private (0700). New directories use 0700 and report files use 0600. Existing permissions stay unchanged. Unsafe application paths, permission failures, storage errors or unavailable secure storage stop the run. A write failure never redirects evidence to another location.

| Option | Seconds | Expected one-second intervals | Use |
|---|---:|---:|---|
| `--quick` | 15 | 15 | Verify collection and reports |
| `--standard` | 60 | 60 | Development comparisons |
| `--baseline` | 300 | 300 | Pre-graphical reference candidate |

No arguments, `-h` or `--help` display usage. `-V` and `--version` show the package version. Exit 0 means informational success or complete mandatory samples, including qualified runs. Exit 1 indicates execution, measurement or output failure. Exit 2 means invalid or extra options. Informational and rejected arguments create no reports.

## Preconditions and reproducibility

1. Record `git rev-parse HEAD`, local changes, `rustc -Vv`, `cargo -V`, target and build flags. Compile first and allow compilation activity to settle. For reference runs use the already built release binary. The recorded Git HEAD belongs to the working directory and cannot identify local edits or prove binary provenance.
2. Record OS, kernel, virtualization, allocated and visible resources, display, acceleration, drivers, installed packages, host load, service state and unrelated workloads privately. Keep the same VM hardware, terminal conditions and host workload across runs. Preserve existing services. The development VM already has workloads.
3. Verify CLI boot and check for graphical activity. Baseline mode declines below 120 seconds of uptime and reports the remaining wait. Unknown uptime disqualifies reference status. Quick and standard can run earlier.
4. Review shell display hints, the display manager and aggregate logind session types before and after. A confirmed missing unit or inactive manager, zero visible graphical sessions, no shell hint and at least 120 seconds of verified uptime allow consideration of a complete, timely release-build baseline outside WSL. Unregistered sessions, activity between snapshots and other namespaces can remain invisible. Confirm the pre-provisioning condition manually.
5. Repeat under matched conditions. Retain all three files per run, including failures and outliers. Compare raw coverage, means and distributions. Keep WSL, guest and physical evidence separate.

## Timing, CPU and scheduler

A starting snapshot establishes counters without contributing a row. Deadlines use monotonic `Instant` offsets from one origin. A wake crossing multiple seconds yields one real interval, assigned to the latest due slot up to the requested end. Passed slots are skipped. Index gaps and the expected count identify misses. Delay over 100 ms relative to the assigned deadline is flagged. No extra collection period compensates for losses. Unix seconds describe start time only.

Use adjacent aggregate `/proc/stat` differences. User includes nice. System includes IRQ and softirq. Busy equals user plus system under those definitions. Total equals busy plus idle, iowait and hypervisor steal. Each percentage is 100 times that category's delta divided by total delta. Guest and guest_nice are already included. Absent trailing categories contribute no observed ticks, with absent wait and steal shown as missing. Compare like field sets. I/O wait accounting can decrease and cannot reliably quantify device use.

Reject malformed required counters, changed CPU lists or field counts, decreases in counted fields, overflow and zero totals. Recover on the next usable adjacent pair. A valid row requires CPU utilization and consistent MemTotal, MemFree and MemAvailable. Any invalid or skipped mandatory interval leaves the run incomplete. Optional observations can still be used independently.

Context switches per second use the nondecreasing `ctxt` difference divided by actual elapsed seconds. Runnable and blocked values are instantaneous system counts. The aggregate CPU figure uses summed busy deltas divided by summed total deltas. The aggregate switch rate uses summed switches divided by covered seconds. Each uses its own usable intervals. Whole-system percentages use total capacity, unlike the one-logical-CPU session budget.

## Memory

Linux `/proc/meminfo` labels binary KiB as `kB`. Divide by 1024 for MiB. MemTotal is visible RAM. MemFree is currently unused. MemAvailable estimates capacity available without swapping, including reclaimable cache. MemTotal minus MemAvailable estimates unavailable memory. It cannot identify process consumption. Buffers, Cached, SReclaimable and Shmem provide context and can overlap. Never sum them to estimate usage.

SwapUsed equals SwapTotal minus SwapFree. Confirmed zero capacity is valid. Missing capacity stays unknown. Invalid units, malformed values and free or available counters exceeding their totals leave affected fields unavailable.

## Processes, storage and services

Every fifth slot enumerate visible numeric procfs entries and sum readable Threads fields from status. Process count includes candidates that vanish during inspection. Any missing Threads field suppresses the thread sum. Permission failures, disappeared paths and other unavailable metadata are counted separately. Visibility depends on namespaces, access and process churn. PID reuse can race a snapshot.

Only the before and after inventories aggregate VmRSS from status and Pss from smaps_rollup. RSS counts resident shared pages repeatedly. PSS apportions shared pages. Each sum has its own readable count. Fully inspected requires threads and both memory fields. An empty coverage set has no sum. Never add RSS to PSS or either to system usage. Future session attribution requires project-owned processes and attributable shared-service PSS changes.

At both boundaries GNU df reports root filesystem type, total and available capacity. Device activity stays unavailable because backing-device mapping is unverified. A batched systemctl query checks Docker, containerd, SSH service and socket, logind, ModemManager, udisks2 and the display manager. Active Docker alone says nothing about running containers. External queries use fixed arguments and GNU timeout with three seconds plus one second of termination grace. Missing timeout skips those queries. Results can be active, inactive, failed, missing, denied, unavailable or unknown.

## Observer overhead

Observer CPU equals 100 times the difference in self stat user plus system ticks divided by `getconf CLK_TCK` and the observer's own monotonic elapsed seconds. No processor-count division applies. Missing ticks, rollback, invalid elapsed time or unknown frequency leave CPU unavailable. Tick granularity can produce measured zeros.

Compilation and initial environment inventory finish first. Observer timing begins immediately before the initial system snapshot. System deadlines and CSV elapsed and interval times follow the system CPU snapshots. Each observer interval ends after the corresponding memory, RSS and scheduled process reads. Total observer CPU uses the initial reading and the last such endpoint, including the final five-second inventory. The summary reports this duration separately. Post-window environment inventory, report formatting and writes remain outside observer CPU. No child runs inside the sample loop. Child CPU is excluded and no overhead is subtracted from system measurements.

VmRSS is sampled each interval. VmHWM is the process high-water mark through the observation point, including setup but excluding subsequent report formatting. Boundary snapshots also include observer PSS. Development goals are mean observer CPU at most 0.5% of one logical CPU, peak RSS at most 16 MiB and no surviving observer after exit. Verify exit independently.

## Statistics and output formats

Each metric uses finite observed values only. Tables give valid and missing counts against scheduled observations, minimum, maximum, arithmetic mean, median and nearest-rank P95. Sort ascending. Median uses the middle value or midpoint of the central pair. P95 uses one-based rank `ceil(0.95 × n)`. Keep all outliers. Arithmetic means give each observation equal weight. Use the counter and time aggregates above for uneven intervals.

Each run reserves `benchmark-results/<Unix-nanoseconds>-<suffix>/`. The directory ID precedes inventory. Samples stay in memory until the window closes, up to 300 rows. Interruption can lose buffered data. Never interpret an absent final summary or a pending file alone as success.

- `summary.md` records classification, timing, quality counts, statistics, boundary coverage, overhead, limitations and reproduction links. Check Complete, Complete (qualified) or Incomplete before comparing.
- `environment.txt` records sanitized platform and build metadata, start time, boot and graphics evidence, boundary inventories and limitations. Standard Cargo profiles are identified by debug assertions.
- `samples.csv` contains one numeric row per observed interval in the following order. Decimal point is locale independent. Empty cells mean unavailable or unscheduled. Zero is an observation.

| Columns in order | Units and meaning |
|---|---|
| `sample_index`, `elapsed_ms`, `interval_ms` | One-based deadline, monotonic elapsed and interval milliseconds |
| `cpu_busy_pct`, `cpu_idle_pct`, `cpu_user_pct`, `cpu_system_pct`, `cpu_iowait_pct`, `cpu_steal_pct` | Percent of observed system ticks |
| `mem_total_kib`, `mem_free_kib`, `mem_available_kib`, `buffers_kib`, `cached_kib`, `sreclaimable_kib`, `shmem_kib` | System memory in KiB |
| `swap_total_kib`, `swap_free_kib`, `swap_used_kib`, `memory_unavailable_estimate_kib` | Swap and estimated unavailable RAM in KiB |
| `context_switches_per_sec`, `runnable_processes`, `blocked_processes` | Switch rate and scheduler counts |
| `process_count`, `thread_count`, `inaccessible_count`, `disappeared_count`, `unavailable_count` | Five-second visible inventory, denied, gone and other failures |
| `observer_rss_kib`, `observer_cpu_pct` | Resident KiB and percent of one CPU |
| `cpu_busy_ticks`, `cpu_total_ticks`, `valid` | System interval deltas and mandatory validity flag (1 valid, 0 invalid) |

## Formal release methodology

Follow [specification §§13 and 18.2](PROJECT_MASTER_SPECIFICATION.md). Capture the pre-graphical CLI baseline and repeat after installation to isolate provisioning cost. Wait at least 120 seconds after boot and measure each CLI condition for 300 seconds. Later measure compositor alone, controller with compositor, Rust client added and complete session with one idle terminal. Allow 60 seconds to settle per graphical condition and sample idle activity for 300 seconds. Keep renderer, resolution, refresh and content fixed.

Repeat at least five independent full cycles. Retain minimum, median, maximum, each run's means, peaks, missing observations, anomalies and limitations. Measure startup, terminal launch and shutdown separately. Check owned processes and files immediately after exit and again after 60 seconds. Apply [performance gates](PERFORMANCE.md) per valid run. Separate physical and VM findings. T03 provides development measurements only.

## Security and privacy

Use an ordinary account. The utility performs no provisioning, service control, uploads or workload changes. Reports omit host and user names, addresses, process identifiers, command lines and environment dumps. Review locally before sharing because configuration details can still identify a system. The terminal path can include a home directory. Files use exclusive creation. The final summary is published by hard link after syncing all three files. Existing reports remain intact.

Protection assumes trusted root, the invoking account, normal Linux filesystem permissions and locally managed groups. Private-group checks use local passwd and group records. They cannot establish membership from external directories or detect stale group credentials. Use non-group-writable state ancestors on such systems. Safe Rust checks each component before descent, but path checks and later filesystem operations are separate. An actor able to replace a validated ancestor concurrently could race them. Keep the checkout, build inputs and state tree trusted.

## Troubleshooting

| Symptom | Action |
|---|---|
| Unsupported OS or missing procfs | Use Linux with readable /proc/stat, /proc/meminfo and /proc/self. Help and version work independently. |
| Optional data missing | Check availability of timeout, getconf, df, Git, systemctl and systemd-detect-virt. Unavailable systemd leaves service state uncertain. |
| Restricted processes or missing PSS | Review readable counts, kernel support and access limits. Keep partial evidence without elevation. |
| Low uptime or graphical hints | Retry after the reported wait. Review console and active workloads without stopping services. |
| Output failure | Check the selected path, free space, hard-link support and permissions. Review links or existing unsafe paths before retrying. For a shared checkout use a trusted private Linux state location. |
| Collision or interruption | Keep old evidence. A fresh run tries up to 100 suffixes. Retry later if exhausted. |
| Invalid options or launcher permission | Pass one documented flag. Use Bash fallback and verify [Git executable mode](DEVELOPMENT.md). |

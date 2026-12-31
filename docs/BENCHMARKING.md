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

## T11 native series

The [console driver](../tools/workspace-benchmark/native/driver.sh) is an unqualified development tool. See the [current status](PERFORMANCE.md#t11-native-qualification). It requires an ordinary user, an interactive foreground physical Bash login with job control, Python 3.12 standard library, the existing Ubuntu utilities and an independent recovery path. The Rust observer remains separate from the desktop. No installation, settings changes or permanent observer are involved.

### Preparation

Verify clean checkouts, the approved base revision, the physical machine, recovery SSH and the alternate VT. Record the CPU topology, power, workload, driver and available counters. Check for maintenance, competing displays and changed service state. Let transient activity settle naturally. Never change system conditions to improve a result. Run the [workspace checks](DEVELOPMENT.md#workflow-and-local-verification) and the following from the native checkout. The historical build uses a fresh output directory. Stop if it already exists and verify the earlier build separately.

```bash
python3 -B -m unittest discover -s tools/workspace-benchmark/native
bash -n tools/workspace-benchmark/native/driver.sh
(
  set -eu -o pipefail
  umask 077
  history_dir=$(mktemp -d "$HOME/t11-source.XXXXXXXX")
  git archive 244f5c6f57015dc1ede1cccadfae7522d1068bf1 | tar -x -C "$history_dir"
  mkdir target/t11-t09
  cargo build --manifest-path "$history_dir/Cargo.toml" --target-dir "$PWD/target/t11-t09" \
    --offline --release --locked -p desktop-session
  cargo build --workspace --release --locked --offline
  python3 -I -B tools/workspace-benchmark/native/console.py prepare
)
```

Preparation prints a new private series directory under the home directory. Confirm the environment file exists and verify revision, hashes, package versions, storage, display conditions and absence of build overrides before using it. Keep the source archive extraction and all private evidence outside Git. Only preparation and observation may use SSH.

### Local operation

From the original foreground physical Bash shell, source the driver with the absolute series directory. A private `~/t11.sh` can contain this single source command with both paths filled in. **Source** that helper with `. ~/t11.sh` so the interactive shell regains the foreground between launches. Running it as a child Bash would measure recovery to that wrapper.

```bash
source tools/workspace-benchmark/native/driver.sh "$series"
```

Use a disposable console with no unsaved work. Keep hands off the keyboard and pointer during collection. Allow about an hour. Monitor SSH separately at cycle boundaries and preserve connection results privately. A running SSH unit alone cannot prove connectivity. The local run does not depend on the monitoring connection.

1. Wait for at least 120 seconds of uptime. Collect one 300-second installed CLI reference. Verify the before and after session inventory, headless state and workload match. Compare with preserved NV01 only as historical context.
2. Run A with the existing standalone Sway experiment and B with the isolated T09 supervisor. Neither requests a terminal. Both use the same 60-second settling and 300-second idle windows as the complete desktop.
3. Start five independent release sessions. Include the extra Home-only window C before opening Foot in D1. For D1–D5 send the production binding's literal display request through the owned compositor. The supervisor opens one normal Foot and shell. Settle 60 seconds and sample 300 seconds. The same 300-second CLI reference applies across the series only while matched. Compare each pre-launch service, memory and console snapshot and inspect drift.
4. Verify the disposable focused Foot, idle foreground shell and window count. Enter and verify the confirmation mode before sending the normal Sway exit command. These IPC requests exercise controlled shutdown. They do not verify the physical shortcut, warning rendering or human interaction. Unexpected clients, failed ownership checks or a remaining live session require manual inspection. Use the [normal recovery instructions](../README.md#shutdown-and-recovery). Never send signals by name or delete stale runtime entries.
5. Bash checks its foreground process group on return. Compare the original shell PID and start time, session, TTY, settings, process identities, runtime entries, reservation and monitored service state immediately and again after 60 seconds. Review service changes, SSH connectivity and any inaccessible evidence independently. Inspect `events.json`, both snapshots and the exit status. A stopped series requires review before any further trial. The driver refuses to reuse a series. Never automatically repeat completed windows.

If standalone A fails after a verified CLI, keep the sealed originals. After checking the manifest, matching binary hashes, original shell, service identities, display conditions and cleanup, prepare a **new** directory. Copy only the private CLI and cycle-CLI records into it with their original permissions. Record their provenance and limitations. An explicit second argument `A` to the sourced driver starts with standalone Sway. It refuses a sealed directory or an existing A attempt. Do not resume across reboots, changed shell identities or an unmatched baseline.

If A finished sampling but the driver failed while handling exit, independently verify the full A window, absence of residue and the delayed cleanup observation. Preserve the failed exit record and explicitly label any missing checks. The same procedure with copies of A and cycle-A including the later observation and a second argument `B` resumes at the isolated T09 supervisor. This cannot repair a missed exit status or immediate check.

The first IPC query allows ten seconds for cold compositor initialization. A failed readiness probe records the error and attempts a normal exit only for a verified empty compositor. Sway can close IPC before replying to the exit command. Only that command permits a closed connection after transmission. The driver records this separately, requires termination of the owned child within ten seconds and checks its exit status and cleanup. A failed run still requires independent checks. The service comparison follows the original CLI set, including restart counts and activation times. Additional running services are recorded separately for review.

When a completed C window precedes an interrupted terminal launch, preserve the entire attempt and verify normal recovery. In a new prepared series copy the verified CLI, A, B and C evidence. Include the failed launch record, C graphics snapshots and independent immediate and delayed checks under cycle-C. Use the second argument `D1` for five fresh cycles. The first skips the retained 300-s Home observation. Each still requires focused Home and a newly launched Foot. Because the supervisor connects the inherited Wayland socket, Sway can identify the supervisor as the window peer. The helper independently resolves the single Foot child by executable, verifies a focused Foot view with a matching peer and checks the foreground account shell and both process start times.

### Attribution and review

The driver runs the same release observer with `--native=0` for installed CLI or `--native=PID` for an owned supervisor or standalone Sway. Each condition contains an exclusive `benchmark-results/` run with the standard reports and private `native.csv`. Slot zero establishes counters. One scan per scheduled sample follows the existing system deadlines. The scan records elapsed nanoseconds, PID, start ticks, parent, own and waited CPU ticks, rollup PSS and RSS, scan errors, scope CPU microseconds where available and swap page counters. Limits are 8,192 parsed tasks, 64 recorded processes per scan and 64 ancestry steps. Inspect any incomplete scan, skipped sample, unreadable task or changed identity before interpreting a result.

The [offline reducer](../tools/workspace-benchmark/native/analysis.py) checks identity continuity. It sums user and system ticks for each live descendant and separate waited-child deltas, then divides by actual scan time and CLK_TCK. It does not divide by processor count. Changing membership invalidates the aggregate rate. Children that escape ancestry or are never waited can evade procfs. Check the local cgroup CPU delta for unexplained activity. It also includes the shell, observer and coordinator. Never add it to process CPU. Background roles are a selected workload sample. System CPU includes all activity.

Sum simultaneous session PSS once. Add each positive difference between matched service mean PSS values. Candidate processes include logind, udev, D-Bus and user managers. Review actual attribution and any additional helpers. Missing, replaced or inaccessible services leave coverage unresolved. An observed sum can be a lower bound. When rollup RSS is inaccessible the diagnostic column uses approximate VmRSS from status. Never add RSS, system memory estimates or DRM shared buffers to PSS. Inspect the session peak separately. Compare exact fractions before presentation rounding. Automated screens in `results.json` are provisional pending review of coverage and anomalies.

Timing starts before process creation. Monotonic endpoints are the verified IPC reply, supervisor ready message after the Home frame callback, focused Home in the Sway tree, focused Foot with a sleeping foreground shell, and process exit after confirmed shutdown. Probes can add scheduling and polling delay. These are usability proxies. The Bash return bound uses boot-relative time and the next centisecond above the first shell uptime read. It includes helper return overhead. Inspect suspend or clock anomalies. None of these events establishes actual scanout.

Review mode and refresh at both boundaries, mapped libraries and DRM fdinfo. Deduplicate DRM client IDs before comparing counters. Library mappings alone cannot prove the renderer, and engine activity cannot count application frame requests. Report unavailable metrics explicitly. The standard observer figures include native scans. They exclude the blocked Python coordinator, boundary commands and offline reduction. Keep their effects in system results.

Verify `SHA256SUMS` from inside the series with `sha256sum -c SHA256SUMS`. Missing files, a failed seal or a partial set of windows cannot qualify a series. Review per-cycle files and `aggregate.json` before publishing sanitized results. Preserve all earlier runs and anomalies.

## Security and privacy

Use an ordinary account. The observer performs no provisioning, service control, uploads or workload changes. T03 reports omit host and user names, addresses, process identifiers, command lines and environment dumps. T11 private evidence includes process identities, services, device counters and local paths. Never publish the raw files. Review locally before sharing because configuration details can still identify a system. The terminal path can include a home directory. Files use exclusive creation. The final summary is published by hard link after syncing the observer reports. Existing reports remain intact.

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

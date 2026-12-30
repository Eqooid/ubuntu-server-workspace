# T05 — Standalone Sway experiment

## T05 and NV01 decisions

The owner conditionally accepted T05.8. One supervised
VirtualBox session demonstrated visible output and return to the CLI with
Pixman. The owner also conditionally
accepted NV01 after two standalone sessions on physical Intel hardware. Sway
remains the leading compositor candidate. Release qualification remains open.

Separately approved work may proceed on non-graphical architecture, Rust core
functionality, CLI behavior, readiness diagnostics and testable lifecycle logic.
The T06 CLI handled help, version, read-only readiness checks and errors.
The [T07 launcher](ARCHITECTURE.md#t07-foreground-session) embeds this experiment's
configuration. Its native verification is separate from the evidence below.

| Work | Disposition |
|---|---|
| T05.1 Recovery preparation | Accepted |
| T05.2 Minimal Sway provisioning | Accepted |
| T05.3 Installed CLI and graphical performance qualification | VM attempts diagnostic only. See NV01 for standalone results |
| T05.4 Isolated Sway configuration | Accepted for this limited experiment |
| T05.4a Pixman validation | Accepted for the tested environment |
| T05.5 First controlled Sway launch | Accepted with observations |
| T05.6 Runtime cleanup and headless recovery | Accepted with documented limitations |
| T05.6a Controlled repeatability and cleanup | VM repeat paused before launch. Two physical sessions recorded under NV01 |
| T05.7 Experiment documentation | Pending independent review |
| T05.8 Conditional closure review | Conditionally accepted by the project owner. Outstanding qualification requirements remain mandatory |
| T06 Runtime readiness diagnostics | Implementation authorized. Review and native verification pending |
| NV01 Native Linux hardware qualification | Conditionally accepted by the project owner. Outstanding checks remain mandatory |

## Historical VirtualBox evidence and environment

T05.7 verified the committed configuration and implementation boundaries in the
repository. Sources for the VirtualBox trial include the owner's
console observations, guest measurements, the earlier private Sway log review,
T05.6 SSH inspection and subsequent owner-supplied incident records. T05.7
did not access the VM or reproduce the trial. Guest observations apply only
to this virtualized environment.

| Component | Reported configuration |
|---|---|
| Host | Windows 11, AMD Ryzen 5 5600H, 16 GB physical RAM, Oracle VirtualBox 7.2.4 |
| Guest | Ubuntu Server 24.04.5 LTS, Linux 6.8.0-155-generic, x86_64 (amd64), BIOS |
| Resources | Four logical CPUs, 4096 MiB allocated RAM, about 3915 MiB visible, swap disabled, approximately 25 GiB virtual disk, ext4 |
| Display | One virtual monitor, VBoxSVGA, 16 MiB VRAM, 3D acceleration disabled |
| Graphics | vboxvideo, DRM primary device `/dev/dri/card0`, no render node observed |
| Existing services | systemd-logind, SSH, Docker and containerd |

The CLI boot workflow worked. Earlier independent inspection confirmed local
`tty1` on `seat0`. The default systemd target was `graphical.target`. That target
alone does not establish a graphical desktop. No active display manager was observed.

### Recovery and provisioning

Preparation included a powered-off VirtualBox recovery snapshot verified before
the experiment, independent SSH access, console keyboard access and successful
alternate TTY login and return. The owner preserved private evidence, inventoried
packages and services before installation, simulated the transaction and controlled
installation. Restoration was never tested. Restoring could discard newer guest
evidence and workloads and requires separate authorization.

The [T04 dependency review](DEPENDENCY_REVIEW.md) details the selection with
recommended packages disabled. The reviewed transaction comprised Sway
`1.9-1build2` and 53 additional dependencies, 54 new packages in total, with
no proposed upgrades, downgrades or removals. The tested stack included
`libwlroots12t64 0.17.1-2.1build1` and `libpixman-1-0 0.42.2-1build1`.
Package metadata estimated 43.405 MiB of archives and 191.925 MiB installed.
Actual filesystem consumption was not measured by that simulation.

The transaction introduced no desktop environment, display manager or terminal
emulator. It selected neither XWayland nor a seatd daemon. X11 client libraries
do not imply a running X server. The installed swaybg helper stayed disabled.
The Rust application gained no graphical dependencies or installation automation.

## Configuration and renderer decision

At revision `615b2c7597bed4557e857f26bb9d938665aff7ca`, the explicitly selected
[configuration](../experiments/sway/config) has Git blob
`f7852e656d370ac77be4ff323fc11639e6916df8`. It disables swaynag, swaybg and
XWayland. It imports no configuration, runs no startup commands and requests no
service activation. There are no panels, terminal, launcher, background manager
or desktop application clients.

Both Super+Shift+E and Ctrl+Alt+Shift+Q invoke built-in `exit` directly.
This applies only to the disposable experiment. Production shutdown policy
remains open. The owner approved an unstyled empty output to avoid a background
helper. The temporary exception leaves Minimal Industrial and Graphite & Steel
Blue unchanged.

Automatic validation reported `EGL_BAD_PARAMETER` on VirtualBox PCI device
`80ee:beef`. wlroots detected software rendering. EGL context creation and
GLES2 renderer initialization failed. The original exit status was not recorded.
Those diagnostics do not establish a configuration parser rejection.

The owner separately approved process-local Pixman validation, which returned
0, and Pixman for the first graphical launch. No permanent override was added.
Automatic selection failed in this guest. Production fallback policy remains open.

**Historical command only.** The owner ran the following from the reviewed
repository root with output redirected to a private log. Reuse requires fresh
authorization and supervision at an eligible local console. Never launch over
SSH or as root. The [original procedure](../experiments/sway/README.md) records
the safeguards. The VM trial will not be repeated.

```sh
WLR_RENDERER=pixman /usr/bin/sway -d -c experiments/sway/config
```

## First controlled session · 2026-12-28 UTC

An ordinary user launched Sway from active local `tty1` on `seat0`. The private
log review reported about 130 seconds of runtime. libseat used logind after
an unsuccessful seatd probe. Pixman rendered through the atomic DRM backend
on `/dev/dri/card0` with vboxvideo and a DRM dumb allocator. VGA-1 selected
632x479 at 59.932 Hz. The advertised 1920x1080 mode was never tested as active.
Refresh rate provides no measured frame rate.

The owner saw the display and a moving pointer with slight intermittent
stuttering. Switching to tty2 and returning to tty1 worked. The log recorded
DRM pause and resume. Independent SSH remained responsive. The owner confirmed
that Ctrl+Alt+Shift+Q exited Sway with status 0 and the local CLI worked.
Super+Shift+E was registered but keyboard delivery was untested in the VM.

Debug messages showed cursor format and buffer failures followed by software
cursor fallback. The scheduling priority request also failed. Neither finding
establishes the cause of stuttering. The short empty session establishes no
application compatibility, physical acceleration or long-duration stability.

## Lifecycle and server continuity

The first three observation periods come from the owner's checks and the
earlier log review. The last comes from independent T05.6 SSH checks about
18–21 minutes after shutdown. Targeted helpers included swaybg, swaynag,
XWayland, Xorg, Foot and seatd.

| Resource | Before launch | Active | Immediate exit | Delayed |
|---|---|---|---|---|
| Sway | Absent | Running | Absent | Absent |
| Targeted graphical helpers | None seen | None seen | None seen | None seen |
| Wayland listener | Absent | Active | Absent | Absent |
| Sway IPC listener | Absent | Active | Absent | Absent |
| Runtime artifacts | Inactive socket and lock file | Live socket paths, inode reuse unknown | None matching | None matching |
| DRM and input holders | None reported | DRM and libinput in use, full inventory unknown | None reported | No visible experiment holder |
| Console | tty1 shell | Graphics, tty2 round trip | Working CLI | tty1 foreground |
| SSH | Active | Responsive | Active | Fresh connections succeeded |
| Docker | Active | Active | Active | Active |
| containerd | Active | Active | Active | Active |
| systemd-logind | Active | Active | Active | Active |
| Independent application health | Unknown | Unknown | Unknown | Unknown |

After earlier validation, `wayland-1` and `wayland-1.lock` existed without an
observed listener or active lock. Their origin remains uncertain. Both paths
disappeared after controlled shutdown without manual cleanup. No subsequent
matching compositor, helper, listener or visible experiment device holder was
found. Ordinary-user process, descriptor and journal access was restricted.
These checks cannot establish exhaustive system-wide release or exclude
unseen kernel faults.

The post-exit Bash process belonged to the original tty1 session and started
before launch. This supports continuity, but the pre-launch PID was never
recorded. Exact PID equality and the original +60-second observation are
missing. The delayed checks cannot supply either. T05.6a stopped before
launch, leaving only one graphical trial.

Service activation timestamps predated the trial and support continuity at
the inspection boundaries. They cannot prove uninterrupted availability.
T05.6 lacked ordinary-user Docker socket access. A later owner-operated
preflight found one running healthy container before the proposed repeat.
That finding cannot establish application continuity during T05.5.

## VirtualBox timing incidents and performance

Earlier records showed repeated virtual time catch-up warnings, guest
clocksource warning intervals and incomplete benchmark collections.
VirtualBox initialized its NEM fallback with direct AMD-V unavailable.
The Windows hypervisor was present and virtualization-based security active.

| Guest warning, UTC | Guest diagnostics | Corresponding VirtualBox heartbeat interruption |
|---|---|---|
| 2026-12-29 00:41:25 | CPU #2 soft lockup for 40 seconds, watchdog named containerd | About 41.81 seconds |
| 2026-12-29 00:44:44 | CPU #2 soft lockup for 62 seconds, watchdog named systemd-journald, RCU stall and kernel-thread starvation | About 63.97 seconds |

The spacing and duration of the two incidents strongly correlate guest and
host records. The cause remains unproven. A watchdog task name does not
identify the cause. Catch-up intervals cannot establish continuous freezes.
No OOM kill was established. The owner stopped VirtualBox troubleshooting
and deferred further qualification to physical Linux hardware.

The two T05.3 installed CLI attempts produced 292/300 and 277/300 valid samples.
Both are diagnostic only. T03 remains the approved historical pre-graphical VM
reference. Comparing that VM to a native machine cannot demonstrate a code
optimization. Installed CLI qualification, graphical idle behavior, CPU overhead,
RAM and PSS budgets, startup and shutdown performance, acceleration and
long-duration stability remain unqualified in the VM.

## Architecture and trust boundaries

Preserve manual, headless-first operation and the [existing Wayland compositor boundary](ARCHITECTURE.md). Sway remains a candidate and Pixman a demonstrated
software option. Neither final compositor selection nor a production renderer
default follows from this trial. Keep server workloads independent. Introduce
no embedded compositor, permanent graphical daemon, display manager, background
activation, automatic repair or escalation, runtime cloud dependency or additional
production dependencies.

T02 and T05 showed why DRM permissions alone cannot establish eligibility.
Readiness diagnostics independently check local session identity,
foreground VT, seat association, remote status, ownership, private runtime
directory and conflicts. The checkout included group-writable directories
and configuration. Before automated launch, establish trusted ownership,
group membership and write access throughout the path under the
[security boundaries](SECURITY.md).

## VirtualBox findings register

| ID | Finding | Classification |
|---|---|---|
| F01 | Inactive Wayland paths disappeared without intervention | Resolved for the observed session |
| F02 | Intermittent pointer stutter | Non-blocking observation |
| F03 | Low selected display resolution | Non-blocking observation |
| F04 | Cursor buffer failures and software fallback | Non-blocking observation |
| F05 | Scheduling priority request failed | Non-blocking observation |
| F06 | Pre-launch PID missing | Deferred verification |
| F07 | Original +60-second observation missing | Deferred verification |
| F08 | Super+Shift+E delivery untested | Deferred verification |
| F09 | Limited device and journal visibility | Deferred verification |
| F10 | Historical application continuity unknown | Deferred verification |
| F11 | Virtual timing instability and incomplete collections | Environment blocker |
| F12 | Repeated kernel soft lockups and heartbeat interruptions | Environment blocker |
| F13 | Installed CLI and graphical performance unqualified | Deferred verification |
| F14 | Group-writable experiment checkout | Future architecture consideration |
| F15 | Automatic renderer initialization failed in the guest | Deferred verification |

## NV01 — Native Linux Hardware Qualification

**Conditionally accepted by the project owner for standalone Sway.** All NV01
items still require physical evidence before release. VirtualBox results cannot
fill gaps. Check unresolved behavior before work that depends on it. This
decision authorizes no further provisioning or system changes.

The physical host ran Ubuntu Server 24.04.5 LTS with kernel `6.8.0-139-generic`,
an Intel Core i5-10300H and 8 GB of physical RAM. Intel UHD Graphics used
`i915` with a DRM render node available. Installing Sway `1.9-1build2` added
54 packages, upgraded two approved X11 client libraries and removed none.
No display manager or full desktop environment was installed.

In both sessions Sway automatically selected hardware-accelerated GLES2
with Mesa iris on Intel UHD. The internal eDP display used the 1920x1080
mode at 120.002 Hz. Keyboard, pointer and alternate TTY switching worked. The first
session logged a libinput timing warning. A temporary observer helper issue
was corrected before the second run. See the [native measurements](PERFORMANCE.md#nv01-standalone-sway)
for the CLI baseline, idle results and startup timings.

Ctrl+Alt+Shift+Q and Super+Shift+E each exited Sway with status 0 and returned
to the original shell. Immediate and approximately 60-second cleanup checks
passed within available visibility. No graphical processes or sockets remained
visible. SSH and the observed existing services continued operating.

| ID | Objective | Minimum evidence | Prerequisite | Status |
|---|---|---|---|---|
| NV01.1 | Inventory native hardware | CPU, memory, GPU, firmware, kernel, drivers and displays | Authorized physical host access | Partial. Firmware details unavailable |
| NV01.2 | Establish clean Ubuntu Server baseline | Pre-graphics CLI samples, services, workloads and recovery paths | NV01.1 and clean server installation | Baseline verified from recovered samples. Exit status unavailable |
| NV01.3 | Verify dependency installation | Simulation, approved transaction, actual package and service changes, storage delta | NV01.2 and separate installation approval | Transaction verified. Storage delta unavailable |
| NV01.4 | Verify GPU and DRM/KMS compatibility | Device and driver inventory, seat access, connector, mode and visible output | NV01.3 and eligible local console | Verified on Intel UHD and internal eDP |
| NV01.5 | Test automatic renderer selection | Override-free diagnostics, selected renderer and exit status | NV01.4 and reviewed configuration | Verified in both sessions |
| NV01.6 | Establish acceleration and software fallback | Identify actual accelerated and software paths, record presentation and failure outcomes | NV01.5 and approved fallback tests | Partial. Hardware acceleration verified, native software fallback untested |
| NV01.7 | Verify graphical lifecycle | Record manual start, process tree, usable display, input, VT return, exit and status | NV01.4–6 and recovery access | Normal start and exit verified twice |
| NV01.8 | Deliver both exit shortcuts | Separate supervised runs with each key sequence, shell return and exit code | NV01.7 and local keyboard access | Both shortcuts verified across separate sessions |
| NV01.9 | Verify immediate and approximately +60-second cleanup | Timestamp actual exit and both observations, record elapsed times, processes, sockets, locks, files and device holders | NV01.7 and pre-launch inventory | Passed at both checks within available visibility |
| NV01.10 | Prove shell continuity | Compare shell PID, terminal, foreground VT and session ID before and after each run | NV01.7 with pre-launch identifiers | Original shell verified after both exits |
| NV01.11 | Verify independent workloads | Compare service timestamps, workload identity, health, restarts and responsiveness before, during and after | NV01.2 and authorized workload visibility | SSH and observed services preserved. Broader workload health unverified |
| NV01.12 | Qualify idle CPU and RAM | Matched installed CLI and desktop samples, aggregate CPU and PSS, missing counters and budget results | NV01.2–3, NV01.7 and full session components | Partial. Standalone idle measured, full desktop comparison pending |
| NV01.13 | Verify repeated start/stop stability | Independent cycle records, startup and shutdown timings, failures and residuals | NV01.7–12 and repeatable conditions | Two successful standalone cycles. Formal trials pending |
| NV01.14 | Verify headless recovery | CLI boot, no automatic graphics, working shell, alternate VT, SSH and workload survival after exit and recovery cases | NV01.9–11 and separately authorized recovery tests | Normal return, alternate TTY and SSH verified. Exceptional recovery pending |

NV01 leaves T11 and all [master specification v1.0](PROJECT_MASTER_SPECIFICATION.md)
release gates intact. Formal qualification still requires at least five independent
full cycles under the [benchmark methodology](BENCHMARKING.md) and unchanged
[performance budgets](PERFORMANCE.md). Retain failures, missing observations
and anomalies for review.

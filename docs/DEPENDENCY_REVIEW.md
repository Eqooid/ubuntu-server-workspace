# T04 · Graphical dependencies and desktop architecture

**Historical proposal, 2026-12-28.** T04 recommended **Sway alone** on the local VM console first.
See the [T05 experiment record](SWAY_EXPERIMENT.md) for subsequent decisions and measured results.
The deciding question is whether Noble's wlroots can allocate and present a usable frame
on vboxvideo without a render node, then release the seat. Installing a terminal or
building a Rust client would obscure that result. No production selection, T04 acceptance
or T05 authorization follows from this review.

## Scope and evidence

[Master specification](PROJECT_MASTER_SPECIFICATION.md) D1–D6 governs this review.
**Approved** means an existing decision. **Verified** means repository inspection or a
cited publication. **Historical** denotes earlier project or owner evidence.
Recommendations and test plans are **Proposed**, pending approval. Runtime predictions
are **Unverified**. **Deferred** work needs a later task. **Rejected** choices conflict
with requirements or have a stated blocker.

- D1/D2 and FR-01–12 require manual local startup, one existing Wayland compositor,
  keyboard access to a terminal, one Rust session window with exit, and recovery to the shell.
  D2 orders evaluation. The terminal need only start on request.
- D3 governs project surfaces. D4 governs whole-session accounting. D5 requires ordinary
  privileges, bounded operations and reviewed dependencies. D6 excludes scope expansion.
  Keep CLI boot, SSH, Docker and independent workloads intact. No display manager, resident
  project service, database, runtime network, telemetry or AI dependency.
- Verified at `389bb5a68200e3bc9362aee1851bc6fde53bd90d` by inspection of
  [workspace](../Cargo.toml), [lockfile](../Cargo.lock), [CLI](../crates/desktop-session/src/main.rs)
  and [architecture](ARCHITECTURE.md). Edition 2024, resolver 3, two independent local packages,
  zero third-party crates. The default CLI only handles help, version and escaped errors.
  [Audit](../scripts/audit-environment.sh) reads metadata. The [benchmark launcher](../scripts/benchmark.sh)
  builds a separate bounded observer. Neither establishes graphics readiness.
- Sources below were consulted on **2026-12-28**. Compare Noble amd64 binary records,
  tagged source and manuals first. Later release examples indicate activity only.
  Crate metadata describes published inputs. No source archives, installs, builds,
  graphical trials or measurements were needed for this comparison.
- **T04a follow-up.** Native inspection succeeded after the original SSH timeout.
  The native results below distinguish installed packages from simulated selections.

## Historical environment and performance

[Audit guide](ENVIRONMENT_AUDIT.md), owner-supplied T02 observations and
[performance record](PERFORMANCE.md) describe Ubuntu Server 24.04.5 LTS,
6.8.0-155-generic x86_64, VirtualBox, four logical CPUs, 4096 MiB assigned,
ext4, about 17 GiB free and no swap. Despite `graphical.target`, no display manager
or graphical session was active. Preserve that target. The owner verified active
local tty1 on seat0, type tty, Remote=no, valid runtime, logind, SSH and alternate VT
recovery. Seven event nodes were visible, none directly readable in the tested process.
Preserve Docker, containerd, SSH, logind, ModemManager and udisks2.

| Historical T03 reference | Value |
|---|---|
| Run and measured revision | `1798373770741656704-0` at `8072c0a0438b0edecbe50c4c213814c040d9a97e` |
| System CPU weighted / median / P95 | 3.5565% / 3.0769% / 7.9787% |
| Visible / mean available / mean estimated unavailable RAM | 3915.2383 / 3439.8317 / 475.4065 MiB |
| Mean visible processes / threads | 132.5167 / 206.8000 |
| Production CLI release | 453,928 bytes, zero third-party Rust dependencies |

These are guest-wide counters and a file size. **Every candidate's idle CPU, RAM,
GPU cost, timings and compliance are unknown.** Use [§§13 and 18.2](PROJECT_MASTER_SPECIFICATION.md)
and [benchmark limits](BENCHMARKING.md) at T11. Keep clean and installed CLI baselines
separate (120 s stabilization, 300 s samples). Stage compositor, controller, client and
one idle terminal with consistent display, observer and workload. Settle 60 s, observe
300 s per graphical condition, record observer overhead and at least five independent
cycles with failures, peaks, missing counters and distributions retained.

- Each valid run's mean aggregate PSS plus positive attributable shared-service PSS
  changes from installed CLI must stay **below 300,000,000 bytes**. Count helpers once,
  report system delta separately. Aim ≤150 MiB, investigate >250 MiB.
- Mean combined user and system CPU seconds including short-lived children × 100 /
  wall seconds must stay **below 1% of one logical CPU**. Aim ≤0.5%. Never divide by cores.
- Aim ≤3 s each for startup to usable surface and shutdown to restored shell. Record
  compositor readiness and terminal latency separately. Zero static application frame
  requests after settling. Separate compositor activity. At one 1080p output aim ≤128 MiB
  extra dedicated VRAM, investigate >256 MiB where measurable. Avoid shared-memory double counting.
- Inactive means zero project desktop processes, polling and graphical runtime cost.
  Inspect owned processes and files immediately and 60 s after exit. No survivors.

## Noble availability and cost

**Verified publication data.** Links identify the Ubuntu binary records. Size columns
reproduce package / installed kB as displayed for one archive, rounded by the site.
They exclude dependency closure and say nothing about actual disk or resident memory.

| Universe package | Published version | Arch | kB package / installed | Direct runtime evidence |
|---|---|---|---|---|
| [sway](https://packages.ubuntu.com/en/noble/sway) | 1.9-1build2 | amd64 | 343.5 / 927.0 | 23 Depends including Mesa DRI, polkitd and swaybg |
| [libwlroots12t64](https://packages.ubuntu.com/en/noble/libs/libwlroots12t64) | 0.17.1-2.1build1 | amd64 | 383.0 / 1,163.0 | DRM, GBM, EGL, GLES, Vulkan loader, Pixman, libseat and XCB libraries |
| [foot](https://packages.ubuntu.com/eu/noble/foot) | 1.16.2-2ubuntu0.1 (security) | amd64 | 223.4 / 606.0 | 10 Depends including ncurses-term |
| [labwc](https://packages.ubuntu.com/noble/labwc) | 0.7.1-1build1 | amd64 | 157.3 / 465.0 | wlroots, Cairo, Pango, XML, SVG, **xwayland required**. Recommends Alacritty |
| [weston](https://packages.ubuntu.com/noble/weston) | 13.0.0-4build3 | amd64 | 931.1 / 4,805.0 | [libweston-13-0](https://packages.ubuntu.com/noble/libweston-13-0), DRM, GBM, EGL, input and Pixman. Recommends libgl1-mesa-dri |
| [alacritty](https://packages.ubuntu.com/noble/amd64/alacritty) | 0.12.2-2 | amd64 | 2,083.1 / 7,272.0 | libc6, libfontconfig1, libfreetype6, libgcc-s1, libxcb1 |
| [alacritty updates](https://packages.ubuntu.com/en/noble-updates/alacritty) | 0.13.2-1ubuntu1 | amd64 | 2,444.2 / 8,498.0 | Same list except libxcb1. Verify dynamically loaded paths |
| [fonts-inter](https://packages.ubuntu.com/noble/fonts-inter) | 4.0+ds-1 | all | 5,071.1 / 21,107.0 | Static family option |
| [fonts-inter-variable](https://packages.ubuntu.com/noble/fonts/fonts-inter-variable) | 4.0+ds-1 | all | 390.2 / 861.0 | Alternative if weight selection works |
| [fonts-jetbrains-mono](https://packages.ubuntu.com/noble/fonts/fonts-jetbrains-mono) | 2.304+ds-4 | all | 690.9 / 4,260.0 | Technical and terminal family |

Count one name per direct Depends row, excluding roots, suggestions and recommendations.
Sway and Foot share libc6, libpixman-1-0, libwayland-client0, libwayland-cursor0 and
libxkbcommon0. Their union is **28 distinct first-level names** (23 + 10 − 5).
This excludes dependencies of those libraries and includes potentially installed packages.

| Role | Disposition |
|---|---|
| Existing OS / reusable | See the T04a inventory below for confirmed providers and versions |
| T05 runtime | Request only sway with recommendations omitted. Remaining direct names beyond shared five are libcairo2, libevdev2, libgdk-pixbuf-2.0-0, libgl1-mesa-dri, libglib2.0-0t64, libinput10, libjson-c5, libpango-1.0-0, libpangocairo-1.0-0, libpcre2-8-0, libsystemd0, libudev1, libwayland-server0, libwlroots12t64, libxcb-icccm4, libxcb1, polkitd and swaybg |
| Backend | Resolve libdrm2, libgbm1, libegl1, libgles2, libvulkan1 and [libseat1](https://packages.ubuntu.com/noble/libseat1) (0.8.0-1) through package dependencies. Check keyboard data and cursor theme |
| T09 terminal | Foot adds init-system-helpers, libfcft4t64, libfontconfig1, libutf8proc3 and ncurses-term to the shared five. Verify FreeType, fallback glyphs, terminfo and user units |
| T10 client | Local fonts and libxkbcommon0. Review accessibility bus and at-spi2-core separately |
| Build only | Stable Rust, linker, pkg-config and libxkbcommon-dev for XKB. Check libwayland-dev for native backend only. wayland-protocols supplies XML for builds that need it |
| Optional / diagnostic | XWayland only for a later justified X11 need. Weston and wayland-utils diagnostic only. No remote backend. Defer labwc and Alacritty |
| Unnecessary initially | Sway recommends foot, sway-backgrounds and wmenu. Omit all three at T05. No bar, locker, portals, display manager or new seatd service planned |

## T04a · Native Ubuntu dependency footprint

**Verified 2026-12-27 22:56:28–22:57:52 UTC** (28 December on the development host).
The earlier T04 SSH timeout was resolved. Read-only inspection and simulations ran as
an ordinary user. These observations supplement the historical baseline.

| Guest observation | Result |
|---|---|
| Release and tools | Ubuntu 24.04.5 LTS, noble, 6.8.0-155-generic, x86_64 / amd64, APT 2.8.4, dpkg 1.22.6 |
| Resources | Oracle VirtualBox, 4 logical CPUs, 4,009,204 KiB visible RAM, zero swap, ext4 root with 18,167,447,552 bytes available (16.92 GiB) |
| Graphics | graphical.target, display-manager missing and inactive, only tty type observed. vboxvideo, card0, no render nodes, card0-VGA-1 connected. Host VRAM and 3D settings remain historical |
| Policy | No holds. APT recommends enabled. Ubuntu amd64 indexes at priority 500 for noble, updates and security (main, restricted, universe, multiverse). Backports at 100 showed main, universe and multiverse |

Local InRelease dates and Universe amd64 package index file modification times, UTC.
These dates describe cached metadata. The base release date alone does not imply stale indexes.

| Pocket | InRelease date | Universe file |
|---|---|---|
| noble | 2024-04-25 15:10:33 | 2026-09-09 06:45:04 |
| noble-updates | 2026-12-26 05:40:00 | 2026-12-24 17:50:05 |
| noble-security | 2026-12-27 07:44:42 | 2026-12-24 16:33:57 |
| noble-backports | 2026-12-26 05:41:27 | 2026-12-20 12:25:29 |

Updates and security metadata were recent enough to resolve every requested set.
No refresh, independent signature recheck or mirror comparison was performed.
Recheck before provisioning. All five applications and three proposed font packages
were absent. Their local candidates matched the public table above, using the
**updates** row for Alacritty. The solver selected those versions when requested.

### Targeted inventory

From dpkg-query, apt-mark and apt-cache policy/show. Across the native tables,
architecture is amd64 unless marked all. For present packages the installed version
equals the candidate unless shown as installed → candidate. Present entries below
were automatic except manual ncurses-base. Absent entries give candidates only.
The separate Sway table lists additional absent packages.

| Role | State | Packages and versions |
|---|---|---|
| Core | Present | libc6 `2.39-0ubuntu8.14` · libglib2.0-0t64 `2.80.0-6ubuntu3.9 → 2.80.0-6ubuntu3.10` · libpcre2-8-0 `10.42-4ubuntu2.2` · libjson-c5 `0.17-1build1` · init-system-helpers (all) `1.66ubuntu1` |
| Session | Present | libsystemd0 `255.4-1ubuntu8.18 → 255.4-1ubuntu8.19` · libudev1 `255.4-1ubuntu8.18 → 255.4-1ubuntu8.19` · polkitd `124-2ubuntu1.24.04.4` · dbus-user-session `1.14.10-4ubuntu4.2` |
| Graphics and input | Present | libdrm2 `2.4.125-1ubuntu0.1~24.04.2` · libevdev2 `1.13.1+dfsg-1build1` · libxkbcommon0 `1.6.0-1build1` · xkb-data (all) `2.41-2ubuntu1.1` · libxcb1 `1.15-1ubuntu2` |
| Fonts and terminal | Present | fontconfig-config `2.15.0-1.1ubuntu2` · libfontconfig1 `2.15.0-1.1ubuntu2` · libfreetype6 `2.13.2+dfsg-1ubuntu0.2` · ncurses-term (all) `6.4+20240113-1ubuntu2.2` · ncurses-base (all) `6.4+20240113-1ubuntu2.2` |
| Terminal extras | Absent | libfcft4t64 `3.1.8-1.1build1` · libutf8proc3 `2.9.0-1build1` |
| Driver options | Absent | libgl1 `1.7.0-1build1` · libglx-mesa0 `25.2.8-0ubuntu0.24.04.5` · mesa-vulkan-drivers `25.2.8-0ubuntu0.24.04.5` · mesa-va-drivers `25.2.8-0ubuntu0.24.04.5` |
| Compatibility | Absent | xwayland `2:23.2.6-1ubuntu0.8` · seatd `0.8.0-1` · libwayland-egl1 `1.22.0-2.1build1` · libweston-13-0 `13.0.0-4build3` |
| Build | Absent | libwayland-dev `1.22.0-2.1build1` · wayland-protocols (all) `1.45-1~ubuntu0.24.04.2` · libxkbcommon-dev `1.6.0-1build1` |
| Helpers | Absent | sway-backgrounds (all) `1.9-1build2` · wmenu `0.1.6-1build2` · xdg-desktop-portal `1.18.4-1ubuntu2.24.04.3` · xdg-desktop-portal-wlr `0.7.1-1build2` · mako-notifier `1.8.0-2build2` |
| Cursors | Absent | adwaita-icon-theme (all) `46.0-1` · dmz-cursor-theme (all) `0.4.5ubuntu1` · xcursor-themes (all) `1.0.6-0ubuntu1` · libxcursor1 `1:1.2.1-1build1` |
| Accessibility | Absent | at-spi2-core `2.52.0-1build1` · libatspi2.0-0t64 `2.52.0-1build1` |

### Independent APT transactions

Each row ran separately with LC_ALL=C. Off used `apt-get -s --no-install-recommends install sway`
with the requested names substituted for sway. On used `apt-get -s install sway`
with the same substitution. **Every exit code was 0. Every row had zero upgrades,
downgrades and removals, with 54 packages left unupgraded.** No solver conflicts.

Count each Inst identity (name, architecture, exact selected version) once. No previous
version appeared on an Inst line and there were no Remv lines. Conf counts matched
new counts and were excluded from sums. Extra counts exclude explicit requests and
include any selected recommendations. Sizes covered all 189 distinct identities across
the matrix, with zero unknown. Sum exact-version Size in bytes and Installed-Size in KiB
(1,024 bytes each) within each row. No prior sizes needed subtraction. These estimates
exclude unchanged providers and predict neither network traffic after cache reuse nor
actual disk usage, build artifacts, RAM or CPU.

| ID | Requested packages | Recommends | New | Extra | Archive bytes | Installed delta KiB |
|---|---|---|---:|---:|---:|---:|
| A | sway | Off | 54 | 53 | 45,513,176 | 196,531 |
| B | foot | Off | 8 | 7 | 1,215,206 | 3,285 |
| C | sway foot | Off | 57 | 55 | 45,869,986 | 197,653 |
| D | sway | On | 61 | 60 | 68,360,598 | 298,956 |
| E | sway foot | On | 61 | 59 | 68,360,598 | 298,956 |
| F | labwc | Off | 75 | 74 | 49,925,552 | 210,491 |
| G | weston | Off | 146 | 145 | 111,698,202 | 381,206 |
| H | alacritty | Off | 1 | 0 | 2,502,836 | 8,498 |
| I | fonts-inter | Off | 1 | 0 | 5,192,836 | 21,107 |
| J | fonts-inter-variable | Off | 1 | 0 | 399,574 | 861 |
| K | fonts-jetbrains-mono | Off | 1 | 0 | 707,506 | 4,260 |
| L | Variable Inter + JetBrains Mono | Off | 2 | 0 | 1,107,080 | 5,121 |
| M | sway foot + both fonts in L | Off | 59 | 55 | 46,977,066 | 202,774 |

### Minimal Sway · complete simulated selection A

**T04 simulated sway alone with recommendations off.** Its 54 new
packages would add an estimated 191.925 MiB from 43.405 MiB of archives. LLVM and
Gallium alone account for 182,830 KiB installed. Each version below applies to the
preceding comma-separated group. The T04 simulation installed nothing.

| Role (count) | Selected packages and versions |
|---|---|
| Compositor and helper (3) | libwlroots12t64 `0.17.1-2.1build1` · swaybg `1.2.0-2build2` · sway `1.9-1build2` |
| Wayland and seat (4) | libwayland-client0, libwayland-cursor0, libwayland-server0 `1.22.0-2.1build1` · libseat1 `0.8.0-1` |
| Mesa and GPU libraries (9) | libllvm20 `1:20.1.2-0ubuntu1~24.04.3` · mesa-libgallium, libgbm1, libegl-mesa0, libgl1-mesa-dri `25.2.8-0ubuntu0.24.04.5` · libvulkan1 `1.3.275.0-1build1` · libglvnd0, libegl1, libgles2 `1.7.0-1build1` |
| Display and DRM (4) | libdisplay-info1 `0.1.1-2build1` · libpciaccess0 `0.17-3ubuntu0.24.04.3` · libdrm-intel1 `2.4.125-1ubuntu0.1~24.04.2` · libliftoff0 `0.4.1-1` |
| Input (5) | libwacom-common (all), libwacom9 `2.10.0-2` · libinput-bin, libinput10 `1.25.0-1ubuntu3.7` · libmtdev1t64 `1.1.6-1.1build1` |
| Text and layout (9) | fontconfig `2.15.0-1.1ubuntu2` · libdatrie1 `0.2.13-3build1` · libgraphite2-3 `1.3.14-2ubuntu0.24.04.1` · libharfbuzz0b `8.3.0-2ubuntu0.1` · libthai-data (all), libthai0 `0.1.29-2build1` · libpango-1.0-0, libpangoft2-1.0-0, libpangocairo-1.0-0 `1.52.1+ds-1ubuntu0.24.04.1` |
| 2D and image data (4) | libpixman-1-0 `0.42.2-1build1` · libcairo2 `1.18.0-3build1` · libgdk-pixbuf2.0-common (all), libgdk-pixbuf-2.0-0 `2.42.10+dfsg-3ubuntu3.4` |
| X client libraries (16) | libxcb-render0, libxcb-shm0, libxcb-dri3-0, libxcb-present0, libxcb-randr0, libxcb-sync1, libxcb-xfixes0, libxcb-composite0, libxcb-res0, libxcb-xinput0 `1.15-1ubuntu2` · libxrender1 `1:0.9.10-1.1ubuntu0.1` · libx11-xcb1 `2:1.8.7-1ubuntu0.1` · libxshmfence1 `1.3-1build5` · libxcb-ewmh2, libxcb-icccm4 `0.4.1-1.1build3` · libxcb-render-util0 `0.3.9-1build4` |

Of Sway's 23 direct dependencies, ten were already present (polkitd, libc6, libevdev2,
libglib2.0-0t64, libjson-c5, libpcre2-8-0, libsystemd0, libudev1, libxcb1 and
libxkbcommon0). The other 13 plus 40 indirect packages and Sway give 54.
Foot reuses init-system-helpers, libc6, libfontconfig1, libxkbcommon0 and ncurses-term.

- **Overlap.** A and B share five new identities (libgraphite2-3, libharfbuzz0b,
  libpixman-1-0, libwayland-client0 and libwayland-cursor0). The other 49 in A
  are Sway-only relative to B. C exactly equaled their union. Foot after A adds only
  foot, libfcft4t64 and libutf8proc3, or 356,810 archive bytes and 1,122 KiB installed.
- **Recommendations.** D and E were identical. Relative to A they add seven packages
  (22,847,422 bytes and 102,425 KiB). Beyond C they add sway-backgrounds, wmenu,
  libgdk-pixbuf2.0-bin 2.42.10+dfsg-3ubuntu3.4 and mesa-vulkan-drivers.
  Local depends data links the last two to GDK Pixbuf and libvulkan1 recommendations.
  Suggestions such as swayidle, swaylock, portals, libwacom-bin and foot-themes stayed out.
- **Alternatives.** Only F selected xwayland, with xserver-common and X11 utilities.
  A includes X client libraries without an X server. G adds extensive multimedia,
  PipeWire, FreeRDP and VNC libraries. H reuses existing libraries including automatic
  libgcc-s1 14.2.0-4ubuntu2~24.04.2 (same candidate). Its single-package result
  leaves GL and native Wayland runtime availability unresolved.
- **Fonts.** DejaVu Sans and Mono files were present (automatic fonts-dejavu-core and
  fonts-dejavu-mono 2.37-8, same candidates). No Inter or JetBrains matches appeared
  in the inspected font locations. Fontconfig libraries and FreeType exist, fc-list
  was absent. J saves 20,246 KiB installed versus I. L therefore uses J and K for
  comparison only. M exactly equaled C plus L. Weight selection, hinting, fallback and
  scaling remain untested. No font package belongs in A.

### Activation, workload and readiness checks

- **Already active.** SSH service and socket, Docker, containerd, logind and Polkit
  stayed active at checks. Installed polkitd supplies a static system unit and a
  PolicyKit1 D-Bus activation file. A adds no polkitd. Existing dbus-user-session
  supplies user service and socket files. Their presence alone cannot establish activity.
- **Seat.** libseat1 depends on seatd or logind. Installed automatic libpam-systemd
  255.4-1ubuntu8.18 (candidate 255.4-1ubuntu8.19) provides logind. No transaction
  selected seatd. Its service was absent. T05 later observed logind with limited device visibility.
- **New activation risks.** Inspect Foot server user units in B–E and M before use.
  Check swaybg invocation in Sway configurations and XWayland startup in F. G's
  libraries alone do not establish listeners. No row selected a display manager,
  automatic login, portal, notification or clipboard daemon, locker, idle or power
  manager, AT-SPI service, kernel update or replacement server package. Simulation
  executes no maintainer scripts. Compare system and user services, sockets, timers,
  D-Bus activation and idle processes before and after any authorized installation.
- **Rendering.** A reuses DRM and XKB, adds Mesa DRI, GBM, EGL, GLES, Pixman,
  Wayland, libseat and libinput. XKB evdev rules and US symbols existed. No standard
  left_ptr file appeared under system icon themes and A adds no cursor theme.
  Verify cursor visibility before accepting pointer behavior. Seek separate approval
  for any missing resource. No device acquisition, rendering or scanout was tested.
- **Integrity.** Before and after checks found identical dpkg status and APT extended
  state digests, zero holds, no graphical session or display manager and a clean
  guest checkout using Git with optional locks disabled. No server or network service
  change was proposed for existing packages. No package, mark, service or configuration
  change was made by the inspection. Recheck workload health after any future provisioning.

## Compositor decision matrix

All three are separate offline executables. Test native DRM/KMS from an active local VT,
libinput keyboard and pointer, XKB layouts and an ordinary-user seat via
[libseat 0.8](https://raw.githubusercontent.com/kennylevinsen/seatd/0.8.0/README.md)
with existing logind. Backend selection depends on the build. Verify the actual backend
and pause/resume path before considering any seatd daemon. Test Wayland globals for
wl_seat, wl_shm, xdg-shell and optional decoration, scaling and text protocols.
Window focus does not provide client text semantics or screen reader support.

| Candidate | Control, focus and isolation | Rendering, cost and failure decision |
|---|---|---|
| **Sway · T05 first** | Keyboard tiling, directional focus and optional floating suit terminal plus one surface. Explicit config, no includes, bar, background, exec or exec_always. Disable XWayland. Built-in exit and targeted IPC permit separate control | wlroots with renderer selection and potential dumb allocation. Avoid helper processes despite installed dependencies. Reject if output, input, rootless exit or workload isolation fails |
| **Weston · diagnostic only** | Independent libweston DRM path. Desktop shell supports window switching and focus. Isolate weston.ini, shell helpers, launcher and autolaunch settings. Leave XWayland and network backends off. Verify Ctrl+Alt+Backspace exit under the selected shell | Compare explicit Pixman on the same VT and mode after a classified Sway failure. Additional shell and media/remote libraries complicate accounting. Success narrows the fault without proving wlroots support |
| **labwc · conditional** | Openbox-style stacking, cycling, focus policies and keyboard actions. Private config directory with reviewed rc.xml, menu, environment and empty shell autostart. Exit action or verified child's SIGTERM. No Sway IPC | Same wlroots risk. Upstream optional XWayland conflicts with Noble's hard package dependency. Reconsider for a demonstrated floating/focus or Sway-specific defect only if extra exposure is approved |

[Sway 1.9 defaults](https://raw.githubusercontent.com/swaywm/sway/1.9/config.in)
reference wallpaper, menu, Foot and swaynag. The [command manual](https://manpages.ubuntu.com/manpages/noble/man5/sway.5.html)
and [IPC client](https://manpages.ubuntu.com/manpages/noble/man1/swaymsg.1.html)
support a much smaller experiment. [Server initialization](https://raw.githubusercontent.com/swaywm/sway/1.9/sway/server.c)
delegates renderer creation to wlroots. Inspect the 0.17.1
[renderer](https://gitlab.freedesktop.org/wlroots/wlroots/-/raw/0.17.1/render/wlr_renderer.c)
and [allocator](https://gitlab.freedesktop.org/wlroots/wlroots/-/raw/0.17.1/render/allocator/allocator.c)
separately. A Pixman path and DRM dumb allocator exist upstream. Buffer capabilities,
format support, primary device acquisition and a successful modeset still matter.
Neither EGL software GL nor automatic fallback is guaranteed on this VM.

[labwc 0.7.1](https://raw.githubusercontent.com/labwc/labwc/0.7.1/README.md)
and its [manual](https://manpages.ubuntu.com/manpages/noble/man1/labwc.1.html)
describe the different configuration and process controls.
[Weston 13 manual](https://gitlab.freedesktop.org/wayland/weston/-/raw/13.0.0/man/weston.man)
and [Noble bindings](https://manpages.ubuntu.com/manpages/noble/man7/weston-bindings.7.html)
take precedence over [newer renderer documentation](https://wayland.pages.freedesktop.org/weston/toc/running-weston.html).
Check the shipped help before choosing flags. For either alternative require a new
instance-specific readiness test, child exit status and the same crash cleanup as Sway.

## Terminal decision matrix

| Candidate | Native operation and text | Ownership, risk and decision |
|---|---|---|
| **Foot 1.16.2 · proposed T09** | Wayland, CPU Pixman, fcft and Fontconfig fallback, UTF-8 and grapheme handling. No client GL or X server requirement. Prefer for absent 3D, integrated graphics and conserving AI GPU capacity | One foreground process per request with explicit foot.ini and normal shell exit. Avoid footclient and shared server, inspect foot-server.service and socket availability. Bound scrollback, cache and redraw. Disqualify for broken input, unsafe clipboard behavior or failed terminal tests |
| **Alacritty 0.13.2 · conditional** | Wayland and X11 upstream default features, OpenGL ES 2.0 minimum. Verify native backend without DISPLAY, GL context and Fontconfig/FreeType fallback. Software GL could use substantial CPU or fail | Explicit version-matched configuration, no daemon, IPC socket, hold or live reload. Track shell and window exit. Consider only for a reproduced Foot blocker with proven GL, text, accessibility and GPU headroom |

Use the [Foot README](https://codeberg.org/dnkl/foot/raw/tag/1.16.2/README.md),
[renderer](https://codeberg.org/dnkl/foot/raw/tag/1.16.2/render.c),
[build definitions](https://codeberg.org/dnkl/foot/raw/tag/1.16.2/meson.build),
[manual](https://manpages.ubuntu.com/manpages/noble/man1/foot.1.html) and
[font settings](https://manpages.ubuntu.com/manpages/noble/man5/foot.ini.5.html).
For Alacritty compare [requirements](https://raw.githubusercontent.com/alacritty/alacritty/v0.13.2/README.md),
[features](https://raw.githubusercontent.com/alacritty/alacritty/v0.13.2/alacritty/Cargo.toml)
and [configuration](https://raw.githubusercontent.com/alacritty/alacritty/v0.13.2/extra/man/alacritty.5.scd).
Recheck settings if only 0.12 is available.

Both need keyboard selection, copy/paste, focus, repeat, shortcut collision, IME,
combining marks, wide cells, emoji, RTL and complex-script tests. Cell widths and
fallback alone cannot establish shaping quality. Test screen reader access separately.
Treat PTY output as hostile, including OSC 52 clipboard transfers, hyperlinks, titles,
notifications and paste controls. Restrict transfers and external handlers, verify
version-specific controls and avoid recording contents. Check cursor blink and idle
wakeups. Neither terminal has demonstrated a resource advantage.

## Rust client and build decision matrix

**Proposed T10.** A separate non-default graphical workspace member would keep native
links and client failure outside informational CLI execution. Avoid a dependency edge
from desktop-session. A workspace-wide build still builds members and resolution can
affect the shared lockfile. Test the CLI separately without graphical libraries and
review clean build, artifact, feature and lockfile deltas before adoption. Removing
the client should remove its member and unused dependencies through Cargo review.

Verified [crates.io](https://crates.io/) version records and their dependencies endpoints
(normal and build inputs, excluding development-only entries) follow. Years indicate
publication activity, no guarantee of continuing support. MSRV is the declared Rust
minimum for that crate alone. A dash means undeclared.

| Crate / release | Year / MSRV / license | Defaults, selected inputs and tradeoff |
|---|---|---|
| [smithay-client-toolkit](https://crates.io/api/v1/crates/smithay-client-toolkit/0.21.1/dependencies) 0.21.1 | 2026 / 1.86 / MIT | calloop and xkbcommon. Keep keyboard support, justify calloop for multiplexed events or evaluate without it. Optional system backend. Includes memmap2, rustix, wayland-client ^0.31.14, scanner, cursor, CSD and several protocol families |
| [wayland-client](https://crates.io/api/v1/crates/wayland-client/0.31.15/dependencies) 0.31.15 | 2026 / 1.71 / MIT | No default feature set. Backend, scanner, rustix, bitflags. Optional system, dlopen, libwayland_1_23 and logging. Prefer Rust backend, avoid assuming native 1.23. Direct use increases manual dispatch and lifecycle work |
| [tiny-skia](https://crates.io/api/v1/crates/tiny-skia/0.12.0/dependencies) 0.12.0 | 2026 / — / BSD-3-Clause | std, simd, png-format. Retain std and evaluate SIMD, omit PNG decoder unless needed. tiny-skia-path, bytemuck and array helpers. No text or input system |
| [cosmic-text](https://crates.io/api/v1/crates/cosmic-text/0.19.0/dependencies) 0.19.0 | 2026 / 1.89 / MIT OR Apache-2.0 | std, swash, fontconfig. fontdb, harfrust, skrifa and Unicode crates. Avoid vi, web and extra run caching. Largest text integration concern is font discovery and cache growth |
| [fontdue](https://crates.io/api/v1/crates/fontdue/0.9.5/dependencies) 0.9.5 | 2026 / — / MIT OR Apache-2.0 OR Zlib | simd and hashbrown, ttf-parser, optional parallel Rayon. Raster alternative only if separate shaping, bidi and fallback justified |
| [rustybuzz](https://crates.io/api/v1/crates/rustybuzz/0.20.1/dependencies) 0.20.1 | 2024 / — / MIT | std, ttf-parser, Unicode tables, optional wasm-shaper. Shaping alone duplicates HarfRust. Reject new adoption per [RustSec 2026-0206](https://rustsec.org/advisories/RUSTSEC-2026-0206) unmaintained notice |
| [accesskit_unix](https://crates.io/api/v1/crates/accesskit_unix/0.24.2/dependencies) 0.24.2 | 2026 / 1.87 / MIT OR Apache-2.0 | async-io default, optional Tokio. accesskit, atspi, zbus, serde and executor cost. Evaluate if essential semantics require it |

Use [SCTK reexports](https://docs.rs/smithay-client-toolkit/latest/smithay_client_toolkit/reexports/index.html)
for `client` before declaring wayland-client directly. Review the
[data-device example](https://docs.rs/crate/smithay-client-toolkit/latest/source/examples/data_device.rs).
Protocol generation, native XKB probing, font parsing, Unicode data and optional bus
support add compile time, artifacts and security exposure. Verify native linkage
including font discovery against the resolved graph. Shared crates may unify or split
by version. No resolved count, build time, binary size or RAM estimate is defensible yet.
Use stable edition 2024 and validate the effective minimum including transitive crates.
No plugin framework, persistent broker, custom protocol or general widget library.

### Event, surface and rendering plan

1. Dispatch the [Wayland queue](https://wayland.freedesktop.org/docs/html/apa.html)
   on events, integrating cancellation, timed key repeat and optional clipboard FDs.
   Bind supported globals only. Create one [xdg_toplevel](https://wayland.app/protocols/xdg-shell),
   commit initially without a buffer, acknowledge configure before drawing. Negotiate
   server decorations or provide minimal accessible client controls where required.
2. Route keyboard enter/leave, layout, modifiers and repeat through seat and XKB state.
   Clear stale focus on loss. Handle pointer enter, motion, clicks and seat removal.
   Limit selections to explicit requests with bounded MIME/size and cancellation.
   [Text input v3](https://wayland.app/protocols/text-input-unstable-v3) requires
   compositor support and handling of preedit, commit and surrounding text for editing.
3. Use a bounded wl_shm slot pool, initially two buffers. Validate dimensions, stride,
   byte limits and channel order (including premultiplied alpha). Never overwrite until
   wl_buffer.release. Coalesce damage when busy, retain valid contents or repaint the
   whole reused buffer. Use frame callbacks to pace pending work only. Suspend hidden work.
4. Reallocate within caps on scale or resize, retire old buffers safely. Handle close,
   missing globals, allocation error or disconnect without spinning. Report failure to
   the controller, release resources and exit.

| Client rendering choice | Resources, quality and recovery |
|---|---|
| **CPU first** · [tiny-skia](https://docs.rs/tiny-skia/latest/tiny_skia/) + shared memory | Portable solid fills and paths. Raster text at output size. System RAM, copies and CPU rise with pixels and damage. Reduce invalidation, bound caches and fail cleanly on allocation failure |
| GPU deferred | GL/EGL or Vulkan needs compatible drivers, textures, surfaces and synchronization. Shared or dedicated memory, shader/build cost and device-loss recovery need evidence. Text still requires shaping and scaled glyphs |
| Hybrid deferred | CPU shaping/raster plus GPU uploads adds staging buffers, two caches, synchronization and fallback tests. Revisit only for measured sustained damage costs |

No path requires continuous animation. Client CPU rendering and Foot's rasterizer
leave compositor blending and KMS scanout independent. Software composition can saturate
CPU under motion. GPU composition can upload shared buffers. Direct scanout depends on
compatible planes, formats, scaling and occlusion. Never budget for it.

## Text, accessibility and visual feasibility

**Proposed smallest coherent integration** by responsibility, subject to T10 testing.
Use [cosmic-text 0.19](https://docs.rs/crate/cosmic-text/latest/source/README.md)
with local fontdb discovery/loading, advanced shaping through HarfRust, Unicode
segmentation, bidi, line breaking and fallback, Swash rasterization and a bounded
glyph cache. Measure shaped advances and baselines, align final strokes to device
pixels and test hinting at small sizes. Invalidate on DPI, face or weight changes.
Check real glyph coverage and fallback time. Do not add a second shaper or rasterizer.
If local matching, script quality or hinting fails, compare native
[Pango](https://docs.gtk.org/Pango/) with HarfBuzz, Fontconfig, FreeType and Cairo.
This can reuse installed libraries but adds native bindings and deployment checks.

Prefer distribution fonts for offline reuse, updates and removal. Test the variable
Inter package before preferring its smaller archive. Keep a static alternative and
local sans/mono fallbacks. Bundling improves reproducibility but shifts updates,
duplicate storage and license delivery to the project. Never fetch at runtime.
At T10 verify actual family, weight, missing glyphs and metrics, independent terminal
zoom and literal commands with ligatures disabled.

| D3 check | Required T10 evidence |
|---|---|
| Minimal Industrial | Graphite & Steel Blue semantic tokens, solid Dark and Light, compact 4 px grid, Inter UI, JetBrains Mono technical text, local monochrome outlines. Test actual adjacent surfaces and state changes |
| Interaction | Logical keyboard traversal, visible 2 px focus with 2 px offset, keyboard alternative to pointer actions and shortcuts, named exit with confirmation, safe default and focus restoration. Preserve selection, copy and non-color cues |
| Legibility | 24 × 24 logical minimum targets, normal text ≥4.5:1, large text and essential graphics ≥3:1, primary text preferably ≥7:1. High contrast, reduced motion, font enlargement and no clipped essential labels |
| Scale | Test 100%, 125%, 150%, 175% and 200% where supported. Use [fractional scale](https://wayland.app/protocols/fractional-scale-v1) with [viewport destination](https://wayland.app/protocols/viewporter) when advertised. Check rounding, input coordinates and sharpness. Integer buffer fallback may blur under resampling |
| Assistive technology | Expose names, roles, state, bounds, focus events, actions and selectable text ranges through a real accessibility tree. Exercise keyboard-only use and a screen reader, IME and selection where applicable |

Low-level drawing supplies no widget semantics. Evaluate the
[AccessKit Linux adapter](https://docs.rs/crate/accesskit_unix/0.24.2)
and [AT-SPI facilities](https://packages.ubuntu.com/noble/at-spi2-core).
Test bus activation, lifecycle, cost and behavior with no bus. If essential semantics
or input remain unreliable, stop adoption and request a GTK 4 comparison using
[accessible native widgets](https://docs.gtk.org/gtk4/section-accessibility.html).
It adds toolkit, theme, renderer and native dependency costs requiring fresh review.

Paths and text can express tables, lists, split panes, compact toolbars and context
menus, but their interaction and semantics require work. Defer these views. Keep only
session information, terminal guidance and exit. No web engine, effects, decorative
cards, banners, polling or animation dependencies. Record all six §16 answers during
visual review. No exception proposed.

## Privilege, lifecycle and recovery

**Proposed implementation boundaries**, following [security](SECURITY.md) and D1.
No containment mechanism has been qualified.

1. **T06.** Only explicit start enters checks. Reject root, SSH and ambiguous sessions.
   Match real and effective identity, controlling terminal, caller's logind session,
   active local seat, Remote=no, tty type and foreground VT independently. Check
   existing graphical sessions, connected output, DRM and input feasibility, executable
   versions and private [runtime directory](https://specifications.freedesktop.org/basedir-spec/latest/)
   owned by the user with mode 0700. T02 saw SSH DRM access through an ACL.
   Direct access neither establishes eligibility nor substitutes for
   [logind device control](https://www.freedesktop.org/software/systemd/man/251/org.freedesktop.login1.html).
   Let the compositor backend acquire, pause, resume and release devices. No root,
   group additions, ACL changes or permission bypass. Fail with safe diagnostics.
2. **T07.** Reserve atomically after checks. Reject duplicates and verify ownership
   and liveness before reclaiming stale state. Use trusted fixed executables, structured
   arguments, owner-controlled configuration without unsafe links or writable parents.
   Build a minimal environment for locale, runtime and required session facilities.
   Drop inherited display, IPC, loader and renderer overrides. Never import secrets
   into logs or a global user manager. Bound and escape diagnostics.
3. Track the foreground compositor child immediately. [Sway 1.9 IPC source](https://raw.githubusercontent.com/swaywm/sway/1.9/sway/ipc-server.c)
   supports a fresh SWAYSOCK path. Test a private unique path, socket type, owner,
   peer and child identity, targeted IPC response and active output under a deadline.
   [Sway sets WAYLAND_DISPLAY internally](https://raw.githubusercontent.com/swaywm/sway/1.9/sway/main.c).
   Prove how the parent learns and verifies that exact socket before clients connect.
   A sleep, directory scan or successful IPC alone cannot prove presentation.
4. **T09–T10.** Controller starts the required Rust window once ready. Route keyboard
   terminal requests to the controller for tracked standalone launches. Evaluate Sway
   binding events instead of shell commands. Keep a compositor exit binding independent
   of the window. Terminal failure permits retry, terminal close leaves the desktop
   usable, required window failure ends it. Warn and confirm before interrupting work.
   A private socket cannot protect against every same-user client. Minimize IPC exposure.
5. **T08.** Observe child exit and interruption throughout. On confirmed exit, refuse
   launches, request client closure, then compositor exit. On timeout, crash or partial
   start reuse bounded cleanup. Reap children, escalate only against verified owned
   processes, check device release, remove only owned files, restore terminal state,
   release reservation and return status to the invoking shell. Preserve primary and
   cleanup errors. No restart loops or name-based kills.
6. Direct handles miss detached descendants. A dedicated process group can aid signaling
   but must exclude the shell and account for job control, escape and ID reuse.
   A transient [user scope](https://www.freedesktop.org/software/systemd/man/latest/systemd.scope.html)
   could inventory descendants. Verify manager availability, seat continuity, startup
   races and cleanup on supervisor death first. No automatic recovery guarantee after
   uncatchable termination or power loss. Verify alternate VT and SSH recovery, unrelated
   workload survival and residuals immediately and at +60 s.

## Hardware compatibility

| Evidence | Expectation and confidence | Test and fallback |
|---|---|---|
| Historical VM, VBoxSVGA, vboxvideo, 16 MiB, 3D off, one primary DRM device, no render nodes, card0-VGA-1 connected | Low. [Linux 6.8 driver](https://raw.githubusercontent.com/torvalds/linux/v6.8/drivers/gpu/drm/vboxvideo/vbox_drv.c) has modesetting and GEM VRAM support. Ubuntu patches, actual formats and usable memory remain unknown | Test advertised modest mode, allocator, output, VT switching and release. Explicit Pixman then separate Weston diagnosis if approved. Preserve VM settings |
| Owner-reported ninth-generation Core i5, 8 GB, no dedicated GPU reported | Conditional, low. Exact iGPU, driver and connector unknown. Integrated rendering may share system RAM | Identify GPU, KMS, render node, Mesa GBM/EGL, input and memory pressure physically. Try software only if supported, otherwise CLI |
| Owner-reported RTX 3060 12 GB, 32 GB RAM | Low. Driver and monitor routing unknown. Sway 1.9 explicitly flags proprietary NVIDIA. [1.12 behavior](https://github.com/swaywm/sway/releases) differs | Verify [driver GBM requirements](https://download.nvidia.com/XFree86/Linux-x86_64/580.173.02/README/gbm.html), KMS, EGL, synchronization and AI workload VRAM impact on actual host. No unsupported override. Prefer CLI if risky |
| Headless, SSH-first, possibly no monitor | High for existing informational CLI by design. Local graphics unverified and potentially ineligible | Verify safe refusal without foreground seat or output and no resident processes. Retain SSH and CLI, no virtual display service |

[DRM device roles](https://docs.kernel.org/gpu/drm-uapi.html) separate display control
from render access. Missing render nodes do not rule out primary-node modesetting.
Software composition still needs usable scanout storage. No VM observation certifies hardware.

| Theoretical packed pixels | One buffer, bytes | Two | Three |
|---|---:|---:|---:|
| 800 × 600 | 1,920,000 | 3,840,000 | 5,760,000 |
| 1280 × 720 | 3,686,400 | 7,372,800 | 11,059,200 |
| 1366 × 768 | 4,196,352 | 8,392,704 | 12,589,056 |
| 1920 × 1080 | 8,294,400 | 16,588,800 | 24,883,200 |

Estimate = width × height × 4 × count. Two packed 1080p frames leave only 188,416
bytes within 16 MiB if both reside there. Stride, alignment, cursors, extra compositor
surfaces, shared client memory and driver placement preclude a VRAM prediction.

## Maintenance, licensing and removal

| External component | Evidence and review consequence |
|---|---|
| Sway 1.9 | [MIT](https://raw.githubusercontent.com/swaywm/sway/1.9/LICENSE). Active later release line including 1.12. Preserve notices |
| labwc 0.7.1 | [GPL-2.0-only main source](https://raw.githubusercontent.com/labwc/labwc/0.7.1/src/main.c). [Later branches](https://github.com/labwc/labwc/releases) include 0.20.1. Review corresponding source duties before redistribution |
| Weston 13 | [MIT-style COPYING](https://gitlab.freedesktop.org/wayland/weston/-/raw/13.0.0/COPYING). Later [development tree](https://gitlab.freedesktop.org/wayland/weston/-/raw/main/meson.build) reports 16.0.93. Check individual modules and notices |
| Foot 1.16.2 | MIT per tagged README above. [Changelog](https://codeberg.org/dnkl/foot/raw/branch/master/CHANGELOG.md) includes 1.29.0. Verify Noble security revision and backports |
| Alacritty 0.13.2 | Apache-2.0 per tagged README. [Later releases](https://github.com/alacritty/alacritty/releases) include 0.15.1. Recheck exact revision before copying |
| [Inter](https://raw.githubusercontent.com/rsms/inter/master/LICENSE.txt) and [JetBrains Mono](https://raw.githubusercontent.com/JetBrains/JetBrainsMono/master/OFL.txt) | OFL-1.1. Include copyright and license if redistributed, review reserved names on modification and prohibition on selling fonts alone. Verify packaged files and updates independently |

Installing packages and launching external programs differ from shipping copies,
linking native shared libraries or embedding Rust code in a binary. Before distribution
inventory actual linked and bundled versions including native transitive libraries.
Preserve MIT and BSD notices and disclaimers, respect BSD non-endorsement, document
dual-license choices and review Apache license, change and NOTICE requirements.
Audit package copyright files and source obligations separately. Project license
remains undecided. This is a review checklist, no legal clearance.

Check [Ubuntu notices](https://ubuntu.com/security/notices) by source package and
[RustSec](https://rustsec.org/advisories/) against the later resolved graph, including
build scripts, parsers, codecs, IPC and FFI. These targeted checks cannot establish
complete advisory coverage or Noble support duration. Replace external candidates
by withdrawing their launch/configuration and reviewing package rollback. Remove
optional client features and their unused crates together, retesting text and access.

## Historical T05 proposal

This plan predates the trial. It grants no permission to repeat it. See the
[experiment record](SWAY_EXPERIMENT.md) for the approved scope and outstanding checks.

1. **Before any change**, repeat the native policy and A simulation checks.
   Preserve package versions, manual, automatic and held marks, service and activation
   states, graphical configuration and free space. Stop for changed dependencies,
   removals, upgrades, downgrades, unexpected activation or server impact.
   Preserve a working SSH connection and alternate local TTY. Obtain separate approval
   for the exact Sway-only transaction and rollback. No terminal, Rust integration,
   boot changes or hardware changes.
2. From an eligible ordinary local foreground VT, validate isolated Sway configuration
   with no inherited commands or helpers. Provide a documented built-in keyboard exit
   (candidate Super+Shift+E) and check host shortcut capture. Limit direct exit to an
   empty disposable trial. Confirm recovery access before startup.
3. Run standalone on DRM with automatic renderer selection. Record sanitized version,
   seat, backend, allocator, renderer, connector, mode, refresh, visible cursor movement,
   keyboard response and exit status. Confirm a real displayed change and usable VT
   switch/return. Reject nested, headless or black-screen results.
4. For a renderer issue only, after clean return compare a single isolated
   `WLR_RENDERER=pixman` run if approved. wlroots 0.17.1 can try Pixman automatically
   when it detects no render node. Verify logs even on success. If unresolved, stop
   and request independent Weston DRM [Pixman diagnosis](https://gitlab.freedesktop.org/wayland/weston/-/raw/13.0.0/compositor/main.c).
   No automatic compositor chain.
5. Exit by keyboard. Verify the original shell, input, device release, owned processes,
   sockets and files immediately and at +60 s. Recheck SSH, alternate VT, services and
   unrelated workloads. Stop on loss of recovery, unsafe permissions, unexpected helpers,
   timeout, crash, broken input, residual state or service changes. Recover via alternate
   VT or existing SSH, targeting only identified trial resources.
6. Compare the actual transaction, marks, services and configuration with the saved
   inventory. Removing Sway alone may leave dependencies and state. Protect all
   pre-existing packages and any new ones now shared or needed by other workloads.
   Only after provisioning, simulate removal of unused additions, review reverse
   dependencies and obtain separate approval. Never blanket autoremove. Verify
   service state, marks, configuration and space again after any authorized rollback.

**Selection remains open.** Require reproducible T05 evidence of visible output,
identified rendering, safe input, exit and recovery before choosing a compositor.
T06 must prove rejection paths, T07–T08 ownership and failure containment, T09 terminal
behavior, T10 accessible text and rendering, T11 complete resource gates and T12 release
integrity. Reject a custom compositor, automatic graphical login, always-on terminal
server and web runtime for v0.1.0. Defer additional compositors, GPU client paths,
management UI and any dependency changes pending separate evidence and approval.

## Reference notes

Source names and links are adjacent to findings. For reproducibility, the crate table
links version-specific dependency records. Version, license, features and rust_version
came from the corresponding crates.io package histories, including
[SCTK](https://crates.io/api/v1/crates/smithay-client-toolkit),
[Wayland](https://crates.io/api/v1/crates/wayland-client),
[tiny-skia](https://crates.io/api/v1/crates/tiny-skia),
[cosmic-text](https://crates.io/api/v1/crates/cosmic-text),
[fontdue](https://crates.io/api/v1/crates/fontdue),
[rustybuzz](https://crates.io/api/v1/crates/rustybuzz) and
[AccessKit Unix](https://crates.io/api/v1/crates/accesskit_unix).
See also Noble [XKB source packages](https://packages.ubuntu.com/en/source/noble/libxkbcommon)
and [Wayland protocol data](https://packages.ubuntu.com/noble/wayland-protocols).
Some public endpoints timed out or required alternate Ubuntu locales. This review
does not certify continuous link availability or future package availability.

## T09 Foot on the physical host

On 2026-12-30 the authorized read-only inspection found Sway 1.9-1build2 installed and Foot absent. Using existing Ubuntu 24.04 amd64 indexes, `apt-get -s --no-install-recommends install foot` proposed three new packages, zero upgrades and zero removals. No metadata refresh or installation occurred.

| Candidate | Version | Archive bytes | Installed KiB |
|---|---|---:|---:|
| foot | 1.16.2-2ubuntu0.1 | 228,760 | 606 |
| libfcft4t64 | 3.1.8-1.1build1 | 57,444 | 149 |
| libutf8proc3 | 2.9.0-1build1 | 70,606 | 367 |
| Total | | 356,810 | 1,122 |

These are APT metadata sums, excluding filesystem overhead. The packages were absent from the archive cache. The transaction reuses the existing Wayland, Pixman, input, font and terminfo dependencies. It adds no X server, compositor, display manager or system service. Fontconfig matched DejaVu Sans Mono for the configured primary pattern. JetBrains Mono was absent.

**Owner installation review.** Inspection of the three candidate archives in local WSL verified their SHA-256 values against the host's APT metadata. Foot's post-install script requests user-unit enablement of `foot-server.service` and `foot-server.socket` on a fresh install. Both are wanted by `graphical-session.target` and conditioned on `WAYLAND_DISPLAY` in the user manager. The script also registers Foot and footclient as terminal alternatives. No Foot units were present at inspection. Recheck the simulation, unit policy and alternative selections before authorizing installation. Verify actual enablement, activation and socket state afterwards. The project neither enables these units nor imports its display into the user manager. Use standalone Foot only.

## T10 Workspace Home

Owner-authorized implementation review on 2026-12-30. The earlier matrix records candidates. The resolved version set is in [Cargo.lock](../Cargo.lock). The [client manifest](../crates/workspace-home/Cargo.toml) disables third-party defaults on each direct edge. No build or development dependencies are declared directly.

| Direct dependency | Features and purpose | License |
|---|---|---|
| [smithay-client-toolkit 0.21.1](https://docs.rs/smithay-client-toolkit/0.21.1/) | xkbcommon enables bytemuck and pkg-config. Reuse XDG, seat, output, cursor and slot management. No calloop or system Wayland backend | MIT |
| [tiny-skia 0.12.0](https://docs.rs/tiny-skia/0.12.0/) | std and simd for CPU path fills and strokes into compositor buffers. PNG disabled | BSD-3-Clause |
| [skrifa 0.50.0](https://docs.rs/skrifa/0.50.0/) | std only. Fontations provides font metrics, variable weight and reusable outlines. No autohint shaping | MIT OR Apache-2.0 |
| [rustix 1.1.7](https://docs.rs/rustix/1.1.7/) | std and event for safe blocking poll. Unified features include alloc, default, fs, net, pipe, process and shm | MIT OR Apache-2.0 OR Apache-2.0 WITH LLVM-exception |
| Local desktop-session library | Shared private message definitions and framing only. No graphical dependency edge from the CLI | Project licensing undecided |

On WSL Ubuntu x86_64 GNU, `cargo tree --locked -p workspace-home --prefix none -e normal,build --no-dedupe | sort -u` produced 56 distinct lines including both local packages. That leaves **4 direct and 50 transitive third-party packages** including build scripts and proc macros. The lock includes 59 registry package versions across targets. The CLI retains zero third-party packages. Inspect `cargo tree --locked -p workspace-home -e features` and `cargo metadata --locked --filter-platform x86_64-unknown-linux-gnu --format-version 1` for the full graph. Wayland client 0.31.15 uses its Rust backend. T10 built with stable 1.101.0. The highest declared minimum among the selected Linux dependencies is 1.86. The whole project's minimum remains unqualified.

The reviewed releases come from crates.io with Cargo checksums. SCTK reduces protocol lifecycle code relative to raw bindings. Tiny-skia also rasterizes the glyph outlines. The small English-only surface needs no editor, bidirectional shaping stack, font database or GPU runtime. Reconsider cosmic-text for broader scripts. The initial ab_glyph trial pulled unmaintained [ttf-parser](https://rustsec.org/advisories/RUSTSEC-2026-0192.html). Replacing it with the maintained Fontations parser cost seven net additional locked versions. The tested alternatives are absent from the final lock. The manual [RustSec database](https://github.com/RustSec/advisory-db) name and affected-range review found no applicable advisory in the final graph. Repeat review before distribution and on updates. This snapshot cannot guarantee future maintenance or safety.

Review the complete notice bundle before distribution. Linux transitive terms include MIT, Apache-2.0, BSD-2-Clause, BSD-3-Clause, Zlib and Unicode-3.0, including Unicode data obligations alongside dual licenses. Native XKB and installed fonts retain their own distribution terms. No font files are embedded. Keep the release pair together. To remove the software, end the session and retire both project binaries. CLI-only builds need no client libraries. No project service, installed config or font cleanup is needed. Review shared system package use separately.

### Native build requirements and installation

The read-only inspection of serverstation found x86_64, a C compiler, Sway 1.9-1build2, Foot 1.16.2-2ubuntu0.1, libxkbcommon0 1.6.0-1build1, Fontconfig and fonts-dejavu-core 2.37-8. The system matches fell back to DejaVu. No new runtime packages are proposed. For a GNU build provide the existing Rust/C prerequisites plus **pkg-config and libxkbcommon-dev**. Neither libwayland-dev nor a separate protocol XML package is needed.

`apt-get -s --no-install-recommends install pkg-config libxkbcommon-dev` proposed five new packages (the two requested plus libpkgconf3, pkgconf and pkgconf-bin), zero upgrades and zero removals. The owner subsequently installed exactly those five packages on serverstation without refreshing metadata. APT history and installed package status confirmed the transaction. pkg-config 1.8.1 resolved xkbcommon 1.6.0. The Ubuntu WSL checks used local, checksum-verified extracted linker and development files under ignored build storage. No package scripts ran.

The runtime shared objects from GNU `ldd` are libc.so.6 and libgcc_s.so.1 for the CLI, plus libm.so.6 and libxkbcommon.so.0 for Home, with the x86_64 dynamic loader. Native inspection confirmed the same library split. Review [executable sizes and allocation limits](PERFORMANCE.md#t10-workspace-home) separately from runtime PSS.

## T13 Workspace Shell

The [shell manifest](../crates/workspace-shell/Cargo.toml) adds two direct registry edges already reviewed under T10. Both disable defaults. SCTK 0.21.1 supplies Layer Shell dispatch, outputs, region and surface ownership and shared-memory slots. Its re-exported Wayland client 0.31.15 and wayland-protocols-wlr 0.3.12 already appear in the lock. rustix 1.1.7 with std and event supplies safe blocking poll. The local desktop-session library shares only private protocol definitions and framing. The supervisor still has zero third-party dependencies.

On WSL x86_64 GNU, `cargo tree --locked -p workspace-shell --prefix none -e normal,build --no-dedupe | sort -u` gives 36 distinct entries including two local packages, two direct third-party packages and 32 transitives. Cargo added only the local member to the lock. No new transitive versions, build scripts, native prerequisites or license families. Use the T10 sources, licenses and maintenance review above and refresh advisory and redistribution checks before packaging. A workspace build unifies SCTK features with Home and the resulting shell ELF also lists libxkbcommon.so.0. The shell itself requests no keyboard support.

Binding raw protocols separately would duplicate lifecycle work. The immutable pixel needs neither tiny-skia rasterization nor Skrifa outlines. Reassess both existing crates for visible content. Launcher search will also need an editing, shaping, fallback and accessibility review. No second toolkit, image decoder, font stack, calloop worker or workspace-ui crate is needed. Shell tokens have no Home consumer yet. A separate binary adds build and process cost, while an absent shell leaves the original pair usable. Retire a development build by ending its session and removing its isolated binaries. There is no service or persistent shell state.

## T14 static PNG

Keep SCTK slots and rustix in the shell. Home disables tiny-skia's PNG support. Neither Skrifa nor the T13 lock provides a decoder. Use [image-rs/png](https://docs.rs/crate/png/0.18.1) directly from crates.io with defaults disabled. This maintained, fuzz-tested Rust codec (MIT OR Apache-2.0) exposes decode limits and checksum checks without a general image framework, native decoder or additional formats. Direct sampling into shared memory avoids an intermediate RGBA pixmap. Keep the encoder for tests only. Reject unsupported formats, cap input and output separately and review advisories and notices again before packaging. Removing the codec leaves the solid fill and existing Wayland stack.

The T13 Linux tree command now reports 45 entries. The shell adds png 0.18.1 and seven new transitive versions including crc32fast 1.5.6, fdeflate 0.3.7, flate2 1.2.0, adler2 2.0.1, simd-adler32 0.3.10 and miniz_oxide 0.8.9 and 0.9.1. All eight offer MIT. flate2 uses its default Rust backend. The tree also reuses cfg-if 1.0.5 from the workspace. Cargo.lock adds eleven registry versions including adler32furious, sirocco and zlib-rs outside the selected Linux tree. The explicit rustix fs feature supplies safe file flags. No new native prerequisite or supervisor dependency. See [build size and memory](PERFORMANCE.md#t14-desktop-background).

## T15 panel

Reuse T10's SCTK XKB feature, tiny-skia and Skrifa. The local workspace-ui member holds the two clients' common bounded font loader, outline cache, measuring and BGRA text drawing. Home keeps its layout and palette. rustix net supplies nonblocking Unix sockets and peer credentials. The supervisor remains standard-library only. No additional native package, font distribution, GUI framework or service is required.

The existing IPC exchange recognizes fixed replies up to 64 bytes. It cannot decode arbitrary escaped titles or nested trees. Use [serde_json](https://github.com/serde-rs/json) 1.0.158 with default std support. The maintained Serde project provides JSON decoding with depth checks and permits avoiding a custom parser and generated Sway bindings. Use a temporary Value per bounded frame and retain only the compact model. The locked Linux tree adds serde_core 1.0.230, itoa 1.0.19 and zmij 1.0.23 and reuses memchr. All four new Linux packages offer MIT. All except zmij also offer Apache-2.0. The lock also records serde and serde_derive 1.0.230 outside the selected Linux graph.

The T13 tree command now reports 69 entries including three local packages. Review Cargo checksums, upstream maintenance, notices and advisories again before redistribution. See [combined release size and memory](PERFORMANCE.md#t15-top-panel-and-taskbar). Removing the panel allows dropping the JSON edge. Home still needs the shared typography and XKB stack.

## T16 Application Launcher

No manifest, lockfile, crate, native library or feature changes. The standard-library Desktop Entry subset in desktop-session is shared with workspace-shell. It keeps the supervisor independent of graphical libraries. A general desktop database or launcher would bring additional formats, activation paths and cache maintenance outside the approved subset. The parser and Linux execve boundary need ongoing review against the [supported rules](APPLICATION_LAUNCHER.md#entry-policy) and negative fixtures.

Reuse SCTK keyboard events, Layer Shell, rustix poll, tiny-skia, workspace-ui and Skrifa. Bounded scalar editing and local outlines provide basic localized text. Shaping, IME and accessibility integration remain limitations. Reuse the locked Rust png codec with size and format limits. The theme search does not require an SVG renderer, downloaded artwork or a theme daemon. Existing license and maintenance reviews apply. Recheck advisories before redistribution. See [executable changes and memory](PERFORMANCE.md#t16-application-launcher).

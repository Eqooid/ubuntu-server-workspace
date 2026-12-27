# T04 · Graphical dependencies and desktop architecture

**Proposed for owner review, 2026-12-28.** Try **Sway alone** on the local VM console first.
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
- **Current inspection gap.** Three resolved SSH attempts to `ubuntu-dev` timed out
  before login. No guest command ran. Index presence, dates, enabled pockets, installed
  versions, local fonts and all APT outcomes remain unknown. Public records cannot
  determine the candidate selected by the VM.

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
| Existing OS / reusable | Recheck systemd-logind, udev, runtime, libc6, libsystemd0, libudev1, polkitd and fonts. No current installed inventory |
| T05 runtime | Request only sway with recommendations omitted. Remaining direct names beyond shared five are libcairo2, libevdev2, libgdk-pixbuf-2.0-0, libgl1-mesa-dri, libglib2.0-0t64, libinput10, libjson-c5, libpango-1.0-0, libpangocairo-1.0-0, libpcre2-8-0, libsystemd0, libudev1, libwayland-server0, libwlroots12t64, libxcb-icccm4, libxcb1, polkitd and swaybg |
| Backend | Resolve libdrm2, libgbm1, libegl1, libgles2, libvulkan1 and [libseat1](https://packages.ubuntu.com/noble/libseat1) (0.8.0-1) through package dependencies. Check keyboard data and cursor theme |
| T09 terminal | Foot adds init-system-helpers, libfcft4t64, libfontconfig1, libutf8proc3 and ncurses-term to the shared five. Verify FreeType, fallback glyphs, terminfo and user units |
| T10 client | Local fonts and libxkbcommon0. Review accessibility bus and at-spi2-core separately |
| Build only | Stable Rust, linker, pkg-config and libxkbcommon-dev for XKB. Check libwayland-dev for native backend only. wayland-protocols supplies XML for builds that need it |
| Optional / diagnostic | XWayland only for a later justified X11 need. Weston and wayland-utils diagnostic only. No remote backend. Defer labwc and Alacritty |
| Unnecessary initially | Sway recommends foot, sway-backgrounds and wmenu. Omit all three at T05. No bar, locker, portals, display manager or new seatd service planned |

**No APT simulation ran.** Sway, Foot, their combined set, labwc, Weston,
Alacritty and Sway with recommendations were all unreachable. Before provisioning,
compare installed versions and manual package marks against local policy, show and
depends data. Check index Release dates and coverage. Use unprivileged
`apt-get -s --no-install-recommends install sway` as the model for each minimal set,
both names together for the union, then simulate Sway with recommendations enabled.
Record unique new packages, reused providers, upgrades, downgrades, removals, download
and installed deltas per transaction. **All are unknown**, including service effects.
Never sum separate transactions. Verify actual post-install cost separately.

**Stop for review** on removals, unexpected upgrades or downgrades, server changes,
display manager, new activation or conflicting policy. Check polkitd activation,
seatd dependencies, Foot user sockets and defaults even with recommendations disabled.
Installed helpers need not run. Conversely, missing fonts, cursor resources, keymaps
or driver modules can leave a valid package transaction unusable.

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

## Proposed T05 experiment · owner approval required

1. **Before any change**, recover VM access, verify versions, service and activation
   baseline, installed/manual package inventory, free space and simulations above.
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
6. Compare package marks and service state with the inventory. Simulate removal of
   newly introduced, unused packages only. Inspect reverse dependencies and require
   approval before removal. Never blanket autoremove or delete existing configuration.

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
does not certify continuous link availability or substitute for the missing guest inventory.

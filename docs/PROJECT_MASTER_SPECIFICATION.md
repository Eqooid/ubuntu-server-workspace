# Ubuntu Server Workspace · Lightweight Linux Desktop Environment

## Project Master Specification v1.1

**2026-12-31 · Owner-approved planning scope · Independent review pending**

| Application | Disposition |
|---|---|
| 0.1.0 Developer Preview | [T01–T12 closed with conditions](#201-developer-preview-closure). Private local use accepted. Public release on hold. |
| 0.2.0 — Desktop Shell Experience | [Shell requirements](#24-desktop-shell-experience) and [T13–T22 roadmap](#202-planned-milestones-for-020) approved for planning only. No implementation authorized. |

Ubuntu Server remains a CLI-first host. The preview lets an ordinary user start a small Wayland session, use a terminal and a native Rust window, then return to the shell. The next version aims to make this a practical lightweight desktop with a distinct identity, application discovery, window management and essential navigation by keyboard and mouse. The host must remain useful without the desktop installed or running.

### Authority and change control

This document consolidates the original project brief, the three-page Bab-01-Desktop-Linux.pdf planning record, the Anti-AI-Slop instructions and the Visual Identity & Design System v1.0.0 proposal. It applies only to this desktop project. The existing DevOps CLI, Ubuntu learning tools and personal AI ecosystem have independent releases.

| Mark | Meaning |
|---|---|
| A | Established user requirement or explicitly endorsed direction. Remains binding during planning. |
| P | Historical proposal marker. D1–D6 define what was approved. Candidates still require qualification. |
| F | Non-binding future direction, outside both application versions. No implementation or dependencies authorized. |
| Open | Decision deliberately left to a later review with evidence. |

A heading's mark applies to its contents unless a narrower mark appears. This is the canonical requirements document. “First release” and “initial” in the v1.0 decisions refer to 0.1.0. Read [architecture](ARCHITECTURE.md) for implemented behavior and [release evidence](RELEASE.md) for qualification. Earlier proposals and milestone checklists describe their own stage.

Preserve stable requirement IDs. Record any change with date, rationale, affected IDs, resource and security impact, tests and owner decision. Update this document before expanding scope. Conflicts go to the owner. A task prompt cannot silently override this baseline.

### Approval register

| ID | Approved decision | What approval settles |
|---|---|---|
| D1 | Use the lifecycle and boundaries in §§4–7. Make the first Rust client a small session information window with a keyboard-accessible exit action. | Exact functional slice and recovery behavior |
| D2 | Evaluate Sway, Foot and a Rust Wayland client first. Use the qualification criteria in §8. | Evaluation order only. Final stack remains open through T04–T05. |
| D3 | Ratify the detailed visual values and accessibility rules in §§15–16. | Shared defaults wherever applicable. No extra views in the first release. |
| D4 | Apply the measurement protocol and release gates in §§13, 18 and 23. | Units, statistics, thresholds and evidence |
| D5 | Adopt the privilege, engineering, task and review rules in §§14, 17–20. | Workflow and quality bar |
| D6 | Adopt the scope exclusions and future boundaries in §§9–12 and 21. | Keeps managers, integrations and profiles out of v0.1.0 |

The [v1.0 baseline at T12](https://github.com/Eqooid/ubuntu-server-workspace/blob/cadada89af9308b5a2ce549646a1e81ccc9aa82f/docs/PROJECT_MASTER_SPECIFICATION.md) preserves D1–D6 and the original T01 authorization including T01-D1 through T01-D10. This specification alone authorizes no commands, installation, repository creation or host changes.

**v1.1 change record.** The owner closed T12 conditionally and approved planning for a usable shell. For 0.2.0 only, §24 extends FR-05–10 and supersedes FR-07's single-window limit, mandatory Home startup and §21's panel and launcher exclusions. §§15–16 refine D3. §13 revises development targets under D4 while retaining the release limits. §§19–20 update D5 sequencing. Extra surfaces, local entry parsing and new child lifetimes require bounded resources, launch validation and recovery tests. §23 maps the evidence due before release.

## 1. Vision and objectives · A

Build a lightweight, modular native Linux environment for machines whose primary work continues without a desktop. Keep the console as the default interface. Add graphics on demand for local work. Preserve capacity for application hosting, containers, databases and model inference.

1. Keep CLI boot, local recovery and existing SSH access independent of the desktop.
2. Deliver a complete start, use, exit and recovery cycle before adding management features.
3. Minimize additional idle memory, CPU time, GPU activity, background work and dependencies.
4. Keep operation offline and local by default, with no mandatory telemetry, cloud account or AI.
5. Make the system understandable to maintainers through explicit process ownership, small modules and reproducible measurements.
6. Allow future operators to inspect remote machines from one console without installing this desktop on every host.

For 0.2.0 keep native Rust project interfaces, Wayland-first graphics, explicit ordinary-user startup, low idle CPU and memory, predictable shutdown and recovery, offline installed operation and a simple Debian install and upgrade path. Building a Linux distribution, requiring remote services or running a permanent desktop daemon is outside scope.

## 2. Target users and workflows · A / F

| User | Starting condition | Successful outcome | Horizon |
|---|---|---|---|
| Homelab owner | Server boots to a local TTY | Starts graphics manually, uses terminal, returns to original shell | A |
| Operator of a displayless host | Existing SSH or console access | Uses shell normally. No graphical initialization or unattended prompt | A |
| Developer | Clean Ubuntu VM and ordinary account | Builds headless foundation, measures overhead and reproduces failures | A |
| Server administrator | Optional software missing or unreachable | Distinguishes installation, permissions and runtime failures | F |
| AI workstation operator | Model serving on a separate GPU machine | Inspects remote state without running an additional desktop there | F |
| Maintenance operator | Planned change to one named host | Reviews target and impact, approves once for that operation, checks result | F |

The project assumes a technically competent local operator. Multi-tenant administration, centralized identity and fleet orchestration are outside this baseline.

## 3. Operating systems and hardware · A

| Environment | Role | Evidence required |
|---|---|---|
| Ubuntu Server 24.04 LTS, CLI boot | Primary OS | Clean boot before and after testing |
| VirtualBox Ubuntu Server guest | First isolated development and recovery target | Record guest configuration, graphics controller, acceleration, display size and renderer |
| Older Intel Core i5 9th generation, 8 GB RAM, no discrete GPU | Low-resource server | Test physical display path when available. Otherwise certify headless behavior only |
| 32 GB DDR4, RTX 3060 12 GB | AI workstation | Separate physical GPU and workload measurements before claims |
| No usable graphical device or local seat | Headless host | Shell and SSH unaffected, graphical start declines safely |

**P.** Start with x86-64. An integrated GPU, virtual adapter and a machine with no usable display are different cases. Record actual devices and driver versions. No minimum RAM guarantee follows from these examples. Other distributions, ARM, WSL, remote graphical sessions, multiple seats and multi-monitor certification remain open.

## 4. Functional requirements

FR-01–12 define the first release. Carry them forward with the version-specific changes in [FR-13–20](#24-desktop-shell-experience). The [CLI contract](../README.md#runtime-readiness) now fixes commands, streams and exit statuses.

| ID | Requirement | Status |
|---|---|---|
| FR-01 | Preserve CLI boot. Never auto-start a graphical login, change the default boot target or require a display manager. | A |
| FR-02 | Provide a Rust session executable with ordinary-user help, version, argument errors and exit status without graphical initialization. | A |
| FR-03 | Support explicit manual startup from a suitable local console. Reject unsupported contexts before modifying session state. | A |
| FR-04 | Check user, active TTY, seat access, graphics and input access, runtime directory, dependencies and existing sessions. Report the failing check and a safe next step. | P |
| FR-05 | Launch one existing Wayland compositor with minimal project configuration. Verify readiness before launching clients. | A |
| FR-06 | Provide a documented keyboard shortcut to open one supported terminal. Closing the terminal alone leaves the session usable. | A / P for close behavior |
| FR-07 | Display one native Rust component. Proposed contents are local host, session state, terminal shortcut and an exit action. No live metrics or permanent panel. | A / P for contents |
| FR-08 | Offer a compositor-level exit shortcut independent of the Rust client. Confirm exit if it could interrupt work. | P |
| FR-09 | Stop owned clients and compositor, reap children, release temporary state and return to the invoking shell. Preserve unrelated processes. | A |
| FR-10 | Handle failed checks, startup timeout, unavailable terminal, client exit, compositor crash and interruption without restart loops. | A |
| FR-11 | Keep another TTY and previously configured SSH usable. No network is required to start, operate or exit. | A |
| FR-12 | Document installation prerequisites, startup, controls, exit, failure recovery, measured resource cost and removal. | A |

**Observable outcomes.** Help, version, successful checks and orderly exit return success. Invalid input, failed checks, failed session launch, unexpected compositor death and incomplete cleanup return a nonzero result with concise diagnostics on the error stream. Distinguish the original cause from cleanup failures. No automatic package repair.

## 5. Non-functional requirements · A

| ID | Contract |
|---|---|
| NF-01 | No project desktop daemon, UI polling, compositor, resident GUI agent or asset loading when inactive. |
| NF-02 | Run normal operations as an ordinary user. Keep installation and privileged maintenance separate. |
| NF-03 | Keep core operation independent of internet, Docker, database, AI, web engine and remote identity. |
| NF-04 | Bound waits, buffers, retries, logs and caches. A failed optional module cannot disable recovery. |
| NF-05 | Use native keyboard-first interactions, local assets, readable states and consistent layouts. |
| NF-06 | Every release documents measurements, limitations, supported environments and reproduction steps. |
| NF-07 | Preserve user configuration, running workloads and host access across successful and failed sessions. |

**P.** Maintain one implementation of each operation, use small typed interfaces at real system boundaries and introduce no service, IPC layer or plugin framework without a measured need.

## 6. System architecture · A direction, P decomposition

| Layer | Responsibility | Boundary |
|---|---|---|
| CLI entry | Parse intent, show help and diagnostics, select operation | No display connection on informational paths |
| Session controller | Check readiness, coordinate child lifetimes, report result | Owns only this invocation's resources |
| Linux adapters | Inspect runtime, seat and capability state, supervise processes | Isolate OS-specific behavior and error translation |
| Existing compositor | Manage windows, input, focus, workspaces and output | Separate process using project configuration |
| Wayland clients | Standalone terminals and Home, plus the planned shell in 0.2.0 | Consume compositor events, never manage device permissions |
| Future management modules | Inventory, application actions, remote operations | Independent of rendering and session lifetime |

Wayland carries client surfaces and input events. The compositor uses the Linux graphics and input stack. The Rust client draws its own content. The project does not implement a compositor, input driver or display server in the first release.

### Session lifecycle · First release

1. **Idle.** The invoking shell owns the terminal. No project desktop process is resident.
2. **Checking.** Validate FR-04 as the current user. Reserve a per-user session identity atomically. A second start must fail without disturbing the first.
3. **Starting.** Track owned children immediately. Use a bounded readiness check tied to the new compositor. A fixed delay or an unrelated Wayland socket is insufficient.
4. **Active.** Show the Rust client and allow terminal launch. Keep an independent exit binding. A terminal launch failure yields a diagnostic and permits retry. If the required Rust client fails, end the session cleanly and report the failure.
5. **Stopping.** Refuse new launches. Request orderly client shutdown, then compositor termination. Wait within bounded deadlines. Escalate only for verified owned processes. Report possible loss of unsaved terminal work before voluntary forced closure.
6. **Recovering.** On partial startup, interruption or crash, run the same repeatable cleanup. Release owned runtime files, restore terminal state and report unresolved resources. Never delete another session's socket or kill by executable name.
7. **Returned.** Restore the original shell, release the session reservation and exit with the appropriate result. A stale reservation may be reclaimed only after ownership and liveness checks.

See [T07–T10](ARCHITECTURE.md#t07-foreground-session) for peer verification, deadlines, direct-child supervision and reservation release. An uncatchable kill cannot invoke cleanup inside the killed process. Preserve [manual recovery](../README.md#shutdown-and-recovery). Do not promise automatic cleanup on power loss.

## 7. CLI, TUI and GUI boundaries

| Interface | Allowed responsibilities | Exclusions | Horizon |
|---|---|---|---|
| CLI | Help, version, validation, explicit session control and diagnostics | No graphical initialization for headless operations | A |
| TUI | Keyboard lists, selection and text output over shared operations | No compositor, graphical fonts, required true color or special glyphs | F |
| GUI | Native presentation, focus and interaction while session is active | No exclusive business rules, credential store or persistent infrastructure work | A |
| Future automation | Stable structured output, documented errors and noninteractive read paths | No implicit confirmation, interactive prompt in unattended mode or arbitrary privileged execution | F |

**P.** Share domain results in process where practical. A GUI can be absent, closed or restarted without interrupting an existing server workload. Work intentionally launched inside a terminal may end with that terminal. Clearly distinguish such work from independent host services. No mandatory backend server, socket API or RPC bridge.

## 8. Technology stack and dependency strategy

| Area | Decision | Status |
|---|---|---|
| Primary language and build | Rust, Cargo workspace, Linux-native interfaces | A |
| Toolchain | Stable Rust supporting edition 2024, track minimum supported version and lock application dependencies | P |
| Display | Wayland with an existing compositor | A |
| Preview stack | Minimal Sway and standalone Foot, retained for 0.2.0 | A |
| Alternatives | Weston for backend diagnosis, labwc if floating windows or compatibility justify it | Open |
| Native Rust surface | [Workspace Home stack](DEPENDENCY_REVIEW.md#t10-workspace-home). Evaluate reuse for the shell under FR-13. | A / P for reuse |
| Custom compositor | Smithay only after a separate feasibility review | F |
| Data | No database. Start with minimal project-owned configuration and ephemeral session state | A / P for storage details |
| Excluded core | GNOME or KDE dependency, Electron, embedded web runtime, mandatory containers, AI and network services | A |

**P · Dependency review.** Prefer the standard library and existing host facilities when sufficient. Record purpose, alternatives, source, license, maintenance, security exposure, build cost, transitive packages, runtime memory and removal path. Separate build tools from runtime requirements. Audit default features. Keep graphical dependencies outside the T01 build and later headless execution paths. A local build may require fetching packages during provisioning. Installed runtime must work disconnected.

[T04](DEPENDENCY_REVIEW.md) compared compatibility, keyboard behavior, text quality, scaling, accessibility, idle cost, failure recovery and licensing. [T05 and NV01](SWAY_EXPERIMENT.md) distinguish the archived VM experiment from conditional physical evidence. A toolkit that cannot provide essential text or accessibility behavior needs a documented alternative before adoption. No simultaneous support commitment for competing compositors.

## 9. Application and Dependency Manager · F

The first release checks only its own prerequisites and explains missing items. The future manager coordinates existing installation mechanisms. It will not maintain a package repository, dependency solver or automatic update daemon.

| Stage | Proposed behavior |
|---|---|
| Discover | Inspect the selected host only when needed. Identify application, provider, installed version, supported capabilities and last check. |
| Classify | Separate absent, present, incompatible, stopped, inaccessible, unsupported, unreachable and unknown. |
| Plan | Show host, trusted source, package or image, expected changes, privilege, service impact and recovery options. |
| Approve | Require explicit consent to the exact plan. Reconfirm if host, version, source or operation changes. |
| Execute | Delegate to an approved provider such as APT or an existing Docker workflow. Respect package locks and cancellation boundaries. |
| Verify | Recheck installed version, accessibility and intended service state. Distinguish installed from healthy. |
| Recover | Report partial changes, retained data and safe next steps. Do not promise universal rollback. |

Example — a missing Docker executable yields “Not installed” only when absence is confirmed. A stopped daemon, denied socket, unreachable remote host and missing client require different messages. Do not install Docker in response to any of those states automatically. Removal, upgrades, repository additions and persistent group changes each need explicit scope.

## 10. Agentless Remote Node Management · F

Use an operator-initiated SSH connection to the configured host. The remote node needs an existing SSH service, authorized account and the tools required for the selected operation. No project agent, desktop, port listener or periodic discovery service is required on the node.

- Store a local alias, role and reference to existing SSH configuration. Delegate authentication to the established SSH client and key or agent workflow.
- Check host identity before actions. A changed host key stops the connection. First contact requires explicit trust handling.
- Start with read-only capability detection. Do not assume Docker, systemd, GPU tools or Ollama are available.
- Bind results, confirmations and caches to node identity. Cancel or discard outstanding results after switching hosts. Never fall back silently to localhost.
- Bound connection time, execution time, parallelism and output. Retry safe reads only. After an interrupted write, mark outcome unknown and reconcile before any repeat.
- Display host, operation, resource and impact at confirmation. Redact secrets from events and diagnostics.
- Reuse connections only within an authorized context. Close idle subscriptions and connections. No SSH tunnel is opened at desktop startup.

Future acceptance requires two distinct test nodes, a host-key mismatch, missing utility, denied permission, timeout, stale response and interrupted change. No writes may reach the wrong machine.

## 11. Homelab and AI server integration · F

| Location | Intended role | Boundary |
|---|---|---|
| Daily workstation or local console | Operator entry point | Desktop runs only where a graphical session is wanted |
| Server workstation | Infrastructure, containers and optional knowledge services | Can remain entirely headless |
| AI workstation | Ollama inference, GPU and model workloads | Can remain entirely headless while another machine inspects it |

These are roles, not an installation mandate. No central always-on desktop controller is required. If the operator works at the server console, the optional desktop can run there and inspect the AI host remotely.

Read host health, CPU, memory, disk and service state first. Add GPU utilization, VRAM, temperature and model runtime status only when supported. Prefer SSH for host information and an explicitly configured private or tunneled Ollama endpoint for model metadata. Never expose a new network port by default. A status request must not load a model, start inference or wake an inactive workload unnecessarily.

Hermes remains the external orchestrator, Elyqreth its separate UI, RAGFlow the knowledge engine and Ollama the model runtime. DevOps CLI retains deployment logic. Future integrations should call supported interfaces and preserve their approval rules. No embedded agent, vector store, model runner, duplicate deployment engine or dependency on unrelated personal applications.

## 12. Operating profiles · P / F

Hardware targets describe where the software runs. Operating profiles describe how it behaves. The first release provides headless idle and manual desktop operation without a profile engine.

| Profile | Default behavior | Limits | Horizon |
|---|---|---|---|
| Headless | CLI boot, existing SSH available, desktop absent | No project daemon, renderer or monitoring loop | A |
| Developer | Manual desktop, terminal, keyboard controls | Additional tools start only on demand | P name, F profile |
| AI Compute | Prefer headless, minimize GPU activity, allow remote inspection | No model loading, service changes or persistent GPU polling from profile selection | F |
| Maintenance | Explicit diagnostics and scoped administrative actions | No automatic elevation or background repairs | F |

Future profiles may choose visible tools, refresh policies and optional service plans. Switching profiles must preserve active workloads. Persistent service changes require a separate plan and approval. No automatic profile switching based on inferred hardware.

## 13. Performance budget

### 13.1 Release limits and accounting

Apply the hard requirements to each valid trial under §18.2. Optimization goals and review points prompt investigation. They cannot grant a pass or change a limit. [T11 evidence](PERFORMANCE.md#t11-native-qualification) applies only to 0.1.0.

| Metric | Established requirement | 0.1.0 goals and review points |
|---|---|---|
| Inactive desktop | Zero project desktop processes, polling and graphical overhead | Verify after every cycle |
| Complete additional idle RAM | Strictly below 300,000,000 bytes, approximately 286.10 MiB | Aim ≤150 MiB. Review above 250 MiB |
| Combined idle CPU | Average strictly below 1% of one logical CPU | Aim ≤0.5% |
| Exit | Zero surviving desktop-owned processes | Check immediately and again after 60 seconds |
| Startup and shutdown | Fast and bounded | Aim ≤3 seconds each, measured separately |
| GPU | Minimal idle impact | At one 1080p display aim ≤128 MiB additional dedicated VRAM, review above 256 MiB if measurable |
| Rendering | No needless continuous redraws | Zero application-requested frames while static after settling |

**Accounting.** Count the supervisor, compositor, required Rust surfaces, one idle Foot with its shell and attributable helpers together. Use aggregate proportional set size (PSS) of the session plus positive PSS changes in attributable shared services relative to the installed CLI baseline. Avoid counting the same process twice. Report system memory change separately and investigate unexplained increases. Do not use rounded MiB to decide the decimal byte limit. Report unavailable counters as unavailable. Shared GPU memory must not be counted twice.

Calculate CPU as 100 × combined user and system CPU seconds divided by wall seconds, including short-lived children. Do not divide by processor count. Report compositor and display activity separately from application redraw requests. System cursors or unrelated clients may generate frames.

**Historical v1.0 diagnostic allocations.** Compositor 60 MiB target, 100 MiB review. Future shell and panel 60/100 MiB, TUI 20/40 MiB, additional management app 60/100 MiB. Measure future apps separately.

### 13.2 Proposed 0.2.0 targets

These replace earlier component and timing goals for shell development. Retain the 250 MiB RAM review point and the dedicated VRAM goal and review point in §13.1.

| Component | Investigate above this idle PSS |
|---|---:|
| Rust supervisor | 1 MiB |
| Sway | 100 MiB |
| Workspace Shell | 15 MiB |
| Static wallpaper, attributable share | 12 MiB |
| Workspace Home when open | 8 MiB |
| Foot and Bash together | 15 MiB |

Attribute wallpaper by a matched comparison against the solid fallback. If already included in shell or compositor PSS, report its share separately without adding it again. Component figures are diagnostic and cannot be summed into a release allowance.

| Development condition | Optimization goal |
|---|---:|
| Desktop with shell and wallpaper, no applications | ≤130 MiB |
| Same desktop with one idle terminal | ≤150 MiB |
| Same desktop with Home and one idle terminal | ≤170 MiB |
| Combined idle CPU, one logical CPU | ≤0.5% |
| Startup to usable shell | ≤2.5 s |
| Confirmed exit to restored CLI and cleanup | ≤1 s |

The minimal complete session includes the active shell, panel, indicators, default wallpaper, one idle terminal and all other required components. Include Home whenever required or running. Measure the Home-open case separately once Home becomes optional. Apply §13.1 accounting throughout. A bare panel or a missing wallpaper cannot stand in for the default session.

At T21 record matched service PSS including logind, udev, D-Bus and the user manager. Report observer CPU and peak RSS separately, retain overhead in system totals and investigate interference or a missed observer goal. Record renderer, dedicated VRAM, shared buffers, GPU activity and application frame requests independently. Missing counters stay unknown, never zero. Incomplete mandatory accounting keeps G5 open.

## 14. Security and privilege management · A principles, P controls

The trusted operator requests a specific operation on a specific host. Treat arguments, paths, environment values, logs and remote responses as untrusted input. Protect host availability, local files, SSH credentials, session sockets and active workloads.

| Boundary | Required control |
|---|---|
| Normal startup | Ordinary local user with a valid seat. Reject privileged graphical startup. Never weaken graphics or input device permissions to pass checks. |
| Process launch | Fixed program identity and structured arguments. Validate values and avoid constructing shell commands from arbitrary text. |
| Runtime state | Private user-owned runtime paths, verified ownership and safe file creation. Reject unsafe links and foreign session state. |
| Cleanup | Track owned process identities and files. No global process matching, broad deletion or manipulation of unrelated sessions. |
| Secrets | Use existing OS and SSH facilities. Never persist passwords, private keys, tokens or complete environments in project logs. |
| Privileged changes | Separate preparation, explicit approval, narrowly scoped elevation, execution and post-check. No permanent root process or blanket passwordless access. |
| Network | No mandatory listener, telemetry, automatic host scanning or external requests. Remote actions explicitly opt in. |
| Diagnostics | Concise cause, stage, target, result and recovery advice. Bound retention. Sanitize untrusted terminal control sequences. |

No lock-screen security claim until a real locker has been integrated and tested. Do not bind a shortcut that suggests protection without enforcing it. Use a separate test VM for privileged setup and recovery experiments. An existing SSH connection is a possible recovery channel, never a prerequisite for local operation.

## 15. Approved visual identity and detailed design system

**A.** Minimal Industrial with Graphite & Steel Blue. Dark by default with a light counterpart. Keep the interface professional, calm and technical. Reserve Retro Cyber Pixel Art for the static desktop background (§15.7). Use compact keyboard-first controls, monochrome outline icons, restrained accents, local assets and functional hierarchy. All project application text and repository documentation must be in English.

**P · D3.** The following tables are the consolidated design token reference. Values apply to project-controlled surfaces. Let native decorations, terminal preferences and accessibility settings take precedence when appropriate. Components consume semantic roles. Palette ramps are references for maintainers.

### 15.1 Reference palette ramps

| Ramp | Ordered stops and HEX values |
|---|---|
| Graphite deep | 1000 #111417 · 950 #15191D · 900 #191E23 · 850 #1D2329 · 800 #222930 · 750 #282F37 · 700 #303841 |
| Graphite middle | 650 #39434D · 600 #46525E · 500 #5C6B79 · 400 #8195A7 · 350 #97A8B8 |
| Graphite light | 300 #B5C0CA · 200 #CFD7DE · 100 #E6EBEF · 50 #F3F5F7 · White #FFFFFF |
| Steel deep | 950 #192A38 · 900 #223747 · 850 #303C48 · 800 #294C68 · 700 #305A7C · 600 #38668C |
| Steel light | 500 #497FAA · 400 #679BC5 · 300 #91BFE5 · 200 #B4D4ED · 100 #DCEAF6 · 50 #EEF5FA · Ink #245C89 |
| Neutral | 0 #FFFFFF · 25 #F8FAFB · 50 #F3F5F7 · 100 #EAF0F4 · 150 #E1E7EC · 200 #D4DCE3 · 300 #BEC9D3 · 400 #718495 · 500 #536575 · 600 #435362 · 900 #202830 |

### 15.2 Semantic tokens

**Approved initial 0.2.0 dark tokens.** These values supersede the corresponding dark defaults below for new shell work. Keep the light counterpart, unmapped roles and accessibility requirements. Use Steel Blue for accents, with the separate focus color for keyboard navigation. A subtle border cannot be the only control boundary when its contrast is insufficient.

| Role | Value | Use |
|---|---|---|
| Background | `#171B20` | Desktop fallback and window background |
| Panel | `#1D2329` | Top panel |
| Surface | `#222930` | Menus, dialogs and toolbars |
| Hover | `#2B3540` | Pointer hover |
| Border | `#35414D` | Subtle dividers |
| Primary text | `#E6EBEF` | Main labels |
| Secondary text | `#A6B2BE` | Supporting information |
| Steel Blue | `#6096BA` | Selected and active accents |
| Focus indicator | `#91BFE5` | Focus ring |
| Muted Cyan | `#63B8CC` | Informational accents |
| Success | `#79B894` | Confirmed success |
| Warning | `#D4AB68` | Attention required |
| Danger | `#D97979` | Errors and destructive actions |

Test each adjacent pair under §15.6. Adjust individual combinations for readability, record the changes and retain non-color cues. Do not assume white text works on the new accent.

**D3 reference for 0.1.0 and inherited roles.** Grouped roles share values but keep independent meanings.

| Role | Dark | Light |
|---|---|---|
| surface.desktop | #15191D | #EAF0F4 |
| surface.window | #191E23 | #F3F5F7 |
| surface.content | #191E23 | #FFFFFF |
| surface.sidebar | #1D2329 | #F3F5F7 |
| surface.panel | #1D2329 | #F8FAFB |
| surface.toolbar | #222930 | #F3F5F7 |
| surface.dialog, surface.menu | #222930 | #FFFFFF |
| surface.input | #15191D | #FFFFFF |
| surface.terminal | #111417 | #F8FAFB |
| surface.tooltip | #282F37 | #FFFFFF |
| text.primary | #E6EBEF | #202830 |
| text.secondary, icon.primary, status.neutral | #B5C0CA | #435362 |
| text.muted, status.unknown | #97A8B8 | #536575 |
| text.disabled, icon.disabled, border.control | #8195A7 | #718495 |
| text.accent, icon.active, border.focus, border.selected, action.focus, status.info | #91BFE5 | #245C89 |
| text.onAccent | #FFFFFF | #FFFFFF |
| border.subtle | #39434D | #D4DCE3 |
| border.default | #46525E | #BEC9D3 |
| action.primary | #38668C | #38668C |
| action.primaryHover | #305A7C | #305A7C |
| action.primaryPressed | #294C68 | #294C68 |
| action.hover | #282F37 | #EAF0F4 |
| action.pressed | #303841 | #E1E7EC |
| action.selected | #303C48 | #DCEAF6 |
| status.success | #79C99C | #20683F |
| status.warning | #E8BF77 | #805000 |
| status.error, border.error, action.destructive | #F59898 | #A12C34 |

Use solid backgrounds. Selection needs an indicator in addition to the surface tint. Use white on filled primary actions and an independently visible boundary when needed. Destructive actions use error foreground on neutral surfaces. A new filled variant requires contrast testing. Reserve accent for focus, interactive text, selection, primary actions and actual progress. Neutral surfaces should visually dominate.

Dark and Light share layout and dimensions. Future Follow System preference falls back to Dark. Preserve focus and state when switching. No theme daemon, network access or transition. The first client may use local theme configuration without a settings screen.

### 15.3 Type scale

All sizes are logical pixels at 100% scale. Values are size / line height / weight.

| Inter role | Values |
|---|---|
| Caption, metadata | 11/16/400, 12/16/400 |
| Label, table header | 12/16/500, 12/16/600 |
| Body, button, navigation | 13/20/400, 13/18/500, 13/20/500 |
| Section and window title | 14/20/600 |
| Module and dialog title | 16/24/600 |

| JetBrains Mono role | Values |
|---|---|
| Technical small, technical | 12/18/400, 13/20/400 |
| Terminal, metric | 14/20/400, 16/24/500 |

Use Inter for the primary interface and JetBrains Mono for technical content. Retain local system fallback including DejaVu Sans and DejaVu Sans Mono. Never fetch fonts at runtime. Use sentence case, tabular numerals and right-aligned measurements. Preserve literal technical strings. Disable code ligatures by default for commands, logs and configuration. Support independent terminal scaling and missing glyph fallback. Never depend on caption text for essential instructions.

### 15.4 Geometry and icons

- Use logical pixels. Base grid 4 px. Standard spacing 4, 8, 12, 16, 20, 24 and 32 px. Use 8 between controls, 12 for panel padding, 16 between sections and 20 inside dialogs.
- Borders and dividers 1 px. Selection indicator 2 px. Focus ring 2 px with 2 px offset. Use sufficiently contrasting control boundaries for essential affordances.
- Use 2–4 px radii for controls, menus and dialogs. Keep tables and panes square. Circles only for meaningful circular controls or indicators. This replaces the v1.0 6 px dialog radius and narrows the standard spacing scale.
- Panel and title bar 32 px, toolbar 36, status bar 24, tabs 32, inputs and menu items 28, table headers 28. Sidebar 200 wide, normal range 160–280, collapsed 40. Scrollbar 10, divider hit area 8. Standard and large dialogs 420 and 640 wide, constrained to available space.
- Compact row/button/navigation heights 28/28/32. Comfortable 36/36/40. Dense technical 24/24/28. Expand for scaling and translations. Compact is default.
- Prefer a local Lucide SVG subset after §8 dependency and licensing review. Outline icons typically measure 16–18 px with a 1.5–2 px stroke. Small 14, standard 16, toolbar 16–18, navigation 18, dialog 20–24, launcher 24–32. Inherit role color, name icon-only actions accessibly and cache only used assets. No icon font.

### 15.5 Interaction and navigation

The [preview controls](../README.md#using-foot) remain the compatibility baseline. §24 defines the single panel, launcher, workspace actions and session menu planned for 0.2.0. Each essential action needs a keyboard path and an accessible pointer alternative.

**F.** Management windows use title, toolbar with persistent active host, compact left navigation, main view, optional details and status bar. Collapse secondary panes first. Show only implemented modules. Groups are System, Infrastructure, AI, Tools and Administration.

| Component | Rules when introduced |
|---|---|
| Buttons and forms | One primary operation per workflow, explicit verbs, persistent labels, inline errors, stable pending size, no duplicate submission |
| Tables | Sort and resize where useful, keyboard and context actions, preserve selection and scroll, virtualize large lists, update changed cells |
| Dialogs | One purpose, target and impact visible, safe default, contained focus, restore focus on close, no nested confirmation chains |
| Notifications | Routine results in status bar, persistent actionable failures, no unsolicited focus theft |
| Monitoring | Actual values, units, timestamp and range. Prefer tables and bars. Use trends only when history matters. |
| Loading and empty states | Static text or actual progress. Explain absent, unavailable, unsupported, stale and permission-denied states separately. Never show unknown as zero. |

Running or healthy uses success. Intentional stop or unloaded model is neutral. Processing is informational. Only a meaningful threshold or fault triggers warning or error. Never treat high inference utilization alone as failure.

**F.** Future keyboard defaults include Super+E for files, Super+M for management and Super+L only with a verified locker. Application defaults include Ctrl+K commands, Ctrl+F search, Ctrl+R refresh, Ctrl+comma settings, Ctrl+B navigation, Ctrl+Shift+H host switch, F1 help and F6 pane cycling. Preserve terminal shortcuts. Provide discoverable alternatives and resolve collisions before enabling bindings.

### 15.6 Accessibility and rendering

Target WCAG 2.2 AA contrast values as a native design benchmark. Normal text ≥4.5:1, large text and essential non-text information ≥3:1, preferred primary text ≥7:1. Minimum standard target 24 × 24 logical px. Use non-color cues, logical focus order, keyboard alternatives for dragging and accessible names and roles. Respect high contrast, reduced motion and local font preferences. Test at 100, 125, 150, 175 and 200 percent where supported. Record platform gaps.

Historical v1.0 palette calculations on selected backgrounds gave dark/light primary 9.38/12.18, secondary 6.09/6.46, muted 4.61/4.92, accent 5.78/5.78 and control borders 3.64/3.15. White on the original primary action gave 6.09. These ratios do not qualify 0.2.0. Test actual adjacent surfaces, especially focus on filled controls, disabled explanations and selection indicators.

Render on events and damage where available. Batch updates, bound caches, suspend hidden work and release unused resources. No continuous application render loop. Use immediate state changes and native cursor preferences.

**F · Visible monitoring defaults.** CPU, RAM and network every 2 seconds, GPU and VRAM 3, temperature and container statistics 5, remote metrics 5–10, model status 10, disk capacity 30, clock 60. Prefer events for container and service state. Stream logs only while open. Suspend inactive subscriptions. Separately authorized monitoring services keep their own lifecycle.

### 15.7 Default wallpaper for 0.2.0

**Pixel Horizon — Steel Blue Edition** is the approved direction. The owner holds the reference image separately. T14 is responsible for integrating the approved asset at `assets/wallpapers/pixel-horizon-steel-blue.png` after rights review. No image or substitute accompanies this plan.

Use a retro cyber pixel-art landscape with a dark graphite night sky, steel blue mountains, a pale ice-blue striped sun, a futuristic pixel skyline, muted cyan city lights, water reflections and a small black cat silhouette. Keep atmospheric detail sparse. Exclude purple and pink color directions, text and branding. Pixel Cat is a possible mascot only. Official status requires a separate owner decision.

Load locally and offline. Preserve aspect ratio with a documented crop-to-fill or fit policy. Fill exposed space with solid graphite. On missing, unreadable or invalid data use the solid Background token immediately and keep the session usable. Bound decoding and allocation. Redraw on actual output or content changes only.

## 16. Anti-AI-Slop review · A

Forbid decorative gradients in application chrome, glassmorphism, emoji interface icons, decorative dashboards and oversized controls without a usability reason. The wallpaper direction does not extend to application chrome.

Prohibit generic purple-blue gradients, glass effects, backdrop blur, neon, decorative shadows, excessive radius and pills, oversized headings, wasteful whitespace, welcome banners, hero sections, marketing language, decorative illustrations, background shapes, random icon colors, excessive cards, invented statistics, meaningless charts, needless animation, deep visual nesting and unsuitable web navigation. No dependency solely for visual effects.

Prefer tables, lists, split panes, compact navigation, context menus and toolbars. A card requires a meaningful functional boundary. Before completing each UI task record answers to all six questions.

1. Does it look like professional native Linux software?
2. What function does every visible component serve?
3. Are layout, typography, controls and states consistent with §15?
4. What can be removed without losing functionality?
5. Does measured performance respect §13?
6. Are generic generated dashboard patterns absent?

Document any justified exception before implementation with affected rule, reason, alternatives, impact, duration and owner decision. No exception is currently proposed.

## 17. Coding standards · P

- Use English for code, comments, diagnostics, documentation and review records. Explain invariants, ownership and failure handling where the reason is easy to miss.
- Begin with one workspace and one executable. Split modules by responsibility. Add crates only for real dependency isolation or reuse. Avoid empty module trees and speculative abstractions.
- Keep argument parsing, lifecycle decisions, Linux calls and presentation separate. Prefer explicit inputs, typed states and small results over mutable global state.
- Return actionable errors for expected failures. Avoid panics on user input, OS errors or unavailable services. Preserve original errors when cleanup also fails.
- Use deterministic cleanup, cancellation and bounded waits. Avoid busy loops and unbounded queues. Introduce asynchronous runtimes only after demonstrating a need.
- Prefer safe Rust. Isolate unavoidable unsafe operations, document their invariants and add focused tests. Review native bindings and external process boundaries.
- Use rustfmt, warning-free Clippy, repeatable tests and a reviewed dependency lockfile. Review dependency and binary size changes. Avoid unrelated refactors.
- Keep configuration local and minimal. Never overwrite existing user or compositor configuration without explicit consent. Document defaults, precedence and removal when configuration is introduced.

## 18. Testing and benchmarking strategy · P

### 18.1 Verification layers

| Layer | Tests | Evidence |
|---|---|---|
| Unit | Preconditions, state transitions, ownership, timeout and error mapping | Deterministic cases including repeat cleanup |
| CLI integration | Help, version, invalid arguments, exit behavior, ordinary user without display | Exit status, separate output streams and process checks |
| Lifecycle integration | Simulated unavailable child, delayed readiness, early exit, crash, duplicate start and cancellation | Event order, bounded duration and owned resource inventory |
| VM smoke test | Real local TTY, compositor, terminal, Rust window, alternate TTY, return and reboot | Environment record and reproducible steps |
| Visual review | Keyboard traversal, focus, contrast, text fallback, both themes, scaling and inactive rendering | Screenshots when useful, inspection results and disclosed limitations |
| Physical testing | Server and AI workstation under comparable conditions | Hardware-specific results with drivers and renderer |

Headless CI can verify Rust quality and simulated failures. It cannot certify a real seat, display output, driver behavior, input focus or physical GPU cost. Keep privileged experiments outside routine CI. Never destroy unrelated workloads to simulate faults.

### 18.2 Repeatable benchmark protocol

1. Record revision, build mode, toolchain, OS, kernel, CPU, memory, display resolution and refresh rate, renderer, GPU driver, VM settings, installed packages and unrelated workloads. Keep these constant across comparisons.
2. Capture clean CLI before graphical installation and installed CLI after provisioning. Report installation impact independently. Wait 120 seconds after boot and sample CLI for 300 seconds.
3. Measure compositor alone, then controller plus compositor, then Rust component, then complete session with one idle terminal. Use a release build, fixed display and consistent terminal content.
4. Allow 60 seconds to settle per graphical condition. Measure idle for 300 seconds. Proposed sampling interval is one second with the same observer in every run. Record the measurement tool's own overhead.
5. Measure startup from explicit invocation to compositor readiness and first usable Rust surface. Measure terminal launch separately. Measure shutdown from confirmed exit to restored shell and cleanup. Count surviving processes and files immediately and after 60 seconds.
6. Repeat at least five independent full cycles. Record all samples, minimum, median, maximum, anomalies and missing counters. Keep failed trials visible and explain reruns.
7. Apply the §13 limit to each valid run's mean idle RAM and mean CPU. Report peak RAM separately. Any failed limit requires investigation and a fresh documented run or an explicit specification amendment. A missed stretch target requires review, without automatically changing the hard limit.
8. Where available compare a fixed AI workload with and without the desktop on the same physical host. Record workload, throughput, latency, VRAM and variability. This optional comparison cannot become a dependency of v0.1.0.

A VM result supports only the tested VM configuration. Label every result measured, estimated, unavailable or untested. Missing mandatory evidence leaves its gate pending.

## 19. Development workflow · A

1. The owner approves one milestone in an English task brief covering applicable IDs, scope, exclusions, assumptions, risks and acceptance checks.
2. Codex verifies the repository, remote, expected base revision and working tree. Preserve unrelated work and synchronize the base by fast-forward only.
3. Codex creates and switches to a dedicated feature branch.
4. Codex implements only the approved scope. Identify any separately authorized system changes.
5. Run automated tests and relevant [quality checks](../AGENTS.md). Review the diff, dependencies, resource impact, security boundaries and documentation.
6. Commit and push the feature branch within the authorization.
7. Obtain independent GitHub review. Address findings and repeat affected checks.
8. Perform targeted native smoke testing when relevant and separately authorized.
9. For graphical work, review the actual interface against §§15–16 and record accessibility gaps.
10. Present evidence and unresolved conditions for owner acceptance.
11. Merge only with approval, then synchronize branches. Stop before the next milestone.

Keep the installed 0.1.0 Developer Preview intact. Test matching binaries from an isolated trusted development directory using explicit paths. Never mix installed and development clients. Use a separate authorized target for package transactions. Reuse valid hardware evidence where conditions are unchanged. Take lightweight observations of the affected path during development. Reserve full repeated qualification for T21 unless a specific regression warrants investigation.

Task record fields are ID, objective, linked requirements, changed files, tests and environment, measured results, limitations, remaining risks and owner disposition. Update release notes and relevant guides as behavior changes. A failed check remains visible until resolved.

## 20. Release roadmap

### 20.1 Developer Preview closure

**Final owner disposition, 2026-12-31.** T01 through T12 development milestones are complete with documented conditions. The owner conditionally accepted T12 and 0.1.0 Developer Preview for private local use on Ubuntu Server 24.04 LTS amd64. The native Rust supervisor and Workspace Home GUI run with Sway and standalone Foot. The owner confirmed Debian package installation on the existing native workstation. Public release remains on hold. There is no production certification or gate waiver.

The [five successful T11 lifecycle cycles](PERFORMANCE.md#complete-desktop-trials) averaged approximately **103.15 MiB observed session PSS**. [Mean startup](PERFORMANCE.md#latency-cleanup-and-overhead) to focused Home was approximately **1.511 s**. The mean upper bound from confirmed exit to shell return was approximately **0.102 s**. These were source-build trials. [T12 reported 103 automated tests](RELEASE.md#t12-verification-record) across 87 Rust, 12 native Python and four package tests. None of this evidence measures 0.2.0.

Carry forward the [gate record and NV01 conditions](RELEASE.md#readiness). G5 lacks complete memory accounting because four shared-service PSS counters were inaccessible. Observer CPU exceeded its development goal. Dedicated GPU memory, static redraws, exceptional recovery and independent visual acceptance remain unresolved. Verify clean-server installation, installed Home process path and installed session exit status separately. Project licensing and redistribution approval remain open.

The original milestone exit conditions below describe the planned evidence. The gate record determines what was actually verified.

| Task | Deliverable | Exit condition |
|---|---|---|
| T01 | Headless Rust foundation | Foundation checklist in §23, no GUI dependencies |
| T02 | Isolated Ubuntu VM audit | Record console, graphics, seat, runtime and recovery paths |
| T03 | CLI baseline | Reproducible clean-host and measurement plan before graphical provisioning |
| T04 | Dependency and architecture review | Document candidate costs, licensing, accessibility and compatibility |
| T05 | Standalone compositor experiment | Launch and exit using isolated configuration, record renderer and fallback decision |
| T06 | Readiness diagnostics | Positive and negative checks without automatic repair |
| T07 | Rust-controlled manual startup | Verify owned compositor readiness and duplicate-start rejection |
| T08 | Shutdown and recovery | Normal, partial start, crash and interruption tests pass |
| T09 | Terminal integration | Keyboard launch and working input, terminal close behavior verified |
| T10 | First Rust Wayland component | Useful session information and exit flow, keyboard and visual review |
| T11 | Benchmark and repeated lifecycle trials | Report complete-session budgets and residual resources |
| T12 | Release review | Resolve blocking defects, finalize guides, evidence and supported configuration |

### 20.2 Planned milestones for 0.2.0

Each milestone needs separate owner approval before implementation. The checks below supplement §19. Apply NF-01–07 throughout. See [§24](#24-desktop-shell-experience) for FR-13–20 and [§23.3](#233-desktop-shell-acceptance) for release evidence.

#### T13 — Desktop Shell Foundation

Establish a supervised native shell that can share the session with Home.

- **Scope** covers the Layer Shell foundation, shared visual tokens, event loop and lifecycle integration. Exclude finished panel features, wallpaper and the Home startup change.
- **Dependencies** include FR-05, FR-09–10, FR-13, the T10 renderer review and §§8, 14–16.
- **Deliverables** include the proposed shell member, readiness and shutdown contract, token definitions and dependency decision.
- **Acceptance** requires bounded startup, an idle event loop, intact Home fallback, independent exit and clean resource release. Headless paths stay isolated.
- **Minimum verification** exercises configure and release, a missing protocol, timeout, child failure and cleanup in fixtures. Smoke-test an isolated start and exit on Sway.

#### T14 — Desktop Background

Give the desktop its approved static background.

- **Scope** covers offline loading, scaling and fallback under §15.7. Exclude animation, downloads, replacement artwork and mascot adoption.
- **Dependencies** include T13, the owner-approved Pixel Horizon image, rights review and review of any decoding dependency.
- **Deliverables** include the approved local asset, rendering path, sizing policy and fallback diagnostics.
- **Acceptance** requires undistorted output, predictable graphite fallback and no ongoing frame requests for a static scene.
- **Minimum verification** compares wide and narrow outputs, missing and corrupt files, offline startup, settled redraws and memory against the solid background.

#### T15 — Top Panel and Taskbar

Provide persistent navigation and window context during the session.

- **Scope** covers one reserved panel, workspace switcher, active application and title, running indicators where practical and essential interaction. Exclude a dock and placeholders for later actions.
- **Dependencies** include T13–T14, FR-14, Sway state and §15 geometry.
- **Deliverables** include the panel surface, responsive layout and focus and workspace controls.
- **Acceptance** requires unobscured ordinary windows, correct active state and reachable controls as space contracts.
- **Minimum verification** checks empty and occupied workspaces, long titles, narrow and scaled outputs, pointer and keyboard switching and release of the reserved area.

#### T16 — Application Launcher

Make installed applications searchable and safe to launch.

- **Scope** covers FR-15 discovery, local icons, search, selection, launch and error handling. Exclude installation, a command prompt and unapproved XWayland support.
- **Dependencies** include T15, the supervisor launch boundary, Desktop Entry evaluation and FR-17 collision review.
- **Deliverables** include a launcher, a documented entry subset, structured launch requests and entry fixtures.
- **Acceptance** requires available results only, working Home and Foot actions, safe arguments, cancellation and retry after failure.
- **Minimum verification** tests overrides, hidden entries, missing executables, quoting, field codes, terminal entries and invalid inputs. Exercise Enter, Escape, mouse selection and a failed launch.

#### T17 — Window Management

Make windows and workspaces navigable without disrupting independent applications.

- **Scope** covers FR-16 operations and FR-17 bindings. Exclude compositor replacement and host process management.
- **Dependencies** include T15–T16, verified Sway IPC, workspace state and terminal shortcuts.
- **Deliverables** include window actions, workspace controls and a tested binding map with pointer alternatives.
- **Acceptance** requires focus and active indicators to agree, operations to affect only their intended targets and existing shortcuts to remain usable.
- **Minimum verification** uses multiple disposable windows across workspaces. Exercise every supported operation, stale targets, shortcut collisions and independent close with keyboard and mouse.

#### T18 — System Indicators

Show useful local status without changing the host.

- **Scope** covers FR-18 clock, date, connectivity and battery state. Exclude configuration, audio, brightness, Bluetooth and monitoring dashboards.
- **Dependencies** include T15, local time and power sources and network status compatible with systemd-networkd.
- **Deliverables** include read-only indicators, unavailable states and a documented update policy.
- **Acceptance** requires correct state changes, no battery control on batteryless hosts and no high-frequency idle wakeups or required NetworkManager.
- **Minimum verification** simulates minute and date rollover, link transitions, denied reads, charging and absent hardware. Check an idle panel and offline behavior.

#### T19 — Session Menu

Expose Home, version information and controlled exit in one accessible menu.

- **Scope** covers FR-19 actions, warnings and cancellation. Exclude host power actions, other sessions and locking.
- **Dependencies** include T15, T16 launch handling, FR-08–09 and the supervisor's live child state.
- **Deliverables** include the menu, About Workspace view and shared exit flow.
- **Acceptance** requires safe cancellation, protection for unfinished work, independent exit chords and return to the original CLI.
- **Minimum verification** tests all actions with keyboard and pointer, with and without disposable work. Check cancellation, confirmation, exit status and cleanup.

#### T20 — Desktop Integration

Complete the shell transition while preserving the preview's operational guarantees.

- **Scope** covers T13–T19 integration, on-demand Home, focus, shortcuts, fallback, UI and lifecycle review. Exclude new modules, package replacement and formal benchmarking.
- **Dependencies** include FR-13–20, the preview controls and the outstanding recovery and visual conditions.
- **Deliverables** include the integrated session, migration notes, binding matrix, failure cases and §16 review.
- **Acceptance** requires a usable desktop without automatic Home, working Home recall, independent terminals, consistent focus, safe failure handling and preserved CLI access.
- **Minimum verification** checks headless commands, SSH rejection, duplicate starts, offline console use, both input paths, supported scales, client loss, exit and unrelated workload survival. Simulate exceptional failures before separately authorized physical checks.

#### T21 — Performance and Stability

Qualify the integrated desktop against the unchanged hard limits.

- **Scope** covers native resource measurements, repeated lifecycle, startup, shutdown, stability and residuals. Exclude threshold changes and publication.
- **Dependencies** include T20, a declared native reference, matched baselines, observer review and §§13, 18.2 and 23.
- **Deliverables** include a reproducible report with per-trial statistics, service and GPU attribution, overhead, failures and a G5 decision.
- **Acceptance** requires at least five valid independent complete cycles meeting each hard limit with complete required evidence, restored CLI and zero owned residue. Investigate target misses separately.
- **Minimum verification** runs §18.2 across the §13.2 conditions, captures timing and frame requests, checks immediate and +60 s cleanup and independently reviews counters and missing data.

#### T22 — Debian Packaging v0.2.0

Provide a simple installation and upgrade path and assess release readiness.

- **Scope** covers the updated amd64 Debian package, upgrade from 0.1.0, installation, removal and release documentation. Exclude automatic deployment, tagging and publication.
- **Dependencies** include T20 integration, T21 evidence, FR-12, FR-20, package ownership and dependency and asset notice reviews.
- **Deliverables** include a review package, checksum, notices, installation and migration guides, test results and a gate-by-gate readiness report.
- **Acceptance** requires verified clean install, upgrade and removal preserving user data, CLI boot, access and unrelated workloads. Any missing gate or distribution approval keeps release on hold.
- **Minimum verification** inspects contents, permissions and dependencies. On separately authorized test systems cover both a clean APT install and an upgrade from the actual preview. Check offline operation, installed process paths, exit status, reboot, removal and purge.

### 20.3 Non-binding future directions · F

| Possible version | Direction |
|---|---|
| 0.3.0 | File management |
| 0.4.0 | System settings |
| 0.5.0 | Notification center and system tray |
| 0.6.0 | Optional remote desktop |
| 0.7.0 | Application management |
| 0.8.0 | Server management |

No dates, commitments or implementation authority follow. Local system inspection, read-only SSH inventory, container and service management, TUI and profiles remain separate proposals. Consider privileged remote operations only after read-only identity and recovery tests. AI integration, DevOps CLI and Hermes remain optional.

## 21. Initial release scope and non-goals

This section records 0.1.0 only. For 0.2.0 apply the explicit extensions in §24 and retain the remaining exclusions.

**A · Included.** Ubuntu Server CLI boot preserved, ordinary-user launch from an eligible local console, minimal existing Wayland compositor, terminal access, one native Rust component, readiness diagnostics, keyboard exit, cleanup, recovery, benchmark evidence and documentation.

**A / P · Excluded.** No automatic graphical login, full desktop distribution, custom compositor, display manager, graphical installer, new package manager, general management dashboard, permanent panel, launcher catalog, file manager, settings suite, notification service, session locker, TUI application, remote node manager, profile engine, Docker controls, deployment tools, AI client, model monitoring, database, cloud service, network listener, telemetry or always-on project service.

A prerequisite check does not authorize installation. A visual token does not authorize a widget. A future keyboard convention does not authorize a module. A test double does not establish hardware support. Any addition must be necessary for FR-01 through FR-12 or be deferred.

## 22. Review of conflicts, gaps and technical risks

| Finding | Resolution or mitigation | Decision point |
|---|---|---|
| “Desktop” could imply replacing CLI boot | Keep one explicit local session. Verify boot before and after. | FR-01, T12 |
| Earlier broad management vision conflicts with minimal release | Maintain a separate future boundary. No empty navigation or speculative services. | D6 |
| Earlier 300 MB limit differs from later 150/250 MiB values | Preserve decimal hard limit. Use later numbers for optimization and investigation. | D4 |
| Exact stack described both as proposed and established | Rust, Cargo, Wayland and existing compositor are fixed. Specific clients and renderer require evidence. | D2, T04–T05 |
| Detailed visual proposal lacked separate recorded sign-off | Preserve identity and ratify exact values with the master specification. | D3 |
| CLI, TUI and GUI parity could imply three products | Share future operations. Deliver only the minimal CLI and GUI slice now. | D1 |
| Compositor may be incompatible with VM or NVIDIA driver | Record renderer, test isolated alternatives and narrow support claims if necessary. | T05, T11 |
| CPU rasterization may increase CPU cost while saving VRAM | Measure text, idle and redraw behavior before selecting renderer. | T04, T10 |
| Minimal toolkit may lack accessible text, focus or scaling | Test early, consider a better supported native option and disclose any gap. | T04, T10 |
| Session exit can strand children or kill unrelated work | Verify ownership, supervise child lifetime and exercise forced failures with unrelated sentinel processes. | T08 |
| A disconnected remote machine could be mistaken for missing software | Use distinct capability states and block changes when identity or outcome is uncertain. | Future remote review |
| Monitoring could consume inference resources | No collectors in the first release. Suspend hidden modules and test incremental workload impact later. | D6 |
| Hotkeys could collide with terminal or imply an unavailable lock | Enable only verified bindings. Preserve terminal input. | T09–T10 |
| Installation may require package access while runtime must work offline | Document provisioning separately and test disconnected runtime. | T12 |

**Open decisions.** The table records v1.0 risks. The preview now has a defined CLI, compositor, client stack and supervision model. The toolchain floor, wider renderer support and hardware coverage remain unqualified. The implementer must supply evidence for shell dependency reuse, accessible text input, Layer Shell support, application entry coverage, shortcut collisions and recovery. The owner decides exceptions, licensing, redistribution and any optional XWayland or mascot proposal.

## 23. Acceptance criteria

### 23.1 T01 foundation only · Historical checklist

Preserved as originally scoped. See [T01 evidence](PERFORMANCE.md#t01-native-ubuntu-server-vm-executable-measurements) for results.

- [ ] One Cargo workspace and one executable named desktop-session. Stable Rust with edition 2024 support. Debug and release builds succeed.
- [ ] Help and version succeed without root or a display. Invalid arguments produce clear diagnostics and nonzero status.
- [ ] Formatting check, warning-free Clippy, unit tests and CLI integration tests pass.
- [ ] No graphical dependency, desktop startup, system change, service, privileged operation or residual process.
- [ ] Record binary size, dependency count, execution time, peak memory and measurement environment. Do not treat these as desktop benchmarks.
- [ ] English README, AGENTS.md and architecture, development, performance and security guides exist and agree with this specification.

### 23.2 v0.1.0 release gates · P verification of established requirements

| Gate | Requirements | Evidence required for pass |
|---|---|---|
| G1 Boot and independence | FR-01–03, FR-11, NF-01–03 | Cold boot to CLI, no project desktop processes, offline startup and headless help, no automatic GUI after reboot |
| G2 Readiness | FR-03–05, NF-02 | Valid local console succeeds. SSH launch, root, missing dependencies, invalid runtime, absent seat and duplicate start fail safely without installation or disturbing active sessions |
| G3 Usable session | FR-05–08, NF-05 | One compositor, working terminal and Rust client. Keyboard launch, text entry, focus and exit demonstrated. Independent exit survives client failure as applicable |
| G4 Recovery | FR-09–11, NF-04, NF-07 | Normal exit, timeout, partial start, interrupt and compositor crash restore shell and leave no owned residue. Unrelated sentinel process, alternate TTY and pre-existing SSH access survive |
| G5 Resources | NF-01, NF-04, NF-06 | At least five recorded trials meet §13 hard limits under §18. Review thresholds, missing counters and renderer disclosed |
| G6 Visual quality | NF-05 | Both client themes, contrast, scaling, keyboard access, local assets, redraw behavior and all six §16 review items documented |
| G7 Release integrity | FR-12, NF-02, NF-06–07 | Clean build and tests, dependency and privilege review, setup and removal instructions, reproducible smoke test, supported hardware limits and known issues published |

A release requires all applicable gates to pass on the declared reference environment. Untested physical hardware remains unverified. No future feature is a v0.1.0 acceptance dependency. Record any requested waiver as a specification change before release.

### 23.3 Desktop Shell acceptance

Retain G1–G7 and all applicable preview conditions for 0.2.0. Require evidence against the integrated version for changed behavior. Milestone acceptance alone cannot close a release gate. Record partial results and failed or unavailable checks explicitly.

| Gate | Additional 0.2.0 evidence | Milestones |
|---|---|---|
| G1–G2 | FR-13, FR-20. Offline startup, isolated headless paths, original reservation, trusted client selection and unchanged rejection behavior after upgrade | T13, T20, T22 |
| G3 | FR-14–19. Demonstrate end-to-end discovery, launch, switching, status, Home, cancellation and exit via keyboard and pointer | T15–T20 |
| G4 | FR-13, FR-15–17, FR-19–20. Exercise partial startup, shell loss, stale window identity, independent exit and safe cleanup with unrelated work present | T13, T16–T17, T19–T21 |
| G5 | §13 and §18.2. Account for the shell, wallpaper, helpers and services. Record redraw and GPU coverage and observer cost | T21 |
| G6 | §§15–16 and FR-14–19. Independent review of the background, both themes, scaled layouts, text, focus, mouse paths and accessibility | T14–T20 |
| G7 | FR-12, FR-20. Verify clean installation, upgrade, installed paths, removal, recovery guides, dependency and asset rights and release disposition | T22 |

### Approval record

**Historical v1.0 record at approval, 2026-12-26**

| Item | State |
|---|---|
| Master specification v1.0 | Approved |
| D1–D6 | Approved |
| T01 | Approved for implementation |
| Full desktop benchmark and hardware certification | No measurements claimed |
| Approved by and date | Project owner, 2026-12-26 |

**v1.1 planning record, 2026-12-31**

| Item | State |
|---|---|
| T12 and 0.1.0 | Final conditional owner acceptance for private local use, 2026-12-31. See §20.1. |
| Master specification v1.1 | Owner-approved planning scope for 0.2.0, 2026-12-31. Independent GitHub review pending. |
| T13–T22 | Planned only. Each requires a separate owner decision. |

## 24. Desktop Shell Experience

These are planned 0.2.0 requirements. The [current implementation](ARCHITECTURE.md#t10-workspace-home) still starts Home automatically. The paths below describe proposals, without adding workspace members or dependencies.

### FR-13 · Supervised shell

Retain `desktop-session` as the foreground supervisor and default workspace member, `workspace-home` as a native window, Sway as compositor and Foot as standalone terminal. Keep `workspace-benchmark` separate and manually invoked for development. No custom compositor, desktop daemon or graphical dependency on informational CLI paths.

Prefer one event-driven Rust process in the proposed `crates/workspace-shell/` member for the panel, launcher, switcher, active window information, essential indicators and session menu. Evaluate Wayland Layer Shell for panel and background surfaces and Sway IPC for events and actions. Evaluate reuse of Home's Smithay Client Toolkit, tiny-skia, Skrifa and Wayland shared-memory buffers before adding rendering dependencies. Assess text editing, shaping, fallback and accessibility for search. Consider `crates/workspace-ui/` only when real shared code warrants extraction.

1. Preserve the existing preflight, reservation and [trusted executable and peer checks](SECURITY.md#manual-startup). Launch the shell only for this explicit session after verified Sway readiness. Track its direct child identity immediately. Bound initial configure, first usable surface and readiness acknowledgement.
2. Wait for events, coalesce changes, limit queues, input sizes, buffers and retries, and wait for buffer release. Suspend hidden work. Avoid continuous redraw and unnecessary polling. Use private session channels and validated operations. Never turn UI data into arbitrary shell commands.
3. Treat optional failures locally. Use the background fallback, mark stale status unknown, disable unsafe actions and make failed launches retryable. A lost IPC connection invalidates cached targets. Revalidate the peer and refresh state before enabling actions.
4. During incremental development retain the working T10 path if the shell cannot start. After transition, a required shell failure must leave a usable fallback or trigger controlled recovery. Preserve existing applications when a safe fallback is available, warn before voluntary closure and keep compositor exit bindings independent. No restart loops.
5. On shutdown refuse new launches, close surfaces and subscriptions, release buffers and descriptors, reap owned children and clean up private files within bounded deadlines. On interruption or compositor loss use the same ownership checks. Return to the original CLI, report primary and cleanup failures separately and preserve [manual recovery](../README.md#shutdown-and-recovery) for supervisor loss.

### FR-14 · Desktop layout and Home transition

Keep one permanent top panel while the graphical session is active. Prefer 32 logical px and reserve the actual scaled height in the compositor's usable area so ordinary windows do not overlap it.

| Region | Contents in reading order |
|---|---|
| Left | Workspace application launcher and workspace switcher |
| Center | Active application identity, active window title and running application indicators where practical |
| Right | Network status, battery and charging state where available, clock and session menu |

Truncate long titles and hide secondary indicators before shrinking controls or obscuring focus. Keep essential actions reachable at compact widths. Show no stale title on an empty workspace. Omit the default bottom dock, desktop widgets, desktop icons and persistent assistant panel.

T10 currently requires Home's first frame and returns to Home after the last terminal closes. Keep that usable startup path until the shell can provide navigation, launch and exit independently. At T20 verify shell readiness before making Home available on demand. Super+H, the launcher and the session menu must open or focus Home. Return to a navigable desktop after the last application closes.

**Proposed close behavior for review at T20.** Closing optional Home would dismiss only that window. Retain the explicit **Exit Desktop** action and document any change from T10's window-close request for session exit.

### FR-15 · Application launcher

Search installed, supported applications locally. Show only implemented, available actions including Workspace Home and Foot. Use local application icons with a neutral fallback. Support keyboard traversal, pointer selection and activation, Enter to launch and Escape to dismiss. Restore focus on cancellation. If availability changes, give a concise cause and retry or recovery action.

Evaluate a bounded freedesktop.org Desktop Entry subset at T16. Document supported behavior and reject unsupported launch forms safely.

| Decision | Required behavior |
|---|---|
| Discovery | Search `applications/` under [XDG data directories](https://specifications.freedesktop.org/basedir/latest/), user first (`$XDG_DATA_HOME`, default `~/.local/share`), then ordered system paths (`$XDG_DATA_DIRS`, default `/usr/local/share:/usr/share`). Bound reads and ignore invalid roots. |
| Identity and visibility | Resolve duplicate [desktop file IDs](https://specifications.freedesktop.org/desktop-entry/latest/file-naming.html) by precedence before filtering. A higher-priority `Hidden=true` masks lower entries. Omit `NoDisplay=true`, non-application types, inapplicable desktop entries and failed [`TryExec` checks](https://specifications.freedesktop.org/desktop-entry/latest/recognized-keys.html). Keep supervisor actions distinct from display names. |
| Arguments | Parse [`Exec` quoting and field codes](https://specifications.freedesktop.org/desktop-entry/latest/exec-variables.html) into separate arguments. Handle literal `%%`, omit absent file or URL inputs, reject malformed or unknown codes and preserve argument boundaries. Never evaluate entry strings through an implicit shell or interpolate them into Sway commands. |
| Activation | Recheck the executable and launch policy at selection. Use validated program identity and structured arguments under the ordinary account. Route Home and Foot through the supervisor. For `Terminal=true`, require a supported standalone terminal invocation with separate arguments or omit the entry. Report failures without logging sensitive values. |

Prioritize native Wayland applications. XWayland stays disabled unless separately approved after dependency and compatibility review. No application store, automatic installation or arbitrary shell command execution. Seeing a window or matching a launcher result grants no process ownership. Before enabling new launch types, cover their unfinished work in the existing exit confirmation paths, including the independent shortcuts. This protection must work before the T19 menu is available.

### FR-16 · Windows and workspaces

Use Sway's existing capabilities. Evaluate IPC subscriptions for window, focus and workspace changes before polling. Reconcile events with a bounded initial snapshot. Validate current targets before acting, escape untrusted titles for display and use fixed operations. Keep panel indications synchronized with actual focus.

Support focus and switching, close requests, tiling, toggling floating mode, moving, resizing, fullscreen, switching workspaces and moving windows between workspaces. Restore hidden windows where supported. Offer keyboard and pointer paths and preserve independent application lifetimes.

Closing a window requests closure of that window. The supervisor may clean up only verified children belonging to this invocation. An application may reuse an existing process, detach or open more than one window. A title, app ID, executable name or recycled PID alone never proves ownership. Never terminate by name, sweep a process group or disrupt unrelated host services, logins or server work.

### FR-17 · Keyboard and mouse

Preserve the [existing Sway bindings](../crates/desktop-session/src/start/sway.conf) in their applicable modes. Retain T10's independent interaction verification conditions.

| Existing control | Action |
|---|---|
| Super+Enter or Ctrl+Alt+T | Open standalone Foot |
| Ctrl+Shift+N | Open another terminal in work mode |
| Super+H or Super+T | Show Home or return to open terminals respectively |
| Super+Left or Super+Right | Focus the adjacent tile in work mode |
| Super+Shift+E or Ctrl+Alt+Shift+Q | Independent desktop exit, with repeat confirmation when required |
| Escape | Cancel a pending exit |

| Proposed control | Action when supported |
|---|---|
| Super alone | Open launcher |
| Alt+Tab | Switch window |
| Alt+F4 | Request close of the active window |
| Super+F | Toggle fullscreen |
| Super+Shift+Space | Toggle floating |
| Super+1–9 | Switch workspace |
| Super+Shift+1–9 | Move window to workspace |
| Escape | Cancel or dismiss the current interaction |

Resolve collisions before implementation, including the preview's Home and terminal workspaces 1 and 2, terminal input and confirmation modes. Evaluate Super on release only after an isolated press. Suppress activation after a chord, repeat, cancellation or lost input focus. If reliable detection is unavailable, leave the binding off and provide keyboard access through the panel. Provide accessible pointer alternatives. Never advertise unavailable bindings.

### FR-18 · Read-only indicators

Show clock and date, battery percentage and charging state when present, and separate Wi-Fi and Ethernet connectivity. Prefer existing local interfaces and change events. Update time at minute boundaries unless greater precision is explicitly needed. Avoid continuous high-frequency polling. Distinguish absent hardware, disconnected links and unavailable data. Omit the battery display on machines without batteries.

Support the current systemd-networkd environment without requiring NetworkManager, external connectivity probes or network changes. Exclude network configuration, audio controls, brightness controls, Bluetooth management and resource dashboards.

### FR-19 · Session menu

Offer **Workspace Home**, **About Workspace** with local version information and **Exit Desktop**. Use the existing supervisor-controlled shutdown and preserve both independent Sway exit chords. Account for potentially unfinished application work as well as terminal jobs. Warn and require explicit confirmation when work may be lost. Focus Cancel first, allow keyboard and pointer cancellation and restore focus on dismissal.

Exit returns the operator to the original CLI. Exclude host shutdown, reboot, suspend, logout of other sessions and screen locking. A lock action would require a separately qualified locker and owner approval.

### FR-20 · Compatibility and migration

Preserve `desktop-session` help, version, `check`, `start`, argument handling and exit statuses. Retain CLI boot, physical foreground console startup, SSH launch rejection, session reservation, safe child ownership, independent terminals, controlled exit, CLI recovery and offline operation. Preserve existing user configuration and independent workloads. Introduce no persistent graphical processes or mandatory remote services.

For T22 close sessions before upgrading the existing Debian package from 0.1.0. Review the APT transaction, deploy matching binaries and local assets together, and document the new panel, Home behavior and bindings. Verify the actual installed process paths and original shell's exit status. Check removal and purge preserve personal files, independently installed applications, boot and access. Keep the [preview instructions](INSTALLATION.md) applicable until an upgrade is available.

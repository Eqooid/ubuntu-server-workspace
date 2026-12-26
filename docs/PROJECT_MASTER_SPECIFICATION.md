# Ubuntu Server Workspace · Lightweight Linux Desktop Environment
## Project Master Specification v1.0

**Approved · 2026-12-26 · Product milestone v0.1.0 · T01 approved for implementation**

The first release succeeds when an ordinary user can boot Ubuntu Server to a shell, deliberately enter a small Wayland session, use a terminal and one native Rust component, then leave the session cleanly. The host must remain useful without the desktop installed or running.

### Authority and change control

This document consolidates the original project brief, the three-page Bab-01-Desktop-Linux.pdf planning record, the Anti-AI-Slop instructions and the Visual Identity & Design System v1.0.0 proposal. It applies only to this desktop project. The existing DevOps CLI, Ubuntu learning tools and personal AI ecosystem have independent releases.

| Mark | Meaning |
|---|---|
| A | Established user requirement or explicitly endorsed direction. Remains binding during planning. |
| P | Historical proposal marker. D1–D6 define what was approved. Candidates still require qualification. |
| F | Future capability. Inclusion records intent only. It authorizes no implementation or dependencies in v0.1.0. |
| Open | Decision deliberately left to a later review with evidence. |

A heading's mark applies to its contents unless a narrower mark appears. D3 ratifies the complete visual system. Original proposal labels preserve decision history. Desktop targets remain unmeasured and no technical candidate has passed qualification.

After approval this version governs task prompts, implementation reviews and release decisions. Preserve stable requirement IDs. Record any change with date, rationale, affected IDs, resource and security impact, tests and owner decision. Update this document before expanding scope. Conflicts go to the owner. A task prompt cannot silently override this baseline.

### Approval register

| ID | Approved decision | What approval settles |
|---|---|---|
| D1 | Use the lifecycle and boundaries in §§4–7. Make the first Rust client a small session information window with a keyboard-accessible exit action. | Exact functional slice and recovery behavior |
| D2 | Evaluate Sway, Foot and a Rust Wayland client first. Use the qualification criteria in §8. | Evaluation order only. Final stack remains open through T04–T05. |
| D3 | Ratify the detailed visual values and accessibility rules in §§15–16. | Shared defaults wherever applicable. No extra views in the first release. |
| D4 | Apply the measurement protocol and release gates in §§13, 18 and 23. | Units, statistics, thresholds and evidence |
| D5 | Adopt the privilege, engineering, task and review rules in §§14, 17–20. | Workflow and quality bar |
| D6 | Adopt the scope exclusions and future boundaries in §§9–12 and 21. | Keeps managers, integrations and profiles out of v0.1.0 |

Approval fixes the planning baseline. The owner separately authorized T01, including T01-D1 through T01-D10. This specification alone authorizes no commands, installation, repository creation or host changes.

## 1. Vision and objectives · A

Build a lightweight, modular native Linux environment for machines whose primary work continues without a desktop. Keep the console as the default interface. Add graphics on demand for local work. Preserve capacity for application hosting, containers, databases and model inference.

1. Keep CLI boot, local recovery and existing SSH access independent of the desktop.
2. Deliver a complete start, use, exit and recovery cycle before adding management features.
3. Minimize additional idle memory, CPU time, GPU activity, background work and dependencies.
4. Keep operation offline and local by default, with no mandatory telemetry, cloud account or AI.
5. Make the system understandable to maintainers through explicit process ownership, small modules and reproducible measurements.
6. Allow future operators to inspect remote machines from one console without installing this desktop on every host.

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

**P · Observable outcomes.** Help, version, successful checks and orderly exit return success. Invalid input, failed checks, failed launch, unexpected compositor death and incomplete cleanup return a nonzero result with concise diagnostics on the error stream. Distinguish the original cause from cleanup failures. Exact numeric codes and flag spellings remain open until task review. No automatic package repair.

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
| Wayland clients | Terminal and one Rust surface | Consume compositor events, never manage device permissions |
| Future management modules | Inventory, application actions, remote operations | Independent of rendering and session lifetime |

Wayland carries client surfaces and input events. The compositor uses the Linux graphics and input stack. The Rust client draws its own content. The project does not implement a compositor, input driver or display server in the first release.

### Session lifecycle · P

1. **Idle.** The invoking shell owns the terminal. No project desktop process is resident.
2. **Checking.** Validate FR-04 as the current user. Reserve a per-user session identity atomically. A second start must fail without disturbing the first.
3. **Starting.** Track owned children immediately. Use a bounded readiness check tied to the new compositor. A fixed delay or an unrelated Wayland socket is insufficient.
4. **Active.** Show the Rust client and allow terminal launch. Keep an independent exit binding. A terminal launch failure yields a diagnostic and permits retry. If the required Rust client fails, end the session cleanly and report the failure.
5. **Stopping.** Refuse new launches. Request orderly client shutdown, then compositor termination. Wait within bounded deadlines. Escalate only for verified owned processes. Report possible loss of unsaved terminal work before voluntary forced closure.
6. **Recovering.** On partial startup, interruption or crash, run the same repeatable cleanup. Release owned runtime files, restore terminal state and report unresolved resources. Never delete another session's socket or kill by executable name.
7. **Returned.** Restore the original shell, release the session reservation and exit with the appropriate result. A stale reservation may be reclaimed only after ownership and liveness checks.

**Open.** At T05–T08 qualify process grouping, compositor readiness, deadlines and supervisor death behavior. An uncatchable kill cannot invoke cleanup inside the killed process. Test external containment or document the recovery path. Do not promise automatic cleanup on power loss.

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
| First candidates | Minimal Sway and Foot | P |
| Alternatives | Weston for backend diagnosis, labwc if floating windows or compatibility justify it | Open |
| Native Rust surface | Evaluate Smithay Client Toolkit and tiny-skia with a separate local text shaping and rendering solution | P |
| Custom compositor | Smithay only after a separate feasibility review | F |
| Data | No database. Start with minimal project-owned configuration and ephemeral session state | A / P for storage details |
| Excluded core | GNOME or KDE dependency, Electron, embedded web runtime, mandatory containers, AI and network services | A |

**P · Dependency review.** Prefer the standard library and existing host facilities when sufficient. Record purpose, alternatives, source, license, maintenance, security exposure, build cost, transitive packages, runtime memory and removal path. Separate build tools from runtime requirements. Audit default features. Keep graphical dependencies outside the T01 build and later headless execution paths. A local build may require fetching packages during provisioning. Installed runtime must work disconnected.

T04 compares compatibility, keyboard behavior, text quality, scaling, accessibility, idle cost, failure recovery and licensing. T05 proves the leading compositor on the VM. A toolkit that cannot provide essential text or accessibility behavior needs a documented alternative before adoption. No simultaneous support commitment for competing compositors.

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

The original project envelope and more ambitious design targets serve different purposes. All numbers below are unmeasured.

| Metric | Established requirement | Proposed target or review point |
|---|---|---|
| Inactive desktop | Zero project desktop processes, polling and graphical overhead | Verify after every cycle |
| Complete additional idle RAM | Strictly below 300,000,000 bytes, approximately 286.10 MiB | Aim ≤150 MiB. Review above 250 MiB |
| Combined idle CPU | Average strictly below 1% of one logical CPU | Aim ≤0.5% |
| Exit | Zero surviving desktop-owned processes | Check immediately and again after 60 seconds |
| Startup and shutdown | Fast and bounded | Aim ≤3 seconds each, measured separately |
| GPU | Minimal idle impact | At one 1080p display aim ≤128 MiB additional dedicated VRAM, review above 256 MiB if measurable |
| Rendering | No needless continuous redraws | Zero application-requested frames while static after settling |

**P · Accounting.** Count controller, compositor, Rust client, one idle terminal and attributable helpers together. Use aggregate proportional set size (PSS) of the session plus positive PSS changes in attributable shared services relative to the installed CLI baseline. Avoid counting the same process twice. Report system memory change separately and investigate unexplained increases. Do not use rounded MiB to decide the decimal byte limit. Report unavailable counters as unavailable. Shared GPU memory must not be counted twice.

Calculate CPU as 100 × combined user and system CPU seconds divided by wall seconds, including short-lived children. Do not divide by processor count. Report compositor and display activity separately from application redraw requests. System cursors or unrelated clients may generate frames.

**P · Diagnostic allocations.** Compositor 60 MiB target, 100 MiB review. Future shell and panel 60/100 MiB, TUI 20/40 MiB, additional management app 60/100 MiB. These are investigation thresholds, never allowances to exceed the combined first-release limit. Future apps are excluded from the minimal-session benchmark and measured separately.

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

**A.** Minimal Industrial. Graphite & Steel Blue. Dark by default with a light counterpart. Inter for UI, JetBrains Mono for technical text. Compact, keyboard-first, monochrome outline icons, restrained accents, local assets and functional hierarchy.

**P · D3.** The following tables are the consolidated design token reference. Values apply to project-controlled surfaces. Let native decorations, terminal preferences and accessibility settings take precedence when appropriate. Components consume semantic roles. Palette ramps are references for maintainers.

### 15.1 Complete palette

| Ramp | Ordered stops and HEX values |
|---|---|
| Graphite deep | 1000 #111417 · 950 #15191D · 900 #191E23 · 850 #1D2329 · 800 #222930 · 750 #282F37 · 700 #303841 |
| Graphite middle | 650 #39434D · 600 #46525E · 500 #5C6B79 · 400 #8195A7 · 350 #97A8B8 |
| Graphite light | 300 #B5C0CA · 200 #CFD7DE · 100 #E6EBEF · 50 #F3F5F7 · White #FFFFFF |
| Steel deep | 950 #192A38 · 900 #223747 · 850 #303C48 · 800 #294C68 · 700 #305A7C · 600 #38668C |
| Steel light | 500 #497FAA · 400 #679BC5 · 300 #91BFE5 · 200 #B4D4ED · 100 #DCEAF6 · 50 #EEF5FA · Ink #245C89 |
| Neutral | 0 #FFFFFF · 25 #F8FAFB · 50 #F3F5F7 · 100 #EAF0F4 · 150 #E1E7EC · 200 #D4DCE3 · 300 #BEC9D3 · 400 #718495 · 500 #536575 · 600 #435362 · 900 #202830 |

### 15.2 Semantic tokens

Grouped roles share values but keep independent meanings.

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

Use sentence case, tabular numerals and right-aligned measurements. Preserve literal technical strings. Disable code ligatures by default for commands, logs and configuration. Support independent terminal scaling, local sans and monospace fallback and missing glyph fallback. Never depend on caption text for essential instructions.

### 15.4 Geometry and icons

- Base grid 4 px. Spacing steps 0, 2, 4, 6, 8, 12, 16, 20, 24 and 32 px. Use 2 for optical adjustment, 8 between controls, 12 for panel padding, 16 between sections and 20 inside dialogs.
- Borders and dividers 1 px. Selection indicator 2 px. Focus ring 2 px with 2 px offset. Use sufficiently contrasting control boundaries for essential affordances.
- Radius 0 for tables and panes, 2 for checkboxes, 4 for inputs, buttons and menus, 6 for dialogs. Circles only for meaningful circular controls or indicators.
- Panel and title bar 32 px, toolbar 36, status bar 24, tabs 32, inputs and menu items 28, table headers 28. Sidebar 200 wide, normal range 160–280, collapsed 40. Scrollbar 10, divider hit area 8. Standard and large dialogs 420 and 640 wide, constrained to available space.
- Compact row/button/navigation heights 28/28/32. Comfortable 36/36/40. Dense technical 24/24/28. Expand for scaling and translations. Compact is default.
- Prefer a locally packaged, licensed Lucide SVG subset. Outline stroke approximately 1.5–2 px. Small 14, standard 16, toolbar 16–18, navigation 18, dialog 20–24, launcher 24–32. Inherit role color, name icon-only actions accessibly and cache only used assets. No icon font.

### 15.5 Interaction and navigation

The initial session needs only terminal launch and reliable exit. Proposed bindings are Super+Enter for terminal and Super+Shift+E for session exit, subject to collision testing. Provide an accessible alternative to shortcuts.

**F.** A future single top panel groups launcher and workspaces, active window, then system indicators, clock and session menu. No default dock, widgets, desktop icons or always-visible assistant. Management windows use title, toolbar with persistent active host, compact left navigation, main view, optional details and status bar. Collapse secondary panes first. Show only implemented modules. Groups are System, Infrastructure, AI, Tools and Administration.

| Component | Rules when introduced |
|---|---|
| Buttons and forms | One primary operation per workflow, explicit verbs, persistent labels, inline errors, stable pending size, no duplicate submission |
| Tables | Sort and resize where useful, keyboard and context actions, preserve selection and scroll, virtualize large lists, update changed cells |
| Dialogs | One purpose, target and impact visible, safe default, contained focus, restore focus on close, no nested confirmation chains |
| Notifications | Routine results in status bar, persistent actionable failures, no unsolicited focus theft |
| Monitoring | Actual values, units, timestamp and range. Prefer tables and bars. Use trends only when history matters. |
| Loading and empty states | Static text or actual progress. Explain absent, unavailable, unsupported, stale and permission-denied states separately. Never show unknown as zero. |

Running or healthy uses success. Intentional stop or unloaded model is neutral. Processing is informational. Only a meaningful threshold or fault triggers warning or error. Never treat high inference utilization alone as failure.

Future keyboard defaults include Super for launcher, Super+E for files, Super+M for management, Super+L only with a verified locker, Alt+Tab to switch windows, Alt+F4 to close and Super+1–9 for workspaces. Application defaults include Ctrl+K commands, Ctrl+F search, Ctrl+R refresh, Ctrl+comma settings, Ctrl+B navigation, Ctrl+Shift+H host switch, F1 help and F6 pane cycling. Preserve terminal shortcuts. Provide discoverable alternatives and resolve collisions before enabling bindings.

### 15.6 Accessibility and rendering

Target WCAG 2.2 AA contrast values as a native design benchmark. Normal text ≥4.5:1, large text and essential non-text information ≥3:1, preferred primary text ≥7:1. Minimum standard target 24 × 24 logical px. Use non-color cues, logical focus order, keyboard alternatives for dragging and accessible names and roles. Respect high contrast, reduced motion and local font preferences. Test at 100, 125, 150, 175 and 200 percent where supported. Record platform gaps.

Prior palette calculations on selected backgrounds gave dark/light primary 9.38/12.18, secondary 6.09/6.46, muted 4.61/4.92, accent 5.78/5.78 and control borders 3.64/3.15. White on primary is 6.09. These are color ratios only. Test actual adjacent surfaces, especially focus on filled controls, disabled explanations and selection indicators.

Render on events and damage where available. Batch updates, bound caches, suspend hidden work and release unused resources. No continuous application render loop. Use immediate state changes and native cursor preferences.

**F · Visible monitoring defaults.** CPU, RAM and network every 2 seconds, GPU and VRAM 3, temperature and container statistics 5, remote metrics 5–10, model status 10, disk capacity 30, clock 60. Prefer events for container and service state. Stream logs only while open. Suspend inactive subscriptions. Separately authorized monitoring services keep their own lifecycle.

## 16. Anti-AI-Slop review · A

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

## 19. Development workflow · A sequence, P records

1. Discuss the next task's purpose, exact scope, exclusions, assumptions, risks and acceptance checks.
2. Obtain explicit task approval. Specification approval alone does not start T01.
3. Prepare an English Codex task prompt referencing this version and the applicable IDs. Include relevant design, dependency and performance rules.
4. Implement only the authorized change in the agreed workspace. Show system changes separately from source edits.
5. Review the diff, tests, dependency changes, resource impact, security boundaries and documentation. For graphical work include §16.
6. Perform the appropriate smoke test. Distinguish automated results from owner or physical-machine checks. Record failures and repeat after fixes.
7. Close the task only with evidence. Propose the next task separately. Do not silently promote a future feature or advance through approvals.

Task record fields are ID, objective, linked requirements, changed files, tests and environment, measured results, limitations, remaining risks and owner disposition. Update release notes and relevant guides as behavior changes. A failed check remains visible until resolved.

## 20. Release roadmap · P sequencing from the earlier plan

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

**F · After v0.1.0.** First consider panel and launcher, then local system inspection and settings. Evaluate optional application management, read-only SSH inventory, container and service management, TUI, profiles and AI inspection as separately approved increments. Add privileged remote operations only after read-only identity and recovery tests. DevOps CLI and Hermes integration remain optional. No dates, version numbers or custom compositor commitment are implied.

## 21. Initial release scope and non-goals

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

**Open decisions with owners.** The project owner approves D1–D6 and exceptions. The implementer supplies candidate evidence, dependency review and recovery tests. Exact repository name, license, toolchain floor and command vocabulary belong in the relevant task proposals. Compositor, text stack, supervision mechanism and supported renderer remain open until measured. Missing hardware evidence limits claims. None of these decisions warrants a broader first release.

## 23. Acceptance criteria

### 23.1 T01 foundation only · Approved for implementation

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

### Approval record

| Item | State |
|---|---|
| Master specification v1.0 | Approved |
| D1–D6 | Approved |
| T01 | Approved for implementation |
| Full desktop benchmark and hardware certification | No measurements claimed |
| Approved by and date | Project owner, 2026-12-26 |

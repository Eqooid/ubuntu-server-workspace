# Architecture

## T01 execution path

The shell remains the primary interface. The default workspace member is `crates/desktop-session`. A small standard-library CLI establishes FR-02 and keeps help usable on a displayless host. There is no session state to store, supervise or share.

1. `src/main.rs` reads native OS arguments and skips the executable name.
2. `src/cli.rs` returns a help or version action, or the first unexpected OS string. No arguments select help. Exactly one recognized flag is allowed. Parsing performs no process I/O.
3. The entry point writes help or the Cargo package version to stdout and returns 0. It escapes invalid input for stderr and returns 2. A failed stdout write returns 1.

Unit tests exercise the parser. Integration tests run the executable without display or session variables. There are no graphical libraries, configuration files, services, readiness checks, terminal launches or session operations in this path.

## Development tooling

`tools/workspace-benchmark` is a separate, manually invoked development executable. It reads Linux counters during a bounded window, writes local evidence and exits. Neither package depends on the other. The production CLI never starts the observer.

## Approved direction for later tasks

The CLI will remain available for diagnostics and explicit control. A future controller will check the local seat and prerequisites, reserve the session, track owned children and verify compositor readiness before launching clients. Shutdown and recovery must use bounded waits, reap owned children, remove only owned state and return control to the original shell.

An existing Wayland compositor will handle input, focus and windows. The terminal and native Rust session information window will be clients. Keep graphics and rendering dependencies isolated from informational operations. Sway and Foot are evaluation candidates. Selection and supervision details require evidence.

The GUI will present session state and keyboard-accessible controls. A possible later TUI may offer keyboard selection over shared operations without graphics. Neither interface may own independent host services. Work launched inside a session terminal can end with it. Existing server workloads and access through other consoles or SSH must survive session failure.

See [specification §§4–8 and 21](PROJECT_MASTER_SPECIFICATION.md) for lifecycle, interface boundaries and exclusions.

# Ubuntu Server Workspace

## Project identity

Build a lightweight, headless-first native Linux desktop environment for Ubuntu Server 24.04 LTS on x86_64.

## Source of truth

Read the relevant sections of [the master specification](docs/PROJECT_MASTER_SPECIFICATION.md) before coding. It governs architecture, performance, security, visual design and release scope. Check the repository for actual behavior. Explicit user instructions define authorized work. Report unresolved conflicts.

## Architecture

Preserve CLI boot and independent server workloads. Graphics are optional and start manually. Isolate graphical dependencies and respect process ownership and lifecycle boundaries. Require no persistent desktop daemon, runtime network, database, AI or Docker.

## Development standards

Use stable Rust, edition 2024 and the Cargo workspace. Write idiomatic, readable code and English documentation, comments and diagnostics. Prefer safe Rust, explicit errors and minimal dependencies. Avoid speculative layers.

## Security standards

Run as an ordinary user with least privilege. Validate arguments and escape untrusted output. Never escalate automatically, change systems without authorization, log secrets or terminate processes broadly. Require explicit authorization for destructive operations. Avoid unnecessary listeners.

## Performance standards

Preserve the [performance budgets](docs/PERFORMANCE.md). Minimize CPU, memory and GPU use. Avoid needless idle rendering, monitoring and background processes. Measure impact and label estimates separately.

## Visual design standards

Follow Minimal Industrial, Graphite & Steel Blue, Inter and JetBrains Mono. Use compact native Linux interfaces, keyboard-first interaction, consistent outline icons, local assets only, functional layouts, semantic colors and event-driven rendering.

Mandatory Anti-AI-Slop rules prohibit generic purple-blue gradients, glassmorphism, backdrop blur, neon glows, decorative shadows, excessive rounding, unnecessary pills, oversized headings, marketing copy, welcome banners, unnecessary illustrations, random icon colors, excessive cards, fake metrics, unnecessary animations, deep visual nesting, unsuitable web-style navigation and decoration without purpose.

Apply the complete visual system, semantic tokens, component and accessibility standards and review checklist in specification §§15–16. Document the justification and owner decision before any exception.

## Testing requirements

Test behavioral changes. Run from the workspace root.

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --locked
cargo build --workspace --locked
cargo build --workspace --release --locked
```

## Task scope

Implement only the explicitly authorized task. Avoid unrelated files, refactoring and unnecessary dependencies. Obtain authorization for release scope changes. Stop before the next roadmap task.

## Completion reporting

Summarize implementation, created and modified files, technical decisions, dependency additions or removals, checks run and actual results, measurements, security considerations, limitations and remaining verification. Never report unexecuted tests as passed or infer runtime verification from static inspection.

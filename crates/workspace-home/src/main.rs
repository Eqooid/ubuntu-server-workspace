#![forbid(unsafe_code)]

mod render;
mod ui;

fn hostname() -> String {
    std::fs::read_to_string("/proc/sys/kernel/hostname")
        .ok()
        .map(|v| v.trim_end().to_owned())
        .filter(|v| !v.is_empty() && v.len() <= 64 && v.bytes().all(|c| c.is_ascii_graphic()))
        .unwrap_or_else(|| "Unavailable".into())
}

mod wayland;

fn main() -> std::process::ExitCode {
    if std::env::args_os().len() != 1 || wayland::run().is_err() {
        eprintln!(
            "Workspace Home requires desktop-session start, local fonts and a working Sway display."
        );
        return std::process::ExitCode::FAILURE;
    }
    std::process::ExitCode::SUCCESS
}

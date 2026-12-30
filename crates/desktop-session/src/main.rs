#![deny(unsafe_code)]

mod cli;
#[cfg(target_os = "linux")]
mod readiness;
#[cfg(target_os = "linux")]
mod start;

use cli::Action;
use std::env;
use std::io::{self, Write};
use std::process::ExitCode;

const HELP: &str = "Ubuntu Server Workspace

Lightweight, on-demand Linux desktop session manager.

Usage: desktop-session [OPTIONS]
       desktop-session check
       desktop-session start

Commands:
  check            Check local session readiness without starting graphics
  start            Run Sway in the foreground on the active local console
                   Open Foot with Super+Enter or Ctrl+Alt+T
                   Exit with Super+Shift+E or Ctrl+Alt+Shift+Q
                   With terminals open, repeat to confirm or Esc to cancel

Options:
  -h, --help       Display help information
  -V, --version    Display version information";

fn main() -> ExitCode {
    let message = match cli::parse(env::args_os().skip(1)) {
        Ok(Action::Help) => HELP,
        Ok(Action::Version) => concat!("desktop-session ", env!("CARGO_PKG_VERSION")),
        #[cfg(target_os = "linux")]
        Ok(Action::Check) => return readiness::run(),
        #[cfg(target_os = "linux")]
        Ok(Action::Start) => return start::run(),
        #[cfg(not(target_os = "linux"))]
        Ok(Action::Check | Action::Start) => {
            let _ = writeln!(
                io::stderr(),
                "[FAIL] Unsupported platform. Use x86_64 Ubuntu Server 24.04 LTS."
            );
            return ExitCode::FAILURE;
        }
        Err(argument) => {
            let _ = writeln!(
                io::stderr(),
                "error: unexpected argument '{}'\n\nTry 'desktop-session --help' for more information.",
                argument.to_string_lossy().escape_default()
            );
            return ExitCode::from(2);
        }
    };

    if let Err(error) = writeln!(io::stdout().lock(), "{message}") {
        let _ = writeln!(io::stderr(), "error: could not write output: {error}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

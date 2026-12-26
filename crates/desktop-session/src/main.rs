#![forbid(unsafe_code)]

mod cli;

use cli::Action;
use std::env;
use std::io::{self, Write};
use std::process::ExitCode;

const HELP: &str = "Ubuntu Server Workspace

Lightweight, on-demand Linux desktop session manager.

Usage: desktop-session [OPTIONS]

Options:
  -h, --help       Display help information
  -V, --version    Display version information";

fn main() -> ExitCode {
    let message = match cli::parse(env::args_os().skip(1)) {
        Ok(Action::Help) => HELP,
        Ok(Action::Version) => concat!("desktop-session ", env!("CARGO_PKG_VERSION")),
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

#![forbid(unsafe_code)]

use std::ffi::OsStr;
use std::process::{Command, Output};

fn run(args: &[&OsStr]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_desktop-session"))
        .args(args)
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .env_remove("XDG_SESSION_TYPE")
        .env_remove("XDG_RUNTIME_DIR")
        .output()
        .expect("desktop-session should run and exit")
}

#[test]
fn headless_help_is_the_default() {
    for args in [&[][..], &[OsStr::new("--help")], &[OsStr::new("-h")]] {
        let output = run(args);
        assert_eq!(output.status.code(), Some(0));
        assert!(output.stderr.is_empty());
        assert_eq!(
            output.stdout,
            b"Ubuntu Server Workspace

Lightweight, on-demand Linux desktop session manager.

Usage: desktop-session [OPTIONS]

Options:
  -h, --help       Display help information
  -V, --version    Display version information\n"
        );
    }
}

#[test]
fn version_matches_package_metadata() {
    for flag in ["--version", "-V"] {
        let output = run(&[flag.as_ref()]);
        assert_eq!(output.status.code(), Some(0));
        assert!(output.stderr.is_empty());
        let expected = format!("desktop-session {}\n", env!("CARGO_PKG_VERSION"));
        assert_eq!(output.stdout, expected.as_bytes());
    }
}

fn assert_error(args: &[&OsStr], escaped: &str) {
    let output = run(args);
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    let expected = format!(
        "error: unexpected argument '{escaped}'\n\nTry 'desktop-session --help' for more information.\n"
    );
    assert_eq!(output.stderr, expected.as_bytes());
}

#[test]
fn rejects_unknown_and_combined_arguments() {
    for arg in ["--invalid", "unknown", "--"] {
        assert_error(&[arg.as_ref()], arg);
    }
    assert_error(&["--help".as_ref(), "extra".as_ref()], "extra");
    assert_error(&["-V".as_ref(), "--help".as_ref()], "--help");
}

#[test]
fn escapes_terminal_controls_and_quotes() {
    assert_error(&["\x1b[2J\n\r'".as_ref()], r"\u{1b}[2J\n\r\'");
}

#[cfg(unix)]
#[test]
fn rejects_non_unicode_input_safely() {
    use std::os::unix::ffi::OsStrExt;

    assert_error(&[OsStr::from_bytes(b"\xff")], r"\u{fffd}");
}

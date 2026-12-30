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
    assert_error(&["check".as_ref(), "--help".as_ref()], "--help");
    assert_error(&["check".as_ref(), "check".as_ref()], "check");
    assert_error(&["--check".as_ref()], "--check");
    assert_error(&["--start".as_ref()], "--start");
    assert_error(&["start".as_ref(), "--help".as_ref()], "--help");
    assert_error(&["start".as_ref(), "start".as_ref()], "start");
}

#[test]
fn start_rejects_ssh_or_unsupported_platform_before_launch() {
    let output = Command::new(env!("CARGO_BIN_EXE_desktop-session"))
        .arg("start")
        .env("SSH_CONNECTION", "private-value\nforged")
        .env_remove("XDG_RUNTIME_DIR")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    #[cfg(target_os = "linux")]
    assert_eq!(
        output.stderr,
        b"Cannot start a desktop session through SSH.\n"
    );
    #[cfg(not(target_os = "linux"))]
    assert_eq!(
        output.stderr,
        b"[FAIL] Unsupported platform. Use x86_64 Ubuntu Server 24.04 LTS.\n"
    );
}

#[cfg(target_os = "linux")]
#[test]
fn failed_preflight_never_announces_startup() {
    let output = run(&["start".as_ref()]);
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    assert!(!output.stderr.is_empty());
}

#[test]
fn check_cannot_be_made_ready_by_session_hints() {
    let output = Command::new(env!("CARGO_BIN_EXE_desktop-session"))
        .arg("check")
        .env_remove("XDG_RUNTIME_DIR")
        .env("XDG_SESSION_ID", "123")
        .env("XDG_SESSION_TYPE", "tty")
        .env("XDG_VTNR", "3")
        .env("XDG_SEAT", "seat0")
        .env("SSH_CONNECTION", "private-value\n[PASS]")
        .env("WAYLAND_DISPLAY", "private-value")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    let report = String::from_utf8(output.stderr).unwrap();
    assert!(!report.contains("private-value"));
    assert!(!report.contains('\x1b'));
    #[cfg(target_os = "linux")]
    assert!(report.contains("[FAIL] XDG_RUNTIME_DIR"));
    #[cfg(not(target_os = "linux"))]
    assert!(report.contains("[FAIL] Unsupported platform"));
}

#[cfg(target_os = "linux")]
#[test]
fn stale_wayland_files_do_not_establish_a_session_or_get_removed() {
    use std::fs;
    use std::os::unix::fs::DirBuilderExt;

    let dir = std::env::temp_dir().join(format!("desktop-session-check-{}", std::process::id()));
    fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
    let mut check = Command::new(env!("CARGO_BIN_EXE_desktop-session"));
    check.arg("check").env("XDG_RUNTIME_DIR", &dir);
    let before = check.output().unwrap();
    let stale = dir.join("wayland-99.lock");
    fs::write(&stale, "12345").unwrap();
    let output = check
        .env("WAYLAND_DISPLAY", "wayland-99")
        .env("XDG_SESSION_TYPE", "wayland")
        .env("DISPLAY", ":99")
        .output()
        .unwrap();
    assert_eq!(fs::read(&stale).unwrap(), b"12345");
    fs::remove_file(stale).unwrap();
    fs::remove_dir(dir).unwrap();
    let report =
        |result: Output| String::from_utf8([result.stdout, result.stderr].concat()).unwrap();
    let after = report(output);
    assert!(after.contains("[PASS] Private runtime directory"));
    let conflict = "Graphical session already present";
    assert_eq!(report(before).contains(conflict), after.contains(conflict));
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

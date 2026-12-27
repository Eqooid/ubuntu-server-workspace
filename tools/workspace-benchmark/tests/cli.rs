#![forbid(unsafe_code)]

use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
};

struct Sandbox(PathBuf);
impl Sandbox {
    fn new(label: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "workspace-benchmark-{label}-{}",
            std::process::id()
        ));
        let mut builder = fs::DirBuilder::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            builder.mode(0o700);
        }
        builder.create(&dir).unwrap();
        Self(dir)
    }
    fn command(&self) -> Command {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_workspace-benchmark"));
        cmd.current_dir(&self.0).env_clear();
        cmd
    }
    fn run(&self, args: &[&str], code: i32) -> Output {
        let result = self.command().args(args).output().unwrap();
        assert_eq!(result.status.code(), Some(code), "{result:?}");
        assert!(
            result
                .stdout
                .iter()
                .chain(&result.stderr)
                .all(|c| c.is_ascii_graphic() || matches!(c, b' ' | b'\n'))
        );
        result
    }
}
impl Drop for Sandbox {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap()
    }
}

#[test]
fn informational_and_invalid_options_leave_no_files() {
    let dir = Sandbox::new("cli");
    for args in [&[][..], &["--help"], &["-h"]] {
        let out = dir.run(args, 0);
        assert!(out.stdout.starts_with(b"Usage: workspace-benchmark"));
        assert!(out.stderr.is_empty());
    }
    for flag in ["--version", "-V"] {
        assert_eq!(
            dir.run(&[flag], 0).stdout,
            concat!("workspace-benchmark ", env!("CARGO_PKG_VERSION"), "\n").as_bytes()
        );
    }
    for args in [
        &["--invalid"][..],
        &["--quick", "--standard"],
        &["--help", "extra"],
        &["--baseline", "--baseline"],
        &["\x1b[2J\n"],
    ] {
        let out = dir.run(args, 2);
        assert!(out.stdout.is_empty() && out.stderr.starts_with(b"error:"));
    }
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        let out = dir
            .command()
            .arg(std::ffi::OsStr::from_bytes(b"\xff"))
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(2));
        assert!(out.stderr.is_ascii());
    }
    assert_eq!(fs::read_dir(&dir.0).unwrap().count(), 0);
}

#[test]
fn rejects_output_collision_without_changing_existing_data() {
    let dir = Sandbox::new("collision");
    let path = dir.0.join("benchmark-results");
    fs::write(&path, "prior").unwrap();
    dir.run(&["--quick"], 1);
    assert_eq!(fs::read_to_string(path).unwrap(), "prior");
}

#[cfg(target_os = "linux")]
#[test]
fn rejects_linked_output() {
    use std::os::unix::fs::symlink;
    let dir = Sandbox::new("link");
    symlink(&dir.0, dir.0.join("benchmark-results")).unwrap();
    dir.run(&["--quick"], 1);
    assert_eq!(fs::read_dir(&dir.0).unwrap().count(), 1);
}

#[cfg(target_os = "linux")]
#[test]
fn headless_quick_run() {
    use std::os::unix::fs::MetadataExt;
    let dir = Sandbox::new("quick");
    let output = dir.run(&["--quick"], 0);
    assert!(output.stderr.is_empty());
    let base = dir.0.join("benchmark-results");
    let run = fs::read_dir(&base).unwrap().next().unwrap().unwrap().path();
    for path in [&base, &run] {
        assert_eq!(path.metadata().unwrap().mode() & 0o777, 0o700)
    }
    for file in ["summary.md", "environment.txt", "samples.csv"] {
        assert_eq!(run.join(file).metadata().unwrap().mode() & 0o777, 0o600);
    }
    let summary = fs::read_to_string(run.join("summary.md")).unwrap();
    assert!(summary.contains("**Complete") && summary.contains("Quick verification"));
    let env = fs::read_to_string(run.join("environment.txt")).unwrap();
    assert!(env.contains("kernel=") && env.contains("working_tree_head=unavailable"));
    let csv = fs::read_to_string(run.join("samples.csv")).unwrap();
    let mut lines = csv.lines();
    let header = lines.next().unwrap().split(',').collect::<Vec<_>>();
    let idx = |name| header.iter().position(|v| *v == name).unwrap();
    let mut last = 0.;
    let mut count = 0;
    for line in lines {
        count += 1;
        let cells = line.split(',').collect::<Vec<_>>();
        assert_eq!(cells.len(), header.len());
        for cell in cells.iter().filter(|s| !s.is_empty()) {
            assert!(cell.parse::<f64>().unwrap().is_finite())
        }
        assert_eq!(cells[0], count.to_string());
        assert_eq!(cells[idx("valid")], "1");
        let elapsed = cells[idx("elapsed_ms")].parse::<f64>().unwrap();
        assert!(elapsed > last);
        assert!((elapsed - last - cells[idx("interval_ms")].parse::<f64>().unwrap()).abs() < 0.001);
        last = elapsed;
        assert!((0.0..=100.).contains(&cells[idx("cpu_busy_pct")].parse().unwrap()));
        if count % 5 != 0 {
            assert_eq!(cells[idx("thread_count")], "")
        }
    }
    assert_eq!(count, 15);
    assert!(last >= 15000.);
    let observer_seconds: f64 = summary
        .split_once("of one logical CPU over ")
        .unwrap()
        .1
        .split_whitespace()
        .next()
        .unwrap()
        .parse()
        .unwrap();
    assert!(observer_seconds * 1000.0 > last);
}

#[cfg(target_os = "linux")]
mod linux {
    use super::*;
    use std::os::unix::fs::{MetadataExt, PermissionsExt, symlink};
    use std::path::Path;

    fn mode(path: &Path, bits: u32) {
        fs::set_permissions(path, fs::Permissions::from_mode(bits)).unwrap();
    }

    fn checkout(dir: &Sandbox, bits: u32) -> PathBuf {
        let repo = dir.0.join("checkout");
        fs::create_dir(&repo).unwrap();
        mode(&repo, bits);
        repo
    }

    fn fallback_run(label: &str, bits: u32, xdg: Option<&str>) {
        let dir = Sandbox::new(label);
        let repo = checkout(&dir, bits);
        let home = dir.0.join("home");
        fs::create_dir(&home).unwrap();
        mode(&home, 0o755);
        let mut cmd = Command::new("/bin/bash");
        cmd.env_clear().current_dir(&repo).env("HOME", &home).args([
            "-c",
            r#"umask 0002 && exec "$1" --quick"#,
            "test",
            env!("CARGO_BIN_EXE_workspace-benchmark"),
        ]);
        let mut state = home.join(".local/state");
        if let Some(value) = xdg {
            if value == "absolute" {
                state = dir.0.join("custom state");
                cmd.env("XDG_STATE_HOME", &state);
            } else {
                cmd.env("XDG_STATE_HOME", value);
            }
        }
        let out = cmd.output().unwrap();
        assert!(out.status.success(), "{out:?}");
        let app = state.join("ubuntu-server-workspace");
        let base = app.join("benchmark-results");
        let run = fs::read_dir(&base).unwrap().next().unwrap().unwrap().path();
        assert!(
            String::from_utf8(out.stdout)
                .unwrap()
                .contains(run.to_str().unwrap())
        );
        assert!(
            String::from_utf8(out.stderr)
                .unwrap()
                .contains("user state")
        );
        assert_eq!(fs::read_dir(repo).unwrap().count(), 0);
        for path in [&app, &base, &run] {
            assert_eq!(path.metadata().unwrap().mode() & 0o777, 0o700);
        }
        for name in ["summary.md", "samples.csv", "environment.txt"] {
            assert_eq!(run.join(name).metadata().unwrap().mode() & 0o777, 0o600);
        }
        assert_eq!(home.metadata().unwrap().mode() & 0o777, 0o755);
    }

    #[test]
    fn checkout_0775_uses_absolute_state() {
        fallback_run("xdg", 0o775, Some("absolute"))
    }
    #[test]
    fn world_writable_checkout_uses_home() {
        fallback_run("home", 0o777, None)
    }
    #[test]
    fn relative_state_is_ignored() {
        fallback_run("relative", 0o775, Some("relative"))
    }

    #[test]
    fn unsafe_storage_fails_without_redirecting_writes() {
        let dir = Sandbox::new("unsafe");
        let repo = checkout(&dir, 0o775);
        let run = || {
            let mut cmd = dir.command();
            cmd.current_dir(&repo).arg("--quick");
            cmd
        };
        let fails = |cmd: &mut Command| {
            let out = cmd.output().unwrap();
            assert_eq!(out.status.code(), Some(1), "{out:?}");
        };
        fails(&mut run());
        for home in ["", "/", "relative"] {
            fails(run().env("HOME", home))
        }
        let unsafe_state = dir.0.join("shared");
        fs::create_dir(&unsafe_state).unwrap();
        mode(&unsafe_state, 0o777);
        fails(run().env("XDG_STATE_HOME", &unsafe_state));
        let link = dir.0.join("linked");
        symlink(&unsafe_state, &link).unwrap();
        fails(run().env("XDG_STATE_HOME", link.join("state")));
        fails(run().env("HOME", dir.0.join("../untrusted")));
        assert_eq!(fs::read_dir(&unsafe_state).unwrap().count(), 0);
        let app = dir.0.join("ubuntu-server-workspace");
        symlink(&unsafe_state, &app).unwrap();
        fails(run().env("XDG_STATE_HOME", &dir.0).env("HOME", &dir.0));
        assert!(!dir.0.join(".local").exists());
        let local = repo.join("benchmark-results");
        fs::create_dir(&local).unwrap();
        mode(&local, 0o755);
        mode(&repo, 0o755);
        fails(run().env("HOME", &dir.0));
        assert!(!dir.0.join(".local").exists());
        assert_eq!(fs::read_dir(local).unwrap().count(), 0);
    }

    #[test]
    fn launcher_executes_only_the_successful_build_artifact() {
        let dir = Sandbox::new("launcher");
        let script = dir.0.join("scripts/benchmark.sh");
        fs::create_dir(script.parent().unwrap()).unwrap();
        fs::write(&script, include_bytes!("../../../scripts/benchmark.sh")).unwrap();
        let executable = |path: &Path, contents: &str| {
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, format!("#!/bin/bash\n{contents}\n")).unwrap();
            mode(path, 0o700);
        };
        executable(&dir.0.join("target/release/workspace-benchmark"), "exit 44");
        executable(
            &dir.0.join("target with spaces/release/workspace-benchmark"),
            r#"[[ $# == 2 && $1 == 'a b' && $2 == '*' ]] || exit 45
exit 2"#,
        );
        let cargo = dir.0.join("cargo");
        let invoke = || {
            Command::new("/bin/bash")
                .env_clear()
                .current_dir(&dir.0)
                .env("PATH", format!("{}:/usr/bin:/bin", dir.0.display()))
                .arg(&script)
                .args(["a b", "*"])
                .output()
                .unwrap()
                .status
                .code()
        };
        for failure in ["exit 1", "exit 0", "echo malformed"] {
            executable(&cargo, failure);
            assert_eq!(invoke(), Some(1));
        }
        let message = r#"printf '{"reason":"compiler-artifact","target":{"kind":["bin"],"name":"workspace-benchmark"},"executable":"%s/target with spaces/release/workspace-benchmark","fresh":true}\n' "$PWD""#;
        executable(&cargo, message);
        assert_eq!(invoke(), Some(2));
        executable(&cargo, &format!("{message}\n{message}"));
        assert_eq!(invoke(), Some(1));
    }
}

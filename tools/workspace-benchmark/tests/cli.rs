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
}

use super::*;
use std::fs::{self, DirBuilder, Permissions};
use std::io::Read;
use std::os::unix::fs::{DirBuilderExt, PermissionsExt, symlink};
use std::os::unix::net::UnixListener;
use std::path::PathBuf;
use std::process;
use std::sync::Barrier;
use std::sync::atomic::{AtomicUsize, Ordering};

struct PrivateDir(PathBuf, u32);

impl PrivateDir {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let path = env::temp_dir().join(format!(
            "t07-{}-{}",
            process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        DirBuilder::new().mode(0o700).create(&path).unwrap();
        let uid = path.metadata().unwrap().uid();
        Self(path, uid)
    }
}

impl Drop for PrivateDir {
    fn drop(&mut self) {
        fs::remove_dir(&self.0).unwrap();
    }
}

#[test]
fn runtime_is_bound_to_the_user_and_rejects_links_and_unsafe_modes() {
    let PrivateDir(ref path, uid) = PrivateDir::new();
    assert!(runtime::standard_path(uid, Some(path)).is_err());
    assert!(runtime::standard_path(uid, None).is_err());
    let expected = PathBuf::from(format!("/run/user/{uid}"));
    assert_eq!(runtime::standard_path(uid, Some(&expected)), Ok(expected));
    assert!(runtime::reserve(path, uid.wrapping_add(1)).is_err());
    let link = path.join("link");
    symlink(path, &link).unwrap();
    assert!(runtime::reserve(&link, uid).is_err());
    fs::remove_file(link).unwrap();
    fs::set_permissions(path, Permissions::from_mode(0o750)).unwrap();
    assert!(runtime::reserve(path, uid).is_err());
}

#[test]
fn concurrent_reservation_has_one_winner_until_release() {
    let PrivateDir(ref path, uid) = PrivateDir::new();
    let barrier = Barrier::new(2);
    let acquire = || {
        barrier.wait();
        runtime::reserve(path, uid)
    };
    let (first, second) = thread::scope(|scope| {
        let other = scope.spawn(acquire);
        (acquire(), other.join().unwrap())
    });
    assert_ne!(first.is_ok(), second.is_ok());
    let owner = first.or(second).unwrap();
    for _ in 0..2 {
        assert_eq!(
            runtime::reserve(path, uid).unwrap_err(),
            "A desktop session is already running."
        );
    }
    drop(owner);
    runtime::reserve(path, uid).unwrap();
}

#[test]
fn launch_uses_only_the_embedded_config_and_selected_environment() {
    let PrivateDir(ref path, uid) = PrivateDir::new();
    let local = LocalSession {
        uid,
        seat: "seat-lab".into(),
    };
    runtime::with_config(path, &mut Vec::new(), |config, socket| {
        assert_eq!(config.metadata().unwrap().mode() & 0o777, 0o600);
        assert_eq!(
            config.parent().unwrap().metadata().unwrap().mode() & 0o777,
            0o700
        );
        let text = fs::read_to_string(config).unwrap();
        assert_eq!(
            text.lines()
                .filter(|line| !line.is_empty() && !line.starts_with('#'))
                .collect::<Vec<_>>(),
            [
                "swaynag_command -",
                "swaybg_command -",
                "xwayland disable",
                "bindsym Mod4+Shift+e exit",
                "bindsym Control+Mod1+Shift+q exit"
            ]
        );
        let command = sway(&local, path, config, socket);
        assert_eq!(command.get_program(), "/usr/bin/sway");
        assert_eq!(
            command.get_args().collect::<Vec<_>>(),
            ["-c".as_ref(), config.as_os_str()]
        );
        assert_eq!(command.get_current_dir(), Some(path.as_path()));
        let vars = command
            .get_envs()
            .map(|(k, v)| (k.to_str().unwrap(), v.unwrap()))
            .collect::<std::collections::BTreeMap<_, _>>();
        assert_eq!(vars["SWAYSOCK"], socket.as_os_str());
        assert_eq!(vars["XDG_SEAT"], "seat-lab");
        assert_eq!(vars["XDG_RUNTIME_DIR"], path.as_os_str());
        assert!(vars.keys().all(|k| matches!(
            *k,
            "HOME" | "LANG" | "PATH" | "SWAYSOCK" | "XDG_SEAT" | "XDG_RUNTIME_DIR"
        )));
        Ok(())
    })
    .unwrap();
}

#[test]
fn missing_executable_releases_owned_config_and_preserves_old_files() {
    let PrivateDir(ref path, uid) = PrivateDir::new();
    let old = path.join("old");
    fs::write(&old, "keep").unwrap();
    let result = runtime::with_config(path, &mut Vec::new(), |config, socket| {
        assert!(config.exists());
        assert!(runtime::with_config(path, &mut Vec::new(), |_, _| panic!()).is_err());
        supervise(
            &mut Command::new(path.join("missing")),
            socket,
            uid,
            STARTUP,
            &mut Vec::new(),
        )
    });
    assert_eq!(result, Err("Cannot launch Sway."));
    assert_eq!(fs::read_to_string(&old).unwrap(), "keep");
    fs::remove_file(old).unwrap();
}

#[test]
fn replaced_config_survives_and_cleanup_failure_is_separate() {
    let PrivateDir(ref path, _) = PrivateDir::new();
    let mut replacement = PathBuf::new();
    let mut err = Vec::new();
    let result = runtime::with_config(path, &mut err, |config, _| {
        fs::remove_file(config).unwrap();
        fs::write(config, "foreign").unwrap();
        replacement = config.to_owned();
        Err("original failure")
    });
    assert_eq!(result, Err("original failure"));
    assert!(err.starts_with(b"Cleanup incomplete"));
    assert_eq!(fs::read(&replacement).unwrap(), b"foreign");
    fs::remove_file(&replacement).unwrap();
    fs::remove_dir(replacement.parent().unwrap()).unwrap();
}

fn sleeper() -> Command {
    let mut command = Command::new("/usr/bin/sleep");
    command.arg("30");
    command
}

#[test]
fn cleanup_does_not_follow_a_replaced_directory() {
    let PrivateDir(ref path, _) = PrivateDir::new();
    let moved = path.join("moved");
    let mut link = PathBuf::new();
    let result = runtime::with_config(path, &mut Vec::new(), |config, _| {
        link = config.parent().unwrap().to_owned();
        fs::rename(&link, &moved).unwrap();
        symlink(&moved, &link).unwrap();
        Ok(())
    });
    assert!(result.is_err());
    fs::remove_file(link).unwrap();
    fs::remove_file(moved.join("config")).unwrap();
    fs::remove_dir(moved).unwrap();
}

#[test]
fn early_exit_cannot_establish_readiness() {
    let PrivateDir(ref path, uid) = PrivateDir::new();
    let mut out = Vec::new();
    let result = supervise(
        &mut Command::new("/usr/bin/true"),
        &path.join("ipc"),
        uid,
        STARTUP,
        &mut out,
    );
    assert_eq!(
        result,
        Err("Sway exited before desktop readiness was confirmed.")
    );
    assert_eq!(out, b"Starting desktop session...\n");
}

#[test]
fn timeout_reaps_only_the_owned_child_and_preserves_stale_socket() {
    let PrivateDir(ref path, uid) = PrivateDir::new();
    let socket = path.join("ipc");
    drop(UnixListener::bind(&socket).unwrap());
    let mut sentinel = sleeper().spawn().unwrap();
    let mut child = sleeper().spawn().unwrap();
    let result = ipc::wait(
        &mut child,
        &socket,
        uid,
        Instant::now() + Duration::from_millis(100),
    );
    let cleaned = stop(&mut child);
    let sentinel_alive = sentinel.try_wait().unwrap().is_none();
    stop(&mut sentinel);
    assert_eq!(result, Err("Timed out waiting for Sway readiness."));
    assert!(cleaned && child.try_wait().unwrap().is_some());
    assert!(sentinel_alive);
    fs::remove_file(socket).unwrap();
}

#[test]
fn rejects_unrelated_listener_and_symlink_without_sending_a_request() {
    let PrivateDir(ref path, uid) = PrivateDir::new();
    let socket = path.join("ipc");
    let listener = UnixListener::bind(&socket).unwrap();
    let link = path.join("link");
    symlink(&socket, &link).unwrap();
    for file in [&link, &socket] {
        let result = supervise(&mut sleeper(), file, uid, STARTUP, &mut Vec::new());
        assert_eq!(
            result,
            Err("Cannot verify the Sway IPC socket and child identity.")
        );
    }
    listener.set_nonblocking(true).unwrap();
    let (mut connection, _) = listener.accept().unwrap();
    assert_eq!(connection.read(&mut [0; 1]).unwrap(), 0);
    assert!(listener.accept().is_err());
    fs::remove_file(link).unwrap();
    fs::remove_file(socket).unwrap();
}

// Re-execute this test alone as a real child so SO_PEERCRED observes its PID.
// Wait for the supervisor to close the successful probe before exiting.
#[test]
fn simulated_compositor() {
    if let Some(mode) = env::var_os("T07_TEST_REPLY") {
        let path = PathBuf::from(env::var_os("T07_TEST_SOCKET").unwrap());
        let runtime = path.parent().unwrap();
        assert_eq!(
            runtime::reserve(runtime, runtime.metadata().unwrap().uid()).unwrap_err(),
            "A desktop session is already running."
        );
        let listener = UnixListener::bind(&path).unwrap();
        let (mut stream, _) = listener.accept().unwrap();
        let mut request = [0; 14];
        stream.read_exact(&mut request).unwrap();
        assert_eq!(&request, b"i3-ipc\0\0\0\0\x08\0\0\0");
        stream.write_all(b"i3-ipc\x0d\0\0\0\x08\0\0\0").unwrap();
        if mode != "stall" {
            let body = if mode == "bad" {
                b"[ \"invalid\" ]"
            } else {
                b"[ \"default\" ]"
            };
            stream.write_all(body).unwrap();
        }
        assert_eq!(stream.read(&mut [0; 1]).unwrap(), 0);
        process::exit(if mode == "nonzero" { 7 } else { 0 });
    }

    for (mode, expected) in [
        ("normal", Ok(())),
        ("nonzero", Err("Sway exited abnormally.")),
        ("bad", Err("Sway IPC readiness request failed.")),
        ("stall", Err("Timed out waiting for Sway readiness.")),
    ] {
        let PrivateDir(ref path, uid) = PrivateDir::new();
        let socket = path.join("ipc");
        let mut cmd = Command::new(env::current_exe().unwrap());
        cmd.args(["--exact", "start::tests::simulated_compositor"])
            .env("T07_TEST_SOCKET", &socket)
            .env("T07_TEST_REPLY", mode)
            .stdout(Stdio::null());
        let timeout = if mode == "stall" {
            Duration::from_secs(1)
        } else {
            STARTUP
        };
        let mut out = Vec::new();
        let reservation = runtime::reserve(path, uid).unwrap();
        let result = supervise(&mut cmd, &socket, uid, timeout, &mut out);
        drop(reservation);
        runtime::reserve(path, uid).unwrap();
        fs::remove_file(socket).unwrap();
        assert_eq!(result, expected, "{mode}");
        assert_eq!(
            out.ends_with(b"Desktop session ready.\n"),
            matches!(mode, "normal" | "nonzero")
        );
    }
}

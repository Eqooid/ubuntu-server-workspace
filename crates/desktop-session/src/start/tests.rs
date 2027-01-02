use super::*;
use std::fs::{self, DirBuilder, File, Permissions};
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
            "t08-{}-{}",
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
        if !thread::panicking() {
            fs::remove_dir(&self.0).unwrap();
        }
    }
}

#[test]
fn shell_uses_only_a_trusted_sibling() {
    let PrivateDir(ref dir, uid) = PrivateDir::new();
    let launcher = dir.join("desktop-session");
    let client = dir.join("workspace-shell");
    assert!(shell::command(&launcher, uid).is_err());
    symlink("/usr/bin/true", &client).unwrap();
    assert!(shell::command(&launcher, uid).is_err());
    fs::remove_file(&client).unwrap();
    File::create(&client).unwrap();
    fs::set_permissions(&client, Permissions::from_mode(0o4755)).unwrap();
    assert!(shell::command(&launcher, uid).is_err());
    fs::set_permissions(&client, Permissions::from_mode(0o755)).unwrap();
    assert_eq!(
        shell::command(&launcher, uid).unwrap().get_program(),
        client
    );
    fs::remove_file(client).unwrap();
}

#[test]
fn missing_or_linked_home_is_rejected() {
    let PrivateDir(ref dir, uid) = PrivateDir::new();
    let launcher = dir.join("desktop-session");
    let client = dir.join("workspace-home");
    assert!(home::command(&launcher, uid).is_err());
    symlink("/usr/bin/true", &client).unwrap();
    assert!(home::command(&launcher, uid).is_err());
    fs::remove_file(client).unwrap();
}

#[test]
fn development_home_requires_a_trusted_executable_beside_the_launcher() {
    let PrivateDir(ref dir, uid) = PrivateDir::new();
    let launcher = dir.join("desktop-session");
    let client = dir.join("workspace-home");
    File::create(&client).unwrap();
    for mode in [0o644, 0o775, 0o757, 0o4755, 0o2755] {
        fs::set_permissions(&client, Permissions::from_mode(mode)).unwrap();
        assert!(home::command(&launcher, uid).is_err());
    }
    fs::set_permissions(&client, Permissions::from_mode(0o755)).unwrap();
    assert_eq!(home::command(&launcher, uid).unwrap().get_program(), client);
    fs::set_permissions(dir, Permissions::from_mode(0o777)).unwrap();
    assert!(home::command(&launcher, uid).is_err());
    fs::remove_file(client).unwrap();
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
    let mut storage = runtime::Storage::create(path, uid).unwrap();
    let (config, socket) = storage.prepare().unwrap();
    assert_eq!(config.metadata().unwrap().mode() & 0o777, 0o600);
    assert_eq!(
        config.parent().unwrap().metadata().unwrap().mode() & 0o777,
        0o700
    );
    let text = fs::read_to_string(&config).unwrap();
    for line in [
        "swaynag_command -",
        "swaybg_command -",
        "xwayland disable",
        "bindsym --no-repeat Mod4+Return $terminal",
        "bindsym --no-repeat Control+Mod1+t $terminal",
        "bindsym Mod4+Shift+e exit",
        "bindsym Control+Mod1+Shift+q exit",
        "mode work {",
        "mode confirm {",
        "bindsym Mod4+h workspace number 1",
    ] {
        assert!(text.lines().any(|s| s == line), "{line}");
    }
    assert!(!text.lines().any(|s| s.trim_start().starts_with("exec ")));
    assert!(text.contains("set $terminal exec /usr/bin/printenv WAYLAND_DISPLAY"));
    assert_eq!(text.matches("mode confirm;").count(), 2);
    assert_eq!(
        text.matches("bindsym --no-repeat Mod4+F6 nop workspace-panel")
            .count(),
        2
    );
    assert!(text.contains("bindsym Escape mode work;"));
    assert!(text.contains("bindsym Mod4+t workspace number 2"));
    assert!(text.contains(r#"for_window [app_id="^org\.eqooid\.WorkspaceHome$"] floating enable"#));
    let command = sway(&local, path, &config, &socket);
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
    storage.cleanup().unwrap();
}

#[test]
fn foot_config_is_lazy_private_and_rejects_edits_or_replacement() {
    let PrivateDir(ref path, uid) = PrivateDir::new();
    let mut storage = runtime::Storage::create(path, uid).unwrap();
    let (config, _) = storage.prepare().unwrap();
    let foot = config.with_file_name("foot.ini");
    assert!(!foot.exists());
    assert_eq!(storage.foot_config().unwrap(), foot);
    assert_eq!(foot.metadata().unwrap().mode() & 0o777, 0o600);
    let text = fs::read_to_string(&foot).unwrap();
    for value in [
        "background=171b20",
        "foreground=d8dee5",
        "selection-background=6096ba",
        "alpha=1.0",
        "pad=8x8",
        "JetBrains Mono",
        "monospace",
        "spawn-terminal=none",
    ] {
        assert!(text.contains(value));
    }
    fs::write(&foot, text.replace("171b20", "abcdef")).unwrap();
    assert!(storage.foot_config().is_err());
    fs::remove_file(&foot).unwrap();
    fs::write(&foot, &text).unwrap();
    assert!(storage.foot_config().is_err());
    assert!(storage.cleanup().is_err());
    assert_eq!(fs::read_to_string(&foot).unwrap(), text);
    fs::remove_file(foot).unwrap();
    storage.cleanup().unwrap();
}

#[test]
fn replaced_config_or_link_is_never_unlinked() {
    let PrivateDir(ref path, uid) = PrivateDir::new();
    let sentinel = path.join("keep");
    fs::write(&sentinel, "foreign").unwrap();
    for link in [false, true] {
        let mut storage = runtime::Storage::create(path, uid).unwrap();
        let (config, _) = storage.prepare().unwrap();
        fs::remove_file(&config).unwrap();
        if link {
            symlink(&sentinel, &config).unwrap();
        } else {
            fs::write(&config, "foreign").unwrap();
        }
        assert!(storage.cleanup().is_err());
        assert_eq!(fs::read(&config).unwrap(), b"foreign");
        assert_eq!(config.is_symlink(), link);
        fs::remove_file(&config).unwrap();
        fs::remove_dir(config.parent().unwrap()).unwrap();
    }
    fs::remove_file(sentinel).unwrap();
}

#[test]
fn cleanup_accepts_unlinked_resources_but_reports_renames() {
    let PrivateDir(ref path, uid) = PrivateDir::new();
    let mut storage = runtime::Storage::create(path, uid).unwrap();
    let (config, _) = storage.prepare().unwrap();
    let moved = path.join("moved-config");
    fs::rename(&config, &moved).unwrap();
    assert!(storage.cleanup().is_err());
    assert!(moved.is_file());
    fs::remove_file(moved).unwrap();
    storage.cleanup().unwrap();
    storage.cleanup().unwrap();
}

#[test]
fn cleanup_does_not_follow_replaced_session_or_runtime_directory() {
    let PrivateDir(ref path, uid) = PrivateDir::new();
    let root = path.join("runtime");
    let moved = path.join("moved");
    DirBuilder::new().mode(0o700).create(&root).unwrap();
    for replace_root in [false, true] {
        let mut storage = runtime::Storage::create(&root, uid).unwrap();
        let (config, _) = storage.prepare().unwrap();
        let original = if replace_root {
            &root
        } else {
            config.parent().unwrap()
        };
        fs::rename(original, &moved).unwrap();
        symlink(&moved, original).unwrap();
        assert!(storage.cleanup().is_err());
        assert!(config.exists());
        fs::remove_file(original).unwrap();
        fs::rename(&moved, original).unwrap();
        storage.cleanup().unwrap();
    }
    fs::remove_dir(root).unwrap();
}

#[test]
fn stale_directories_wayland_and_unrelated_entries_survive() {
    let PrivateDir(ref path, uid) = PrivateDir::new();
    let old = path.join(format!("desktop-session-{}", process::id()));
    fs::create_dir(&old).unwrap();
    let wayland = path.join("wayland-1");
    let _listener = UnixListener::bind(&wayland).unwrap();
    let mut storage = runtime::Storage::create(path, uid).unwrap();
    let (config, socket) = storage.prepare().unwrap();
    let file = config.with_file_name("foreign");
    fs::write(&file, "keep").unwrap();
    let _other = UnixListener::bind(&socket).unwrap();
    assert!(storage.cleanup().is_err());
    assert!(!config.exists());
    assert_eq!(fs::read(&file).unwrap(), b"keep");
    fs::remove_file(file).unwrap();
    fs::remove_file(socket).unwrap();
    storage.cleanup().unwrap();
    fs::remove_file(wayland).unwrap();
    fs::remove_dir(old).unwrap();
}

fn sleeper() -> Command {
    let mut command = Command::new("/usr/bin/sleep");
    command.arg("15");
    command
}

// Only the private direct children of these tests can be signalled. Bound the
// outer wait even if the production supervisor stops responding.
struct Guard(Child);

impl Drop for Guard {
    fn drop(&mut self) {
        if matches!(self.0.try_wait(), Ok(None)) {
            let _ = self.0.kill();
            let _ = reaped(&mut self.0);
        }
    }
}

fn fixture(root: &Path, mode: &str) -> Command {
    let mut cmd = Command::new(env::current_exe().unwrap());
    cmd.args([
        "--exact",
        "start::tests::simulated_compositor",
        "--nocapture",
    ])
    .env("T08_ROOT", root)
    .env("T08_CASE", mode)
    .stdout(Stdio::null());
    if mode == "shell-launcher" {
        cmd.env("HOME", root)
            .env("XDG_DATA_HOME", root)
            .env("XDG_DATA_DIRS", root.join("empty"));
    }
    cmd
}

fn simulate(root: &Path, mode: &str, socket: &Path) {
    // Bound accept, reads and deliberately stalled peers even if the
    // supervisor disappears. The test harness runs only this one case.
    thread::spawn(|| {
        thread::sleep(Duration::from_secs(12));
        process::exit(98);
    });
    assert!(runtime::reserve(root, root.metadata().unwrap().uid()).is_err());
    // Check the exec boundary before changing dispositions in any fake.
    let status = fs::read_to_string("/proc/thread-self/status").unwrap();
    for field in ["SigBlk:", "SigIgn:"] {
        let mask = status
            .lines()
            .find_map(|line| line.strip_prefix(field))
            .unwrap();
        let mask = u64::from_str_radix(mask.trim(), 16).unwrap();
        for number in [1, 2, 15, 17] {
            assert_eq!(mask & (1 << (number - 1)), 0, "{field} signal {number}");
        }
    }
    let listener = UnixListener::bind(socket).unwrap();
    let (mut stream, _) = listener.accept().unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    let mut request = [0; 14];
    stream.read_exact(&mut request).unwrap();
    assert_eq!(&request, b"i3-ipc\0\0\0\0\x08\0\0\0");
    if matches!(mode, "bad" | "stall" | "ipc") {
        fs::remove_file(socket).unwrap();
    }
    let body: &[u8] = if mode == "bad" {
        b"[ \"invalid\" ]"
    } else {
        br#"[ "default", "work", "confirm" ]"#
    };
    let mut header = request;
    header[6] = body.len() as u8;
    stream.write_all(&header).unwrap();
    if mode == "ipc" || mode == "stall" {
        fs::write(root.join("phase"), "ipc").unwrap();
        thread::sleep(Duration::from_secs(10));
        process::exit(97);
    }
    if mode == "ignore" {
        linux::test::ignore_term();
    }
    stream.write_all(body).unwrap();
    // Read EOF before exiting so the supervisor has already validated the
    // entire response and checked liveness.
    assert_eq!(stream.read(&mut [0; 1]).unwrap(), 0);
    if mode == "bad" {
        process::exit(0);
    }
    reply(&listener, b"exec /usr/bin/printenv WAYLAND_DISPLAY");
    let display = root.join("wayland-7");
    let wayland = UnixListener::bind(&display).unwrap();
    announce();
    let mut client = wayland.accept().unwrap().0;
    let mut shell =
        (mode.starts_with("shell-") || mode == "windows").then(|| wayland.accept().unwrap().0);
    if mode == "shell-launcher" {
        reply(
            &listener,
            br#"[app_id="^org\.eqooid\.WorkspaceHome$"] focus"#,
        );
        let _failed = wayland.accept().unwrap();
        reply(&listener, b"workspace number 2");
        reply(&listener, b"mode work");
        reply(&listener, b"mode default");
        reply(&listener, b"workspace number 1");
        let _application = wayland.accept().unwrap();
        reply(&listener, b"workspace number 2");
        reply(&listener, b"mode work");
        let _foot = wayland.accept().unwrap();
        reply(&listener, b"workspace number 2");
        fs::remove_file(&display).unwrap();
        fs::remove_file(socket).unwrap();
        fs::write(root.join("exit-home"), "").unwrap();
        thread::sleep(Duration::from_secs(10));
        process::exit(92);
    }
    if !matches!(mode, "windows" | "home-actions") {
        fs::remove_file(&display).unwrap();
    }
    if !matches!(mode, "residue" | "windows" | "home-actions") {
        fs::remove_file(socket).unwrap();
    }
    if mode.starts_with("home-") && mode != "home-actions" {
        thread::sleep(Duration::from_secs(10));
        process::exit(94);
    }
    // Harness output precedes the marker sent upon the supervisor's Active reply.
    let mut byte = [0];
    while byte[0] != b'!' {
        client.read_exact(&mut byte).unwrap();
    }
    if mode.starts_with("shell-") {
        let mut shell = shell.take().unwrap();
        if mode == "shell-pending" {
            fs::write(root.join("phase"), "shell starting").unwrap();
        } else if mode.starts_with("shell-exit-")
            || matches!(mode, "shell-ready" | "shell-interrupt" | "shell-graphite")
        {
            // Wait until the optional child has received the supervisor's Active.
            let mut byte = [0];
            while byte[0] != b'!' {
                shell.read_exact(&mut byte).unwrap();
            }
            if mode == "shell-exit-sway-first" {
                process::exit(0);
            } else if mode.starts_with("shell-exit-") {
                use std::io::BufRead;
                let mut pid = String::new();
                io::BufReader::new(shell).read_line(&mut pid).unwrap();
                let child = PathBuf::from(format!("/proc/{}", pid.trim().parse::<u32>().unwrap()));
                // Only the supervisor can reap the shell. Keep Sway alive
                // until the supervisor has observed that exit.
                while child.exists() {
                    thread::yield_now();
                }
                match mode {
                    "shell-exit-normal" => process::exit(0),
                    "shell-exit-abnormal" => process::exit(7),
                    "shell-exit-interrupt" => fs::write(root.join("phase"), "reaped").unwrap(),
                    _ => unreachable!(),
                }
            } else if mode == "shell-interrupt" {
                fs::write(root.join("phase"), "active").unwrap();
            } else {
                fs::write(root.join("exit-home"), "").unwrap();
            }
        } else {
            // Home must still be active after the failed shell disconnects.
            let mut bytes = Vec::new();
            shell.read_to_end(&mut bytes).unwrap();
            assert_eq!(bytes.contains(&b'!'), mode == "shell-crash");
            fs::write(root.join("exit-home"), "").unwrap();
        }
        thread::sleep(Duration::from_secs(10));
        process::exit(92);
    }
    match mode {
        "home-actions" => {
            for attempt in 1..=2 {
                let _stream = wayland.accept().unwrap();
                reply(&listener, b"workspace number 2");
                reply(&listener, b"mode work");
                if attempt == 1 {
                    reply(&listener, b"mode default");
                    reply(&listener, b"workspace number 1");
                }
            }
            fs::remove_file(display).unwrap();
            fs::remove_file(socket).unwrap();
            thread::sleep(Duration::from_secs(10));
            process::exit(93);
        }
        "windows" => {
            simulate_windows(root, &listener, &wayland);
            fs::remove_file(socket).unwrap();
            process::exit(0);
        }
        "normal" | "cleanup" => process::exit(0),
        "nonzero" | "residue" => process::exit(7),
        "signal" => {
            linux::test::signal_self();
            process::exit(96);
        }
        _ => {
            let alive = File::create(root.join("alive")).unwrap();
            alive.try_lock().unwrap();
            fs::write(root.join("phase"), "active").unwrap();
            thread::sleep(Duration::from_secs(10));
            process::exit(95);
        }
    }
}

// Exercise the actual request channel, peer checks and mode commands. The
// outer supervisor timeout and fake's watchdog bound even a missing accept.
fn reply(ipc: &UnixListener, expected: &[u8]) {
    let (mut stream, _) = ipc.accept().unwrap();
    let mut header = [0; 14];
    stream.read_exact(&mut header).unwrap();
    assert_eq!(&header[..6], b"i3-ipc");
    assert_eq!(header[6] as usize, expected.len());
    assert_eq!(&header[7..], &[0; 7]);
    let mut command = vec![0; expected.len()];
    stream.read_exact(&mut command).unwrap();
    assert_eq!(command, expected);
    let body = br#"[ { "success": true } ]"#;
    header[6] = body.len() as u8;
    stream.write_all(&header).unwrap();
    stream.write_all(body).unwrap();
}

fn announce() {
    assert!(
        Command::new("/usr/bin/printenv")
            .arg("WAYLAND_DISPLAY")
            .env("WAYLAND_DISPLAY", "wayland-7")
            .status()
            .unwrap()
            .success()
    );
}

fn simulate_windows(root: &Path, ipc: &UnixListener, wayland: &UnixListener) {
    let path = root.join("wayland-7");
    let request = || {
        announce();
        let stream = wayland.accept().unwrap().0;
        reply(ipc, b"workspace number 2");
        stream
    };
    let mode = |expected: &[u8]| reply(ipc, expected);
    let ready = |i| {
        let marker = root.join(format!("{i}"));
        let deadline = Instant::now() + Duration::from_secs(2);
        loop {
            if let Some(pid) = fs::read_to_string(&marker)
                .ok()
                .and_then(|s| s.parse::<u32>().ok())
            {
                return (marker, PathBuf::from(format!("/proc/{pid}")));
            }
            assert!(Instant::now() < deadline);
            pause(deadline);
        }
    };
    drop(request());
    mode(b"mode work");
    mode(b"mode default"); // missing executable
    mode(b"workspace number 1");
    let mut first = request();
    mode(b"mode work");
    let (a, _) = ready(2);
    let mut second = request();
    let (b, pid) = ready(3);
    fs::remove_file(a).unwrap();
    assert_eq!(first.read(&mut [0]).unwrap(), 0);
    assert!(pid.exists());
    fs::remove_file(b).unwrap();
    assert_eq!(second.read(&mut [0]).unwrap(), 0);
    mode(b"mode default");
    mode(b"workspace number 1");
    let _last = request();
    mode(b"mode work");
    ready(4);
    fs::remove_file(path).unwrap();
}

#[test]
fn failed_launch_retry_independent_windows_reopen_and_owned_shutdown() {
    let PrivateDir(ref root, _) = PrivateDir::new();
    let mut sentinel = Guard(sleeper().spawn().unwrap());
    run_case(root, "windows");
    let marker = root.join("4");
    let pid = fs::read_to_string(&marker).unwrap();
    assert!(!Path::new(&format!("/proc/{pid}")).exists());
    assert!(sentinel.0.try_wait().unwrap().is_none());
    fs::remove_file(marker).unwrap();
}

fn supervise_case(root: &Path, mode: &str) {
    let signals = linux::Signals::install().unwrap();
    let uid = root.metadata().unwrap().uid();
    let storage = runtime::Storage::create(root, uid).unwrap();
    let mut session = Session::new(storage, &signals);
    let timeout = if mode == "stale" {
        Duration::from_millis(150)
    } else if matches!(mode, "stall" | "home-timeout") {
        Duration::from_secs(1)
    } else {
        STARTUP
    };
    let mut out = Vec::new();
    let mut socket = PathBuf::new();
    let mut other = None;
    let mut launches = 0;
    let terminal = |storage: &mut runtime::Storage, _: &Path, name: &str| {
        assert!(matches!(
            mode,
            "windows" | "home-actions" | "shell-launcher"
        ));
        assert_eq!(name, "wayland-7");
        assert!(storage.foot_config().unwrap().is_file());
        launches += 1;
        if mode == "shell-launcher" {
            return Ok(sleeper());
        }
        if launches == 1 {
            return Ok(Command::new(root.join("missing-foot")));
        }
        if mode == "home-actions" {
            return Ok(sleeper());
        }
        let mut cmd = fixture(root, "client");
        cmd.env("INDEX", launches.to_string());
        Ok(cmd)
    };
    let mut diagnostics = Vec::new();
    let mut home = fixture(root, "home");
    home.env("HOME_CASE", mode);
    let shell = if mode == "shell-missing" {
        Ok(Command::new(root.join("missing-shell")))
    } else if mode.starts_with("shell-") || mode == "windows" {
        let mut command = fixture(root, "shell");
        command.env("SHELL_CASE", mode);
        Ok(command)
    } else {
        shell::command(&root.join("desktop-session"), uid)
    };
    let result = session.supervise(
        uid,
        timeout,
        &mut out,
        &mut diagnostics,
        (home, shell, terminal),
        |config, ipc| {
            assert!(config.exists());
            socket = ipc.to_owned();
            match mode {
                "start" => linux::test::signal_self(),
                "missing" => return Command::new(root.join("missing")),
                "denied" => return Command::new(config),
                "early" => return Command::new("/usr/bin/true"),
                "stale" => {
                    drop(UnixListener::bind(ipc).unwrap());
                    return sleeper();
                }
                "link" | "foreign" => {
                    let path = if mode == "link" {
                        root.join("other")
                    } else {
                        ipc.to_owned()
                    };
                    other = Some(UnixListener::bind(&path).unwrap());
                    if mode == "link" {
                        symlink(path, ipc).unwrap();
                    }
                    return sleeper();
                }
                _ => {}
            }
            let mut cmd = fixture(root, mode);
            cmd.env("T08_SOCKET", ipc);
            cmd
        },
    );
    let pid = session.child.as_ref().map(Child::id);
    if mode.starts_with("shell-") {
        let message = String::from_utf8(diagnostics.clone()).unwrap();
        let expected = match mode {
            "shell-launcher" => "Cannot open application.",
            "shell-crash" => "exited unexpectedly",
            "shell-timeout" | "shell-stuck" => "readiness timed out",
            "shell-invalid" => "protocol failure",
            "shell-missing" => "Cannot launch",
            "shell-protocol" => "zwlr_layer_shell_v1",
            "shell-early" => "exited before readiness",
            "shell-graphite" => "Using graphite",
            "shell-ready" | "shell-interrupt" | "shell-pending" => "",
            mode if mode.starts_with("shell-exit-") => "",
            _ => unreachable!(),
        };
        assert!(message.contains(expected), "{mode}: {message}");
        assert_eq!(message.is_empty(), expected.is_empty(), "{mode}: {message}");
        let running = expected.is_empty() || matches!(mode, "shell-graphite" | "shell-launcher");
        assert_eq!(session.shell.socket().is_some(), running);
        assert_eq!(session.shell.deadline().is_some(), mode == "shell-pending");
        if !running {
            assert!(message.contains("Continuing with Workspace Home."));
        }
    }
    assert_eq!(
        session.home.is_some(),
        out.ends_with(b"Desktop session ready.\n") || matches!(mode, "home-timeout" | "home-start")
    );
    if mode == "windows" {
        assert!(diagnostics.starts_with(b"Cannot start Foot."));
        assert_eq!(diagnostics.iter().filter(|b| **b == b'\n').count(), 1);
    }
    assert!(runtime::reserve(root, uid).is_err());
    let mut err = Vec::new();
    if mode == "cleanup" {
        assert!(result.is_ok());
        linux::test::signal_self();
    }
    if mode == "shell-launcher" {
        assert!(session.terminals.keep_confirmation);
        assert_eq!(session.apps.len(), 1);
        assert!(!String::from_utf8_lossy(&diagnostics).contains("private-argument"));
    }
    let outcome = session.finish(result.clone(), &mut err);
    assert!(session.apps.is_empty());
    assert_eq!(
        launches,
        match mode {
            "windows" => 4,
            "shell-launcher" => 1,
            "home-actions" => 2,
            _ => 0,
        }
    );
    assert!(session.terminals.empty());
    assert!(session.home.is_none());
    assert!(session.shell.socket().is_none());
    if mode == "shell-stuck" {
        assert!(result.is_ok());
        assert!(
            outcome
                .as_ref()
                .unwrap_err()
                .contains("required termination")
        );
    } else if mode != "cleanup" {
        assert_eq!(outcome, result);
    }
    assert!(session.child.is_none());
    if let Some(pid) = pid {
        assert!(
            !Path::new(&format!("/proc/{pid}")).exists(),
            "child unreaped"
        );
    }
    runtime::reserve(root, uid).unwrap();
    session.finish(Ok(()), &mut err).unwrap();
    let expected = match mode {
        "shell-interrupt" | "shell-pending" | "shell-exit-interrupt" => Some("SIGTERM"),
        "shell-exit-abnormal" => Some("Sway exited abnormally (exit status: 7)"),
        "shell-stuck" => Some("Workspace Shell shutdown timed out"),
        mode if mode.starts_with("shell-") => None,
        "normal" | "windows" | "home-actions" => None,
        "home-start" => Some("Workspace Home failed"),
        "home-timeout" => Some("Workspace Home readiness timed out"),
        "home-duplicate" => Some("protocol failure"),
        "home-crash" => Some("exited unexpectedly"),
        "nonzero" | "residue" => Some("exit status: 7"),
        "signal" => Some("signal: 15"),
        "bad" => Some("IPC readiness request failed"),
        "stall" | "stale" => Some("Timed out waiting"),
        "foreign" | "link" => Some("Cannot verify the Sway IPC socket"),
        "int" => Some("SIGINT"),
        "hup" => Some("SIGHUP"),
        "term" | "start" | "ipc" | "ignore" | "cleanup" => Some("SIGTERM"),
        "missing" => Some("executable missing"),
        "denied" => Some("Permission denied"),
        "early" => Some("exited before"),
        _ => panic!("unexpected test mode"),
    };
    if let Some(cause) = expected {
        assert!(
            outcome.as_ref().unwrap_err().contains(cause),
            "{mode}: {outcome:?}"
        );
    } else {
        outcome.unwrap();
    }
    assert_eq!(
        out.ends_with(b"Desktop session ready.\n"),
        mode.starts_with("shell-")
            || matches!(
                mode,
                "normal"
                    | "windows"
                    | "nonzero"
                    | "home-actions"
                    | "home-crash"
                    | "home-duplicate"
                    | "residue"
                    | "signal"
                    | "int"
                    | "term"
                    | "hup"
                    | "ignore"
                    | "cleanup"
            ),
        "{mode}"
    );
    match mode {
        "residue" | "link" | "foreign" | "stale" => {
            assert!(err.starts_with(b"Cleanup incomplete"));
            if let Some(listener) = other {
                listener.set_nonblocking(true).unwrap();
                if mode == "foreign" {
                    let (mut connection, _) = listener.accept().unwrap();
                    connection.set_nonblocking(true).unwrap();
                    assert_eq!(connection.read(&mut [0; 1]).unwrap(), 0);
                } else {
                    fs::remove_file(root.join("other")).unwrap();
                }
                assert!(listener.accept().is_err());
            }
            fs::remove_file(&socket).unwrap();
            fs::remove_dir(socket.parent().unwrap()).unwrap();
        }
        "ignore" => assert!(err.starts_with(b"Graceful Sway shutdown timed out")),
        _ => assert!(err.is_empty(), "{mode}: {}", String::from_utf8_lossy(&err)),
    }
}

fn run_case(root: &Path, mode: &str) {
    let mut child = Guard(linux::test::supervisor(&mut fixture(root, mode)));
    let deadline = Instant::now() + Duration::from_secs(8);
    let phase = root.join("phase");
    let mut sent = false;
    let status = loop {
        if let Some(status) = child.0.try_wait().unwrap() {
            break status;
        }
        assert!(Instant::now() < deadline, "{mode} supervisor timed out");
        if !sent && phase.exists() && mode != "stall" {
            if mode == "death" {
                child.0.kill().unwrap();
            } else {
                linux::test::interrupt(&mut child.0, mode);
            }
            sent = true;
        }
        pause(deadline);
    };
    if mode == "death" {
        use std::os::unix::process::ExitStatusExt;
        assert_eq!(status.signal(), Some(9));
        // A lock held exclusively by the live fake is independent of the
        // session reservation. Never signal an orphan by a recorded PID.
        let alive = File::open(root.join("alive")).unwrap();
        let until = Instant::now() + Duration::from_secs(2);
        while alive.try_lock().is_err() {
            assert!(Instant::now() < until, "parent death did not stop the fake");
            pause(until);
        }
        let uid = root.metadata().unwrap().uid();
        let mut fresh = runtime::Storage::create(root, uid).unwrap();
        fresh.cleanup().unwrap();
        let stale = fs::read_dir(root)
            .unwrap()
            .map(|e| e.unwrap().path())
            .find(|p| p.is_dir())
            .unwrap();
        fs::remove_file(stale.join("config")).unwrap();
        fs::remove_dir(stale).unwrap();
    } else {
        assert!(status.success(), "{mode}: {status}");
    }
    for path in [phase, root.join("alive"), root.join("exit-home")] {
        if path.exists() {
            fs::remove_file(path).unwrap();
        }
    }
}

#[test]
fn simulated_compositor() {
    if let Ok(mode) = env::var("T08_CASE") {
        let root = PathBuf::from(env::var_os("T08_ROOT").unwrap());
        if mode == "home" {
            simulate_home(&env::var("HOME_CASE").unwrap());
        } else if mode == "shell" {
            simulate_shell(&env::var("SHELL_CASE").unwrap());
        } else if mode == "client" {
            let index = env::var("INDEX").unwrap();
            assert!(matches!(index.as_str(), "2" | "3" | "4"));
            let fd = env::var("WAYLAND_SOCKET").unwrap();
            assert!(
                fs::read_link(format!("/proc/self/fd/{fd}"))
                    .unwrap()
                    .to_string_lossy()
                    .starts_with("socket:")
            );
            let ready = root.join(index);
            File::create_new(&ready)
                .unwrap()
                .write_all(process::id().to_string().as_bytes())
                .unwrap();
            let until = Instant::now() + Duration::from_secs(5);
            while ready.exists() {
                assert!(Instant::now() < until);
                pause(until);
            }
        } else if let Some(socket) = env::var_os("T08_SOCKET") {
            simulate(&root, &mode, Path::new(&socket));
        } else {
            supervise_case(&root, &mode);
        }
        return;
    }
    let PrivateDir(ref path, _) = PrivateDir::new();
    for mode in [
        "normal", "normal", "nonzero", "signal", "bad", "stall", "residue",
    ] {
        run_case(path, mode);
    }
}

fn simulate_shell(mode: &str) {
    use desktop_session::{Channel, Message::*};
    use std::os::fd::AsFd;
    let mut channel = Channel::new(UnixDatagram::from(
        io::stdin().as_fd().try_clone_to_owned().unwrap(),
    ))
    .unwrap();
    match mode {
        "shell-early" => process::exit(7),
        "shell-protocol" => process::exit(desktop_session::NO_LAYER_SHELL.into()),
        "shell-timeout" | "shell-pending" => (),
        "shell-invalid" => channel.send(OpenTerminal).unwrap(),
        "shell-graphite" => channel.send(ReadyGraphite).unwrap(),
        "shell-stuck" => {
            linux::test::ignore_term();
            thread::sleep(Duration::from_secs(6));
            process::exit(91);
        }
        _ => channel.send(Ready).unwrap(),
    }
    let deadline = Instant::now() + Duration::from_secs(6);
    loop {
        assert!(Instant::now() < deadline);
        match channel.receive().unwrap() {
            Some(Active) => {
                writeln!(io::stdout(), "!{}", process::id()).unwrap();
                if mode.starts_with("shell-exit-") && mode != "shell-exit-sway-first" {
                    process::exit(1);
                }
                if mode == "shell-launcher" {
                    let root = PathBuf::from(env::var_os("T08_ROOT").unwrap());
                    let item = Catalog::local()
                        .items()
                        .into_iter()
                        .find(|i| matches!(i.action, Action::Desktop(_)))
                        .unwrap();
                    for (action, expected) in [
                        (Action::Home, Opened),
                        (item.action, Failed),
                        (item.action, Opened),
                        (Action::Terminal, Opened),
                    ] {
                        channel.launch(action).unwrap();
                        loop {
                            assert!(Instant::now() < deadline);
                            if let Some(status) = channel.receive().unwrap() {
                                assert_eq!(status, expected);
                                break;
                            }
                            pause(deadline)
                        }
                        if expected == Failed {
                            assert!(!root.join("implicit").exists());
                            fs::write(root.join("stub"),"#!/bin/sh\nprintf '%s\\n' \"$@\" > result\nexec /usr/bin/sleep 15\n").unwrap();
                        } else if action == item.action {
                            while !root.join("result").exists() {
                                assert!(Instant::now() < deadline);
                                pause(deadline)
                            }
                        }
                    }
                }
                if mode == "shell-crash" {
                    process::exit(7);
                }
            }
            Some(Confirm | Cancelled) if mode == "shell-launcher" => (),
            Some(Shutdown) => process::exit(0),
            None => pause(deadline),
            _ => panic!("unexpected shell command"),
        }
    }
}

fn simulate_home(mode: &str) {
    use desktop_session::{Channel, Message::*};
    use std::os::fd::AsFd;
    let mut channel = Channel::new(UnixDatagram::from(
        io::stdin().as_fd().try_clone_to_owned().unwrap(),
    ))
    .unwrap();
    let deadline = Instant::now() + Duration::from_secs(6);
    if mode == "home-start" {
        process::exit(7);
    }
    if mode != "home-timeout" {
        channel.send(Ready).unwrap();
    }
    let mut step = 0;
    loop {
        assert!(Instant::now() < deadline);
        let Some(message) = channel.receive().unwrap() else {
            pause(deadline);
            continue;
        };
        if message == Shutdown {
            process::exit(0);
        }
        if message == Active {
            if mode == "home-crash" {
                process::exit(9);
            }
            if mode == "home-duplicate" {
                channel.send(Ready).unwrap();
                continue;
            }
            io::stdout().write_all(b"!\n").unwrap();
            if mode.starts_with("shell-")
                && !mode.starts_with("shell-exit-")
                && !matches!(mode, "shell-interrupt" | "shell-pending")
            {
                let marker = PathBuf::from(env::var_os("T08_ROOT").unwrap()).join("exit-home");
                while !marker.exists() {
                    assert!(Instant::now() < deadline);
                    pause(deadline);
                }
                channel.send(RequestExit).unwrap();
            }
        }
        if mode == "shell-launcher" && message == Confirm {
            channel.send(ConfirmExit).unwrap();
        }
        if mode == "home-actions" {
            let (expected, response) = [
                (Active, OpenTerminal),
                (Failed, OpenTerminal),
                (Opened, RequestExit),
                (Confirm, CancelExit),
                (Cancelled, RequestExit),
                (Confirm, ConfirmExit),
            ][step];
            assert_eq!(message, expected);
            channel.send(response).unwrap();
            step += 1;
        }
    }
}

#[test]
fn shell_and_compositor_exit_order_and_interruption() {
    let PrivateDir(ref path, _) = PrivateDir::new();
    for mode in [
        "shell-exit-normal",
        "shell-exit-sway-first",
        "shell-exit-abnormal",
        "shell-exit-interrupt",
    ] {
        run_case(path, mode);
    }
}

#[test]
fn optional_shell_handshake_failures_fallback_and_cleanup() {
    let PrivateDir(ref path, _) = PrivateDir::new();
    let mut sentinel = Guard(sleeper().spawn().unwrap());
    for mode in [
        "shell-ready",
        "shell-graphite",
        "shell-missing",
        "shell-early",
        "shell-protocol",
        "shell-crash",
        "shell-invalid",
        "shell-pending",
        "shell-stuck",
        "shell-timeout",
        "shell-interrupt",
    ] {
        run_case(path, mode);
        assert!(sentinel.0.try_wait().unwrap().is_none());
    }
}

#[test]
fn required_home_handshake_actions_confirmation_and_failures() {
    let PrivateDir(ref path, _) = PrivateDir::new();
    let mut sentinel = Guard(sleeper().spawn().unwrap());
    for mode in [
        "home-start",
        "home-timeout",
        "home-duplicate",
        "home-crash",
        "home-actions",
    ] {
        run_case(path, mode);
        assert!(sentinel.0.try_wait().unwrap().is_none());
    }
}

#[test]
fn partial_start_and_interrupted_start_release_the_reservation() {
    let PrivateDir(ref path, _) = PrivateDir::new();
    for mode in ["early", "missing", "denied", "start", "ipc"] {
        run_case(path, mode);
    }
}

#[test]
fn stale_socket_and_unverified_peers_receive_no_request_and_are_preserved() {
    let PrivateDir(ref path, _) = PrivateDir::new();
    for mode in ["link", "foreign", "stale"] {
        run_case(path, mode);
    }
}

#[test]
fn interruptions_and_escalation_spare_unrelated_processes() {
    let PrivateDir(ref path, _) = PrivateDir::new();
    let mut sentinel = Guard(sleeper().spawn().unwrap());
    for mode in ["int", "term", "hup", "ignore", "cleanup"] {
        run_case(path, mode);
        assert!(sentinel.0.try_wait().unwrap().is_none());
    }
}

#[test]
fn supervisor_death_signals_only_the_compositor_and_allows_a_fresh_start() {
    let PrivateDir(ref path, _) = PrivateDir::new();
    run_case(path, "death");
}

#[test]
fn launcher_revalidates_uses_direct_exec_protects_work_and_cleans_up() {
    let PrivateDir(ref root, _) = PrivateDir::new();
    let stub = root.join("stub");
    fs::write(&stub, "echo unexpected > implicit\n").unwrap();
    fs::set_permissions(&stub, Permissions::from_mode(0o700)).unwrap();
    fs::create_dir(root.join("applications")).unwrap();
    let file = root.join("applications/test.desktop");
    fs::write(&file,format!("[Desktop Entry]\nType=Application\nName=Fixture\nExec={} \"one two\" private-argument %% %f\n",stub.display())).unwrap();
    let mut sentinel = Guard(sleeper().spawn().unwrap());
    run_case(root, "shell-launcher");
    assert!(sentinel.0.try_wait().unwrap().is_none());
    assert_eq!(
        fs::read_to_string(root.join("result")).unwrap(),
        "one two\nprivate-argument\n%\n"
    );
    for path in [stub, file, root.join("result")] {
        fs::remove_file(path).unwrap()
    }
    fs::remove_dir(root.join("applications")).unwrap()
}

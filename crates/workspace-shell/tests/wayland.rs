//! Drive the real client over private sockets without a display or Wayland server dependency.
#![forbid(unsafe_code)]

use desktop_session::{Message, NO_LAYER_SHELL};
use std::fs;
use std::io::{Read, Write};
use std::os::unix::fs::DirBuilderExt;
use std::os::{
    fd::OwnedFd,
    unix::net::{UnixDatagram, UnixStream},
};
use std::path::PathBuf;
use std::process::{Child, Command};
use std::time::{Duration, Instant};

const LIMIT: Duration = Duration::from_secs(3);

struct Peer {
    root: PathBuf,
    child: Child,
    wire: UnixStream,
    control: UnixDatagram,
    registry: u32,
}

impl Drop for Peer {
    fn drop(&mut self) {
        if matches!(self.child.try_wait(), Ok(None)) {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
        fs::remove_dir_all(&self.root).unwrap();
    }
}

impl Peer {
    fn launch(asset: Option<&[u8]>) -> Self {
        Self::launch_with(asset, None)
    }

    fn launch_with(asset: Option<&[u8]>, ipc: Option<&std::path::Path>) -> Self {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let root = std::env::temp_dir().join(format!(
            "workspace-shell-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::DirBuilder::new().mode(0o700).create(&root).unwrap();
        let exe = root.join("workspace-shell");
        fs::copy(env!("CARGO_BIN_EXE_workspace-shell"), &exe).unwrap();
        if let Some(bytes) = asset {
            let dir = root.join("assets/wallpapers");
            fs::DirBuilder::new()
                .recursive(true)
                .mode(0o700)
                .create(&dir)
                .unwrap();
            fs::write(dir.join("pixel-horizon-steel-blue.png"), bytes).unwrap();
        }
        let (control, input) = UnixDatagram::pair().unwrap();
        let (wire, output) = UnixStream::pair().unwrap();
        wire.set_read_timeout(Some(LIMIT)).unwrap();
        wire.set_write_timeout(Some(LIMIT)).unwrap();
        control.set_read_timeout(Some(LIMIT)).unwrap();
        let mut command = Command::new(exe);
        command.current_dir("/").env_clear();
        if let Some(path) = ipc {
            command
                .env("WORKSPACE_SWAY_SOCKET", path)
                .env("XDG_DATA_HOME", &root)
                .env("XDG_DATA_DIRS", root.join("no-data"));
        }
        let child = command
            .stdin(OwnedFd::from(input))
            .stdout(OwnedFd::from(output))
            .spawn()
            .unwrap();
        let mut peer = Self {
            root,
            child,
            wire,
            control,
            registry: 0,
        };
        let (1, 1, args) = peer.request() else {
            panic!("expected get_registry")
        };
        peer.registry = args[0];
        peer
    }

    fn exit(&mut self, code: i32) {
        let until = Instant::now() + LIMIT;
        loop {
            if let Some(status) = self.child.try_wait().unwrap() {
                assert_eq!(status.code(), Some(code));
                return;
            }
            assert!(Instant::now() < until, "shell did not exit");
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    // Wayland wire format uses native-endian words. Reading a stream without
    // ancillary data discards the pool descriptor in this simulated peer.
    fn request(&mut self) -> (u32, u32, Vec<u32>) {
        let mut word = || {
            let mut bytes = [0; 4];
            self.wire.read_exact(&mut bytes).unwrap();
            u32::from_ne_bytes(bytes)
        };
        let id = word();
        let header = word();
        let len = (header >> 16) / 4;
        assert!((2..=128).contains(&len));
        (id, header & 0xffff, (2..len).map(|_| word()).collect())
    }

    fn event(&mut self, id: u32, opcode: u32, args: &[u32]) {
        let header = ((8 + std::mem::size_of_val(args) as u32) << 16) | opcode;
        for word in [id, header].iter().chain(args) {
            self.wire.write_all(&word.to_ne_bytes()).unwrap();
        }
    }

    fn global(&mut self, name: u32, interface: &str, version: u32) {
        let mut bytes = interface.as_bytes().to_vec();
        bytes.resize((bytes.len() + 1).next_multiple_of(4), 0);
        let mut args = vec![name, interface.len() as u32 + 1];
        args.extend(
            bytes
                .as_chunks::<4>()
                .0
                .iter()
                .copied()
                .map(u32::from_ne_bytes),
        );
        args.push(version);
        self.event(self.registry, 0, &args);
    }

    fn sync(&mut self) {
        let (1, 0, args) = self.request() else {
            panic!("expected sync")
        };
        self.event(args[0], 0, &[1]);
        self.event(1, 1, &[args[0]]);
    }

    fn idle(&mut self) {
        self.wire
            .set_read_timeout(Some(Duration::from_millis(60)))
            .unwrap();
        assert!(matches!(
            self.wire.read(&mut [0]).unwrap_err().kind(),
            std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
        ));
        self.wire.set_read_timeout(Some(LIMIT)).unwrap();
    }

    fn draw(
        &mut self,
        shm: u32,
        surface: u32,
        w: u32,
        h: u32,
        scale: u32,
        first: bool,
    ) -> (u32, Option<u32>) {
        let (id, op, args) = self.request();
        assert_eq!((id, op), (shm, 0));
        let pool = args[0];
        let (width, height) = (w * scale, h * scale);
        assert_eq!(args[1], (width * height * 4).next_multiple_of(64));
        let (id, op, args) = self.request();
        assert_eq!((id, op), (pool, 0));
        let buffer = args[0];
        assert_eq!(args[1..], [0, width, height, width * 4, 1]);
        assert_eq!(self.request(), (surface, 8, vec![scale]));
        assert_eq!(self.request(), (surface, 1, vec![buffer, 0, 0]));
        assert_eq!(self.request(), (surface, 2, vec![0, 0, w, h]));
        let callback = first.then(|| {
            let (id, op, args) = self.request();
            assert_eq!((id, op), (surface, 3));
            args[0]
        });
        assert_eq!(self.request(), (surface, 6, vec![]));
        assert_eq!(self.request(), (pool, 1, vec![]));
        (buffer, callback)
    }
}

#[test]
fn rejects_direct_invocation_and_arguments() {
    for args in [&[][..], &["untrusted"]] {
        let output = Command::new(env!("CARGO_BIN_EXE_workspace-shell"))
            .args(args)
            .env_clear()
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(1));
        assert!(output.stdout.is_empty());
        assert!(!output.stderr.is_empty());
    }
}

#[test]
fn missing_layer_shell_and_disconnected_registry_fail() {
    let mut peer = Peer::launch(None);
    peer.sync();
    peer.exit(NO_LAYER_SHELL.into());
    let mut peer = Peer::launch(None);
    peer.wire.shutdown(std::net::Shutdown::Both).unwrap();
    peer.exit(1);
}

fn configured_shell() -> (Peer, u32, u32, u32, [u32; 6]) {
    configured_with(None, Message::ReadyGraphite)
}

fn configured_with(asset: Option<&[u8]>, expected: Message) -> (Peer, u32, u32, u32, [u32; 6]) {
    configure(Peer::launch(asset), expected)
}

fn configure(mut peer: Peer, expected: Message) -> (Peer, u32, u32, u32, [u32; 6]) {
    peer.global(1, "wl_compositor", 6);
    peer.global(2, "wl_shm", 1);
    peer.global(3, "zwlr_layer_shell_v1", 4);
    peer.global(4, "wl_output", 4);
    peer.sync();
    let mut globals = [0; 6];
    let (mut region, mut surface, mut layer) = (0, 0, 0);
    let mut empty_input = false;
    for _ in 0..24 {
        let (id, op, args) = peer.request();
        match (id, op) {
            (id, 0) if id == peer.registry => {
                let name = args[0] as usize;
                globals[name] = *args.last().unwrap();
                if name == 4 {
                    peer.event(globals[4], 2, &[]);
                } // wl_output.done
            }
            (id, 1) if id == globals[1] => region = args[0],
            (id, 0) if id == globals[1] => surface = args[0],
            (id, 0) if id == globals[3] => {
                layer = args[0];
                assert_eq!(args[1..4], [surface, globals[4], 0]);
            }
            (id, 5) if id == surface => empty_input = args == [region],
            (id, 0) if id == layer => assert_eq!(args, [0, 0]),
            (id, 1) if id == layer => assert_eq!(args, [15]),
            (id, 2) if id == layer => assert_eq!(args, [u32::MAX]),
            (id, 6) if id == surface => break,
            _ => panic!("unexpected initial request {id} {op}"),
        }
    }
    assert!(empty_input && region != 0 && layer != 0);
    peer.idle();
    peer.event(layer, 0, &[41, u32::MAX, 0]);
    assert_eq!(peer.request(), (layer, 6, vec![41]));
    peer.idle();
    peer.event(layer, 0, &[42, 320, 180]);
    assert_eq!(peer.request(), (layer, 6, vec![42])); // ack_configure
    let (buffer, callback) = peer.draw(globals[2], surface, 320, 180, 1, true);
    peer.control.set_nonblocking(true).unwrap();
    assert_eq!(
        peer.control.recv(&mut [0; 3]).unwrap_err().kind(),
        std::io::ErrorKind::WouldBlock
    );
    peer.control.set_nonblocking(false).unwrap();
    peer.event(callback.unwrap(), 0, &[123]);
    let mut ready = [0; 3];
    assert_eq!(peer.control.recv(&mut ready).unwrap(), 2);
    assert_eq!(ready[..2], [0, expected as u8]);
    peer.control.send(&[0, Message::Active as u8]).unwrap();
    (peer, layer, surface, buffer, globals)
}

#[test]
fn active_disconnect_and_unexpected_commands_fail() {
    let (mut peer, ..) = configured_shell();
    peer.wire.shutdown(std::net::Shutdown::Both).unwrap();
    peer.exit(1);
    let (mut peer, ..) = configured_shell();
    peer.control
        .send(&[1, Message::OpenTerminal as u8])
        .unwrap();
    peer.exit(1);
}

#[test]
fn layer_close_retires_the_role_before_the_surface() {
    let (mut peer, layer, surface, buffer, _) = configured_shell();
    peer.event(layer, 1, &[]);
    assert_eq!(peer.request(), (layer, 7, vec![]));
    assert_eq!(peer.request(), (surface, 0, vec![]));
    peer.event(buffer, 0, &[]);
    assert_eq!(peer.request(), (buffer, 0, vec![]));
    peer.idle();
    peer.control.send(&[1, Message::Shutdown as u8]).unwrap();
    peer.exit(0);
}

#[test]
fn configure_commit_frame_release_idle_hotplug_and_shutdown() {
    let (mut peer, layer, surface, buffer, globals) = configured_shell();
    // Split the duplicate configure across reads. A partial message must
    // neither retire the shell nor trigger an allocation.
    peer.wire.write_all(&layer.to_ne_bytes()).unwrap();
    peer.idle();
    for word in [20u32 << 16, 43, 320, 180] {
        peer.wire.write_all(&word.to_ne_bytes()).unwrap();
    }
    assert_eq!(peer.request(), (layer, 6, vec![43]));
    peer.idle();
    peer.event(buffer, 0, &[]);
    assert_eq!(peer.request(), (buffer, 0, vec![]));
    peer.idle();
    peer.event(peer.registry, 1, &[4]); // output removed
    assert_eq!(peer.request(), (layer, 7, vec![]));
    assert_eq!(peer.request(), (surface, 0, vec![]));
    assert_eq!(peer.request(), (globals[4], 0, vec![]));
    peer.global(5, "wl_output", 4);
    let (id, op, args) = peer.request();
    assert_eq!((id, op, args[0]), (peer.registry, 0, 5));
    peer.event(*args.last().unwrap(), 2, &[]);
    let (id, op, args) = peer.request();
    assert_eq!((id, op), (globals[1], 0));
    assert_ne!(args[0], surface);
    peer.control.send(&[1, Message::Shutdown as u8]).unwrap();
    peer.exit(0);
}

#[test]
fn offline_asset_and_corrupt_fallback_both_settle() {
    let png = include_bytes!("../../../assets/wallpapers/pixel-horizon-steel-blue.png");
    for (asset, status) in [
        (&png[..], Message::Ready),
        (&png[..100], Message::ReadyGraphite),
    ] {
        let (mut peer, ..) = configured_with(Some(asset), status);
        peer.idle();
        peer.control.send(&[1, Message::Shutdown as u8]).unwrap();
        peer.exit(0);
    }
}

#[test]
fn resize_and_scale_wait_for_release_and_use_latest_size() {
    let (mut peer, layer, surface, buffer, globals) = configured_shell();
    peer.event(globals[4], 3, &[2]);
    peer.event(globals[4], 2, &[]);
    let (second, _) = peer.draw(globals[2], surface, 320, 180, 2, false);
    for (serial, w) in [(44, 500), (45, 600)] {
        peer.event(layer, 0, &[serial, w, 400]);
        assert_eq!(peer.request(), (layer, 6, vec![serial]));
        peer.idle();
    }
    peer.event(buffer, 0, &[]);
    assert_eq!(peer.request(), (buffer, 0, vec![]));
    peer.draw(globals[2], surface, 600, 400, 2, false);
    peer.event(second, 0, &[]);
    assert_eq!(peer.request(), (second, 0, vec![]));
    peer.idle();
    peer.control.send(&[1, Message::Shutdown as u8]).unwrap();
    peer.exit(0);
}

#[test]
fn panel_reservation_resize_release_ipc_loss_and_retirement() {
    use std::os::unix::net::UnixListener;
    if workspace_ui::Fonts::system().is_none() {
        eprintln!("Panel test needs supported local fonts");
        return;
    }
    let dir = std::env::temp_dir().join(format!("panel-wire-{}", std::process::id()));
    fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
    let path = dir.join("ipc");
    let listener = UnixListener::bind(&path).unwrap();
    listener.set_nonblocking(true).unwrap();
    let accept = || {
        let end = Instant::now() + LIMIT;
        loop {
            if let Ok((s, _)) = listener.accept() {
                s.set_read_timeout(Some(LIMIT)).unwrap();
                break s;
            }
            assert!(Instant::now() < end);
            std::thread::sleep(Duration::from_millis(5))
        }
    };
    let (mut peer, background_layer, background, _, g) =
        configure(Peer::launch_with(None, Some(&path)), Message::ReadyGraphite);
    let (id, op, args) = peer.request();
    assert_eq!((id, op), (g[1], 0));
    let surface = args[0];
    let (id, op, args) = peer.request();
    assert_eq!((id, op), (g[3], 0));
    let layer = args[0];
    assert_eq!(args[1..4], [surface, g[4], 2]);
    assert_eq!(peer.request(), (layer, 1, vec![13]));
    assert_eq!(peer.request(), (layer, 0, vec![0, 32]));
    assert_eq!(peer.request(), (layer, 2, vec![32]));
    assert_eq!(peer.request(), (surface, 6, vec![]));
    peer.idle();
    let mut ipc = accept();
    let exchange = |ipc: &mut UnixStream, kind: u32, reply: &[u8]| {
        let mut header = [0; 14];
        ipc.read_exact(&mut header).unwrap();
        assert_eq!(&header[..6], b"i3-ipc");
        assert_eq!(header[10..], kind.to_ne_bytes());
        let size = u32::from_ne_bytes(header[6..10].try_into().unwrap());
        assert!(size <= 128);
        ipc.read_exact(&mut vec![0; size as usize]).unwrap();
        header[6..10].copy_from_slice(&(reply.len() as u32).to_ne_bytes());
        ipc.write_all(&header).unwrap();
        ipc.write_all(reply).unwrap();
    };
    let snapshot=br#"{"type":"root","nodes":[{"type":"output","name":"DP-1","nodes":[{"type":"workspace","id":3,"num":1,"name":"1","focused":true,"nodes":[],"floating_nodes":[]}]}]}"#;
    let sync = |ipc: &mut UnixStream| {
        exchange(ipc, 2, br#"{"success":true}"#);
        exchange(ipc, 4, snapshot);
    };
    sync(&mut ipc);
    peer.idle();
    peer.event(layer, 0, &[50, 1920, 32]);
    assert_eq!(peer.request(), (layer, 6, vec![50]));
    let (first, _) = peer.draw(g[2], surface, 1920, 32, 1, false);
    peer.idle();
    peer.event(layer, 0, &[51, 1024, 32]);
    assert_eq!(peer.request(), (layer, 6, vec![51]));
    let (second, _) = peer.draw(g[2], surface, 1024, 32, 1, false);
    peer.event(layer, 0, &[52, 1280, 32]);
    assert_eq!(peer.request(), (layer, 6, vec![52]));
    peer.idle();
    peer.event(first, 0, &[]);
    assert_eq!(peer.request(), (first, 0, vec![]));
    let (third, _) = peer.draw(g[2], surface, 1280, 32, 1, false);
    for buffer in [second, third] {
        peer.event(buffer, 0, &[]);
        assert_eq!(peer.request(), (buffer, 0, vec![]));
    }
    for scale in [2, 1] {
        peer.event(surface, 2, &[scale]); // preferred_buffer_scale
        let (buffer, _) = peer.draw(g[2], surface, 1280, 32, scale, false);
        peer.event(buffer, 0, &[]);
        assert_eq!(peer.request(), (buffer, 0, vec![]));
        peer.event(surface, 2, &[scale]);
        peer.idle();
    }
    peer.idle();
    peer.event(background_layer, 0, &[54, 1280, 720]);
    assert_eq!(peer.request(), (background_layer, 6, vec![54]));
    peer.draw(g[2], background, 1280, 720, 1, false);
    exercise_launcher(&mut peer, g, surface, layer, &mut ipc, snapshot);
    drop(ipc);
    let (lost, _) = peer.draw(g[2], surface, 1280, 32, 1, false);
    let mut retry = accept();
    sync(&mut retry);
    let (restored, _) = peer.draw(g[2], surface, 1280, 32, 1, false);
    for buffer in [lost, restored] {
        peer.event(buffer, 0, &[]);
        assert_eq!(peer.request(), (buffer, 0, vec![]));
    }
    drop(retry);
    peer.draw(g[2], surface, 1280, 32, 1, false);
    peer.idle();
    assert!(listener.accept().is_err());
    peer.event(layer, 1, &[]);
    assert_eq!(peer.request(), (layer, 7, vec![]));
    assert_eq!(peer.request(), (surface, 0, vec![]));
    peer.idle();
    peer.control.send(&[1, Message::Shutdown as u8]).unwrap();
    peer.exit(0);
    fs::remove_file(path).unwrap();
    fs::remove_dir(dir).unwrap();
}

fn exercise_launcher(
    peer: &mut Peer,
    g: [u32; 6],
    bar: u32,
    panel: u32,
    ipc: &mut UnixStream,
    snapshot: &[u8],
) {
    peer.global(5, "wl_seat", 5);
    let (registry, op, args) = peer.request();
    assert_eq!((registry, op), (peer.registry, 0));
    let seat = *args.last().unwrap();
    peer.event(seat, 0, &[3]);
    peer.event(seat, 1, &[2, 65]);
    let mut pointer = 0;
    for _ in 0..3 {
        let (id, op, args) = peer.request();
        if id == seat && op == 0 {
            pointer = args[0]
        }
    }
    assert_ne!(pointer, 0);
    peer.event(pointer, 0, &[100, bar, 22 * 256, 16 * 256]);
    let observe = |label: &str, peer: &Peer| {
        if std::env::var_os("LAUNCHER_OBSERVE").is_some() {
            let status =
                fs::read_to_string(format!("/proc/{}/smaps_rollup", peer.child.id())).unwrap();
            eprintln!(
                "{label} {}",
                status.lines().find(|s| s.starts_with("Pss:")).unwrap()
            )
        }
    };
    if std::env::var_os("LAUNCHER_OBSERVE").is_some() {
        use std::os::unix::fs::PermissionsExt;
        let apps = peer.root.join("applications");
        fs::create_dir(&apps).unwrap();
        let stub = peer.root.join("fixture");
        fs::write(&stub, "#!/bin/sh\nexit 0\n").unwrap();
        fs::set_permissions(&stub, fs::Permissions::from_mode(0o700)).unwrap();
        for i in 0..512 {
            fs::write(apps.join(format!("test-{i}.desktop")),format!("[Desktop Entry]\nType=Application\nName=Editor {i}\nKeywords=edit;text;\nExec={} %U\n",stub.display())).unwrap()
        }
    }
    observe("Panel", peer);
    for serial in [60, 61] {
        let click = |peer: &mut Peer| {
            peer.event(pointer, 3, &[110, 1, 0x110, 1]);
            peer.event(pointer, 3, &[111, 2, 0x110, 0]);
            peer.event(pointer, 5, &[]);
        };
        let start = Instant::now();
        click(peer);
        // Cursor theme traffic can precede the overlay.
        let (layer, surface) = loop {
            let (id, op, args) = peer.request();
            if (id, op) == (g[3], 0) {
                assert_eq!(args[2..4], [g[4], 3]);
                break (args[0], args[1]);
            }
        };
        assert_eq!(peer.request(), (layer, 1, vec![5]));
        assert_eq!(peer.request(), (layer, 2, vec![u32::MAX]));
        assert_eq!(peer.request(), (layer, 3, vec![36, 0, 0, 6]));
        let (id, op, dims) = peer.request();
        assert_eq!((id, op, dims[0]), (layer, 0, 380));
        assert!((132..=520).contains(&dims[1]));
        assert_eq!(peer.request(), (surface, 6, vec![]));
        assert_eq!(peer.request(), (panel, 4, vec![1]));
        assert_eq!(peer.request(), (bar, 6, vec![]));
        let (active, _) = peer.draw(g[2], bar, 1280, 32, 1, false);
        peer.event(layer, 0, &[serial, dims[0], dims[1]]);
        assert_eq!(peer.request(), (layer, 6, vec![serial]));
        let (id, op, args) = peer.request();
        assert_eq!((id, op), (g[2], 0));
        let pool = args[0];
        let (id, op, args) = peer.request();
        assert_eq!((id, op), (pool, 0));
        let buffer = args[0];
        assert_eq!(args[1..], [0, 380, dims[1], 1520, 0]);
        assert_eq!(peer.request(), (surface, 8, vec![1]));
        assert_eq!(peer.request(), (surface, 1, vec![buffer, 0, 0]));
        assert_eq!(peer.request(), (surface, 2, vec![0, 0, 380, dims[1]]));
        assert_eq!(peer.request(), (surface, 6, vec![]));
        assert_eq!(peer.request(), (pool, 1, vec![]));
        let elapsed = start.elapsed();
        peer.idle();
        observe(&format!("Open {elapsed:?}"), peer);
        click(peer);
        assert_eq!(peer.request(), (layer, 7, vec![]));
        assert_eq!(peer.request(), (surface, 0, vec![]));
        assert_eq!(peer.request(), (panel, 4, vec![0]));
        assert_eq!(peer.request(), (bar, 6, vec![]));
        let (inactive, _) = peer.draw(g[2], bar, 1280, 32, 1, false);
        for slot in [active, inactive, buffer] {
            peer.event(slot, 0, &[]);
            assert_eq!(peer.request(), (slot, 0, vec![]));
        }
        let mut header = [0; 14];
        ipc.read_exact(&mut header).unwrap();
        assert_eq!(&header[10..], &4u32.to_ne_bytes());
        header[6..10].copy_from_slice(&(snapshot.len() as u32).to_ne_bytes());
        ipc.write_all(&header).unwrap();
        ipc.write_all(snapshot).unwrap();
        peer.idle();
        observe("Closed", peer);
    }
}

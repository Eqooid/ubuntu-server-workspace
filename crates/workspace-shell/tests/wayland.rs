//! Drive the real client over private sockets without a display or Wayland server dependency.
#![forbid(unsafe_code)]

use desktop_session::{Message, NO_LAYER_SHELL};
use std::io::{Read, Write};
use std::os::{
    fd::OwnedFd,
    unix::net::{UnixDatagram, UnixStream},
};
use std::process::{Child, Command};
use std::time::{Duration, Instant};

const LIMIT: Duration = Duration::from_secs(3);

struct Peer {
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
    }
}

impl Peer {
    fn launch() -> Self {
        let (control, input) = UnixDatagram::pair().unwrap();
        let (wire, output) = UnixStream::pair().unwrap();
        wire.set_read_timeout(Some(LIMIT)).unwrap();
        wire.set_write_timeout(Some(LIMIT)).unwrap();
        control.set_read_timeout(Some(LIMIT)).unwrap();
        let child = Command::new(env!("CARGO_BIN_EXE_workspace-shell"))
            .env_clear()
            .stdin(OwnedFd::from(input))
            .stdout(OwnedFd::from(output))
            .spawn()
            .unwrap();
        let mut peer = Self {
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
    let mut peer = Peer::launch();
    peer.sync();
    peer.exit(NO_LAYER_SHELL.into());
    let mut peer = Peer::launch();
    peer.wire.shutdown(std::net::Shutdown::Both).unwrap();
    peer.exit(1);
}

fn configured_shell() -> (Peer, u32, u32, u32, [u32; 6]) {
    let mut peer = Peer::launch();
    peer.global(1, "wl_compositor", 6);
    peer.global(2, "wl_shm", 1);
    peer.global(3, "zwlr_layer_shell_v1", 4);
    peer.global(4, "wl_output", 4);
    peer.sync();
    let mut globals = [0; 6];
    let (mut pool, mut region, mut surface, mut layer) = (0, 0, 0, 0);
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
            (id, 0) if id == globals[2] => {
                pool = args[0];
                assert_eq!(args[1], 64);
            }
            (id, 1) if id == globals[1] => region = args[0],
            (id, 0) if id == globals[1] => surface = args[0],
            (id, 0) if id == globals[3] => {
                layer = args[0];
                assert_eq!(args[1..4], [surface, globals[4], 1]);
            }
            (id, 5) if id == surface => empty_input = args == [region],
            (id, 0) if id == layer => assert_eq!(args, [1, 1]),
            (id, 1) if id == layer => assert_eq!(args, [5]),
            (id, 6) if id == surface => break,
            _ => panic!("unexpected initial request {id} {op}"),
        }
    }
    assert!(empty_input && region != 0 && layer != 0 && pool != 0);
    peer.idle();
    peer.event(layer, 0, &[42, u32::MAX, 0]);
    assert_eq!(peer.request(), (layer, 6, vec![42])); // ack_configure
    let (id, op, args) = peer.request();
    assert_eq!((id, op), (pool, 0));
    let buffer = args[0];
    assert_eq!(args[1..], [0, 1, 1, 4, 0]);
    assert_eq!(peer.request(), (surface, 1, vec![buffer, 0, 0]));
    assert_eq!(peer.request(), (surface, 2, vec![0, 0, 1, 1]));
    let (id, op, args) = peer.request();
    assert_eq!((id, op), (surface, 3));
    let callback = args[0];
    assert_eq!(peer.request(), (surface, 6, vec![]));
    peer.control.set_nonblocking(true).unwrap();
    assert_eq!(
        peer.control.recv(&mut [0; 3]).unwrap_err().kind(),
        std::io::ErrorKind::WouldBlock
    );
    peer.control.set_nonblocking(false).unwrap();
    peer.event(callback, 0, &[123]);
    let mut ready = [0; 3];
    assert_eq!(peer.control.recv(&mut ready).unwrap(), 2);
    assert_eq!(ready[..2], [0, Message::Ready as u8]);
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
    peer.event(layer, 0, &[43, 1, 1]);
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

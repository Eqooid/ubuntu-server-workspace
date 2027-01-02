//! Private supervisor ↔ client protocol. One ordered datagram per operation.
#![forbid(unsafe_code)]
#![cfg(target_os = "linux")]

pub mod applications;
use applications::Action;
use std::io;
use std::os::unix::net::UnixDatagram;

/// Shell exit code for a compositor without the Layer Shell global.
pub const NO_LAYER_SHELL: u8 = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Message {
    Ready = 1,
    OpenTerminal,
    RequestExit,
    ConfirmExit,
    CancelExit,
    Opened,
    Failed,
    Limit,
    Confirm,
    Cancelled,
    Shutdown,
    SessionError,
    TerminalError,
    Active,
    ReadyGraphite,
    Unavailable,
    AppExited,
}

pub struct Channel {
    socket: UnixDatagram,
    next_send: u8,
    next_recv: u8,
}

impl Channel {
    pub fn new(socket: UnixDatagram) -> io::Result<Self> {
        socket.set_nonblocking(true)?;
        Ok(Self {
            socket,
            next_send: 0,
            next_recv: 0,
        })
    }

    pub fn socket(&self) -> &UnixDatagram {
        &self.socket
    }

    pub fn send(&mut self, message: Message) -> io::Result<()> {
        self.send_packet(&[self.next_send, message as u8])
    }

    // The optional shell has a separate request namespace. No strings,
    // arguments, paths or environment values cross this boundary.
    pub fn launch(&mut self, action: Action) -> io::Result<()> {
        let (tag, key) = match action {
            Action::Home => (32, 0),
            Action::Terminal => (33, 0),
            Action::Desktop(id) => (34, id),
        };
        let mut data = [0; 10];
        data[..2].copy_from_slice(&[self.next_send, tag]);
        data[2..].copy_from_slice(&key.to_le_bytes());
        self.send_packet(&data)
    }

    fn send_packet(&mut self, data: &[u8]) -> io::Result<()> {
        self.socket.send(data)?;
        self.next_send = self.next_send.wrapping_add(1);
        Ok(())
    }

    pub fn receive(&mut self) -> io::Result<Option<Message>> {
        let mut data = [0; 3];
        if !self.packet(&mut data)? {
            return Ok(None);
        }
        use Message::*;
        let allowed = [
            Ready,
            OpenTerminal,
            RequestExit,
            ConfirmExit,
            CancelExit,
            Opened,
            Failed,
            Limit,
            Confirm,
            Cancelled,
            Shutdown,
            SessionError,
            TerminalError,
            Active,
            ReadyGraphite,
            Unavailable,
            AppExited,
        ];
        if let Some(message) = allowed.into_iter().find(|m| *m as u8 == data[1]) {
            self.next_recv = self.next_recv.wrapping_add(1);
            Ok(Some(message))
        } else {
            Err(io::ErrorKind::InvalidData.into())
        }
    }

    pub fn request(&mut self) -> io::Result<Option<Action>> {
        let mut data = [0; 11];
        if !self.packet(&mut data)? {
            return Ok(None);
        }
        let key = u64::from_le_bytes(data[2..10].try_into().unwrap());
        let action = match (data[1], key) {
            (32, 0) => Action::Home,
            (33, 0) => Action::Terminal,
            (34, id) => Action::Desktop(id),
            _ => return Err(io::ErrorKind::InvalidData.into()),
        };
        self.next_recv = self.next_recv.wrapping_add(1);
        Ok(Some(action))
    }

    // One extra byte detects truncated oversized packets.
    fn packet(&mut self, data: &mut [u8]) -> io::Result<bool> {
        let len = match self.socket.recv(data) {
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => return Ok(false),
            result => result?,
        };
        if len + 1 != data.len() || data[0] != self.next_recv {
            return Err(io::ErrorKind::InvalidData.into());
        }
        Ok(true)
    }
}

#[test]
fn rejects_duplicate_truncated_oversized_and_unknown_packets() {
    let (a, b) = UnixDatagram::pair().unwrap();
    let mut channel = Channel::new(a).unwrap();
    assert_eq!(channel.receive().unwrap(), None);
    b.send(&[0, 1]).unwrap();
    assert_eq!(channel.receive().unwrap(), Some(Message::Ready));
    for data in [&[0, 1][..], &[1], &[1, 2, 3, 4], &[1, 255], &[]] {
        b.send(data).unwrap();
        assert_eq!(
            channel.receive().unwrap_err().kind(),
            io::ErrorKind::InvalidData
        );
    }
    b.send(&[1, 2]).unwrap();
    assert_eq!(channel.receive().unwrap(), Some(Message::OpenTerminal));
}
#[test]
fn launch_packets_have_distinct_identities_and_exact_lengths() {
    let (a, b) = UnixDatagram::pair().unwrap();
    let mut sender = Channel::new(a).unwrap();
    let mut receiver = Channel::new(b).unwrap();
    for action in [
        Action::Home,
        Action::Terminal,
        Action::Desktop(0),
        Action::Desktop(u64::MAX),
    ] {
        sender.launch(action).unwrap();
        assert_eq!(receiver.request().unwrap(), Some(action));
    }
    for invalid in [&[4, 32][..], &[4; 11], &[4, 33, 1, 0, 0, 0, 0, 0, 0, 0]] {
        sender.socket().send(invalid).unwrap();
        assert!(receiver.request().is_err());
    }
}

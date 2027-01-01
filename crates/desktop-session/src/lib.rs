//! Private supervisor ↔ client protocol. One ordered datagram per operation.
#![forbid(unsafe_code)]
#![cfg(target_os = "linux")]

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
        self.socket.send(&[self.next_send, message as u8])?;
        self.next_send = self.next_send.wrapping_add(1);
        Ok(())
    }

    pub fn receive(&mut self) -> io::Result<Option<Message>> {
        use Message::*;
        // A third byte detects truncation. Ordered delivery makes even an
        // immediately repeated valid action distinguishable from a duplicate.
        let mut data = [0; 3];
        let len = match self.socket.recv(&mut data) {
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => return Ok(None),
            result => result?,
        };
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
        ];
        if len != 2 || data[0] != self.next_recv {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let message = allowed
            .into_iter()
            .find(|m| *m as u8 == data[1])
            .ok_or(io::ErrorKind::InvalidData)?;
        self.next_recv = self.next_recv.wrapping_add(1);
        Ok(Some(message))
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

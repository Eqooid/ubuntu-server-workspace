//! Nonblocking i3 IPC on the shell's existing poll loop.
use crate::{
    Result,
    model::{self, Model, Target},
};
use rustix::net::{
    self, AddressFamily, SocketAddrUnix, SocketFlags, SocketType, UCred, sockopt::socket_peercred,
};
use serde_json::Value;
use std::{
    io::{self, Read, Write},
    os::unix::{
        fs::{FileTypeExt, MetadataExt},
        net::UnixStream,
    },
    path::PathBuf,
    time::{Duration, Instant},
};

const SUBSCRIBE: u32 = 2;
const TREE: u32 = 4;
const COMMAND: u32 = 0;
const EVENT: u32 = 1 << 31;
const MAX: usize = 2 << 20;
const TIMEOUT: Duration = Duration::from_secs(2);

pub struct Endpoint {
    pub path: PathBuf,
    pub peer: UCred,
}

impl Endpoint {
    pub fn connect(&self) -> Result<Link> {
        let meta = self.path.symlink_metadata()?;
        if !self.path.is_absolute()
            || !meta.file_type().is_socket()
            || meta.uid() != self.peer.uid.as_raw()
        {
            return Err("Untrusted socket".into());
        }
        let fd = net::socket_with(
            AddressFamily::UNIX,
            SocketType::STREAM,
            SocketFlags::CLOEXEC | SocketFlags::NONBLOCK,
            None,
        )?;
        net::connect(&fd, &SocketAddrUnix::new(&self.path)?)?;
        if socket_peercred(&fd)? != self.peer {
            return Err("Unexpected compositor".into());
        }
        Link::subscribe(fd.into())
    }
}

#[derive(Default)]
struct Reader {
    frame: Vec<u8>,
    length: usize,
}

impl Reader {
    fn next(&mut self, stream: &mut UnixStream) -> Result<Option<(u32, Value)>> {
        let mut chunk = [0; 8192];
        loop {
            let remaining = (14 + self.length - self.frame.len()).min(chunk.len());
            match stream.read(&mut chunk[..remaining]) {
                Ok(0) => return Err("Sway disconnected".into()),
                Ok(n) => self.frame.extend_from_slice(&chunk[..n]),
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => return Ok(None),
                Err(e) => return Err(e.into()),
            }
            if self.frame.len() == 14 {
                self.length = u32::from_ne_bytes(self.frame[6..10].try_into()?) as usize;
                if &self.frame[..6] != b"i3-ipc" || !(1..=MAX).contains(&self.length) {
                    return Err("Invalid IPC header".into());
                }
            } else if self.frame.len() == 14 + self.length {
                let kind = u32::from_ne_bytes(self.frame[10..14].try_into()?);
                let data = serde_json::from_slice(&self.frame[14..])?;
                self.frame.clear();
                if self.frame.capacity() > 65536 {
                    self.frame = Vec::new()
                }
                self.length = 0;
                return Ok(Some((kind, data)));
            }
        }
    }
}

pub struct Link {
    pub stream: UnixStream,
    reader: Reader,
    reply: Option<u32>,
    deadline: Option<Instant>,
    refresh: bool,
    verify: Option<Target>,
    pub snapshot: Option<Model>,
    pub toggle: bool,
    pub confirming: bool,
    pub other_binding: bool,
}

impl Link {
    fn subscribe(stream: UnixStream) -> Result<Self> {
        let mut link = Self {
            stream,
            reader: Reader::default(),
            reply: None,
            deadline: None,
            refresh: false,
            verify: None,
            snapshot: None,
            toggle: false,
            confirming: false,
            other_binding: false,
        };
        link.send(
            SUBSCRIBE,
            r#"["workspace","window","output","binding","mode","shutdown"]"#,
        )?;
        Ok(link)
    }

    fn send(&mut self, kind: u32, payload: &str) -> Result<()> {
        let mut frame = Vec::from(b"i3-ipc");
        frame.extend_from_slice(&(payload.len() as u32).to_ne_bytes());
        frame.extend_from_slice(&kind.to_ne_bytes());
        frame.extend_from_slice(payload.as_bytes());
        // A blocked or partial small request retires the stream. Never replay it.
        self.stream.write_all(&frame)?;
        self.reply = Some(kind);
        self.deadline = Some(Instant::now() + TIMEOUT);
        Ok(())
    }

    pub fn busy(&self) -> bool {
        self.reply.is_some()
    }
    pub fn invalidate(&mut self) {
        self.refresh = true
    }

    pub fn timeout(&self) -> Option<rustix::event::Timespec> {
        self.deadline.map(|end| {
            end.saturating_duration_since(Instant::now())
                .try_into()
                .unwrap()
        })
    }

    pub fn update(&mut self, action: Option<Target>) -> Result<()> {
        if self.deadline.is_some_and(|end| Instant::now() >= end) {
            return Err("IPC timeout".into());
        }
        // Limit work per dispatch. Events invalidate a pending snapshot and
        // collapse to one follow-up query, including during initial sync.
        for _ in 0..32 {
            let Some((kind, data)) = self.reader.next(&mut self.stream)? else {
                break;
            };
            if kind & EVENT != 0 {
                let change = data["change"]
                    .as_str()
                    .filter(|s| s.len() <= 64)
                    .ok_or("Bad event")?;
                match kind ^ EVENT {
                    0 | 1 => self.refresh = true,
                    3 if model::id(&data["container"]).is_some() => self.refresh = true,
                    5 if change == "run" => {
                        if data["binding"]["command"].as_str().ok_or("Bad binding")?
                            == "nop workspace-panel"
                        {
                            self.toggle = !self.toggle;
                        } else {
                            self.other_binding = true;
                        }
                    }
                    2 => {
                        self.confirming = change == "confirm";
                        self.refresh = true
                    }
                    _ => return Err("Unexpected Sway event or shutdown".into()),
                }
                continue;
            }
            if self.reply.take() != Some(kind) {
                return Err("Unexpected IPC response".into());
            }
            self.deadline = None;
            match kind {
                SUBSCRIBE if data["success"] == true => self.refresh = true,
                TREE => {
                    let model = Model::parse(&data).ok_or("Invalid Sway tree")?;
                    if !self.refresh {
                        if let Some(target) = self.verify.take()
                            && let Some(command) = model.command(target)
                        {
                            self.send(COMMAND, &command)?;
                        }
                        self.snapshot = Some(model);
                    }
                }
                COMMAND
                    if data
                        .as_array()
                        .is_some_and(|a| a.len() == 1 && a[0]["success"].is_boolean()) =>
                {
                    // Failed criteria (e.g. a window just closed) are never retried.
                    self.refresh = true
                }
                _ => return Err("Invalid IPC response".into()),
            }
        }
        if !self.reader.frame.is_empty() {
            self.deadline
                .get_or_insert_with(|| Instant::now() + TIMEOUT);
        }
        if self.reply.is_none() {
            if self.reader.frame.is_empty() {
                self.deadline = None
            }
            if self.refresh || action.is_some() {
                self.verify = action.or(self.verify);
                self.refresh = false;
                self.send(TREE, "")?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures::tree;
    use serde_json::json;
    fn send(peer: &mut UnixStream, kind: u32, data: Value) {
        let payload = data.to_string();
        peer.write_all(b"i3-ipc").unwrap();
        peer.write_all(&(payload.len() as u32).to_ne_bytes())
            .unwrap();
        peer.write_all(&kind.to_ne_bytes()).unwrap();
        peer.write_all(payload.as_bytes()).unwrap();
    }
    fn request(peer: &mut UnixStream, kind: u32) -> String {
        let mut header = [0; 14];
        peer.read_exact(&mut header).unwrap();
        assert_eq!(&header[..6], b"i3-ipc");
        assert_eq!(header[10..], kind.to_ne_bytes());
        let mut buf = vec![0; u32::from_ne_bytes(header[6..10].try_into().unwrap()) as usize];
        peer.read_exact(&mut buf).unwrap();
        String::from_utf8(buf).unwrap()
    }
    fn pair() -> (UnixStream, Link) {
        let (mut peer, client) = UnixStream::pair().unwrap();
        peer.set_read_timeout(Some(TIMEOUT)).unwrap();
        client.set_nonblocking(true).unwrap();
        let link = Link::subscribe(client).unwrap();
        assert!(request(&mut peer, SUBSCRIBE).contains("window"));
        (peer, link)
    }

    #[test]
    fn subscription_race_changes_focus_and_stale_actions() {
        let (mut peer, mut link) = pair();
        send(&mut peer, SUBSCRIBE, json!({"success":true}));
        link.update(None).unwrap();
        request(&mut peer, TREE);
        for change in ["new", "focus", "title"] {
            send(
                &mut peer,
                EVENT + 3,
                json!({"change":change,"container":{"id":20}}),
            );
        }
        send(&mut peer, TREE, tree(2, 1, 1, "old"));
        link.update(None).unwrap();
        assert!(link.snapshot.is_none());
        request(&mut peer, TREE);
        send(&mut peer, TREE, tree(2, 2, 2, "new"));
        link.update(None).unwrap();
        let m = link.snapshot.take().unwrap();
        assert!(m.windows()[0].focused);
        assert_eq!(m.windows()[0].title, "new");
        link.update(Some(Target::Window(21))).unwrap();
        request(&mut peer, TREE);
        send(&mut peer, TREE, tree(2, 2, 2, "new"));
        link.update(None).unwrap();
        assert_eq!(request(&mut peer, COMMAND), "[con_id=21] focus");
        send(&mut peer, COMMAND, json!([{"success":true}]));
        send(
            &mut peer,
            EVENT + 3,
            json!({"change":"focus","container":{"id":21}}),
        );
        link.update(None).unwrap();
        request(&mut peer, TREE);
        let mut snapshot = tree(2, 2, 2, "changed");
        let views = &mut snapshot["nodes"][1]["nodes"][1]["nodes"];
        views[0]["focused"] = json!(false);
        views[1]["focused"] = json!(true);
        send(&mut peer, TREE, snapshot);
        link.update(None).unwrap();
        assert!(link.snapshot.take().unwrap().windows()[1].focused);
        link.update(Some(Target::Window(21))).unwrap();
        request(&mut peer, TREE);
        send(
            &mut peer,
            EVENT + 3,
            json!({"change":"close","container":{"id":21}}),
        );
        send(&mut peer, TREE, tree(2, 2, 2, "old"));
        link.update(None).unwrap();
        request(&mut peer, TREE);
        send(&mut peer, TREE, tree(2, 0, 2, ""));
        link.update(None).unwrap();
        assert!(link.snapshot.take().unwrap().windows().is_empty());
        assert!(link.timeout().is_none());
        assert!(link.reply.is_none());
        drop(peer);
        assert!(link.update(None).is_err());
    }

    #[test]
    fn partial_oversize_malformed_and_timeout() {
        for (magic, n) in [(b"i3-ipc", MAX + 1), (b"badipc", 1), (b"i3-ipc", 0)] {
            let (mut peer, mut link) = pair();
            peer.write_all(magic).unwrap();
            link.update(None).unwrap();
            peer.write_all(&(n as u32).to_ne_bytes()).unwrap();
            peer.write_all(&SUBSCRIBE.to_ne_bytes()).unwrap();
            assert!(link.update(None).is_err());
        }
        let (mut peer, mut link) = pair();
        send(
            &mut peer,
            EVENT + 3,
            json!({"change":"new","container":{"id":-1}}),
        );
        assert!(link.update(None).is_err());
        let (_peer, mut link) = pair();
        link.deadline = Some(Instant::now());
        assert!(link.update(None).is_err());
    }
}

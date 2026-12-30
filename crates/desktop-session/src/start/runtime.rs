use std::fs::{self, DirBuilder, File, OpenOptions, TryLockError};
use std::io::{self, Read, Write};
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

const CONFIG: &[u8] = include_bytes!("../../../../experiments/sway/config");

pub(super) fn standard_path(uid: u32, supplied: Option<&Path>) -> Result<PathBuf, &'static str> {
    let expected = PathBuf::from(format!("/run/user/{uid}"));
    if supplied != Some(expected.as_path()) {
        return Err("Use the standard runtime directory from a local Ubuntu login.");
    }
    Ok(expected)
}

fn open_directory(path: &Path) -> std::io::Result<File> {
    const O_DIRECTORY: i32 = 0o200000;
    const O_NOFOLLOW: i32 = 0o400000;
    File::options()
        .read(true)
        .custom_flags(O_DIRECTORY | O_NOFOLLOW)
        .open(path)
}

#[derive(Debug)]
pub(super) struct Reservation(File);

impl Drop for Reservation {
    fn drop(&mut self) {
        // A concurrent fork can briefly hold a copy until exec closes it.
        // Unlock explicitly, with final descriptor close as the fallback.
        let _ = self.0.unlock();
    }
}

pub(super) fn reserve(path: &Path, uid: u32) -> Result<Reservation, &'static str> {
    const INVALID: &str = "Cannot verify the private runtime directory.";
    let directory = open_directory(path).map_err(|_| INVALID)?;
    let meta = directory.metadata().map_err(|_| INVALID)?;
    if meta.uid() != uid || meta.mode() & 0o7777 != 0o700 {
        return Err(INVALID);
    }
    // Lock the directory inode itself. No removable lock file or PID lookup.
    directory.try_lock().map_err(|e| match e {
        TryLockError::WouldBlock => "A desktop session is already running.",
        TryLockError::Error(_) => "Cannot reserve the desktop session.",
    })?;
    Ok(Reservation(directory))
}

fn unchanged(path: &Path, original: &File) -> bool {
    let (Ok(now), Ok(created)) = (path.symlink_metadata(), original.metadata()) else {
        return false;
    };
    (now.dev(), now.ino()) == (created.dev(), created.ino())
}

fn already_removed(path: &Path, original: &File) -> bool {
    // A missing name alone could also mean someone moved our file.
    matches!(path.symlink_metadata(), Err(e) if e.kind() == io::ErrorKind::NotFound)
        && original.metadata().is_ok_and(|meta| meta.nlink() == 0)
}

// Pin both parent directories. In particular, a renamed path or replacement
// symlink must never redirect a cleanup operation into a different directory.
fn pinned(directory: &File) -> PathBuf {
    use std::os::fd::AsRawFd;
    PathBuf::from(format!("/proc/self/fd/{}", directory.as_raw_fd()))
}

pub(super) struct Storage {
    reservation: Reservation,
    dir: PathBuf,
    directory: File,
    config: Option<File>,
}

impl Storage {
    pub(super) fn create(runtime: &Path, uid: u32) -> Result<Self, &'static str> {
        let reservation = reserve(runtime, uid)?;
        // PID reuse after a crash must not select an old directory. Exclusive
        // creation is authoritative, even in the event of a name collision.
        let mut nonce = [0; 8];
        File::open("/dev/urandom")
            .and_then(|mut random| random.read_exact(&mut nonce))
            .map_err(|_| "Cannot generate a private session name.")?;
        let name = format!(
            "desktop-session-{}-{:016x}",
            std::process::id(),
            u64::from_ne_bytes(nonce)
        );
        let path = pinned(&reservation.0).join(&name);
        DirBuilder::new()
            .mode(0o700)
            .create(&path)
            .map_err(|_| "Cannot create private desktop session storage.")?;
        // Without an open descriptor we cannot prove which directory remains.
        let directory = open_directory(&path).map_err(
            |_| "Cannot open session storage. Cleanup incomplete. Inspect the private directory.",
        )?;
        Ok(Self {
            reservation,
            dir: runtime.join(name),
            directory,
            config: None,
        })
    }

    fn intact(&self) -> bool {
        unchanged(self.dir.parent().unwrap(), &self.reservation.0)
            && unchanged(&self.dir, &self.directory)
    }

    pub(super) fn prepare(&mut self) -> Result<(PathBuf, PathBuf), &'static str> {
        let config = self.dir.join("config");
        let socket = self.dir.join("ipc");
        let created = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(pinned(&self.directory).join("config"))
            .map_err(|_| "Cannot create the Sway configuration.")?;
        let file = self.config.insert(created);
        file.write_all(CONFIG)
            .map_err(|_| "Cannot write the Sway configuration.")?;
        if !unchanged(&config, file)
            || !self.intact()
            || !matches!(socket.symlink_metadata(), Err(e) if e.kind() == io::ErrorKind::NotFound)
        {
            return Err("Cannot verify private session storage before launch.");
        }
        Ok((config, socket))
    }

    pub(super) fn cleanup(&mut self) -> Result<(), &'static str> {
        const CHANGED: &str =
            "Cleanup incomplete. Cannot verify the original runtime or session directory.";
        if !unchanged(self.dir.parent().unwrap(), &self.reservation.0) {
            return Err(CHANGED);
        }
        let dir = pinned(&self.reservation.0).join(self.dir.file_name().unwrap());
        let removed = already_removed(&dir, &self.directory);
        if !removed && !unchanged(&dir, &self.directory) {
            return Err(CHANGED);
        }
        if let Some(file) = &self.config {
            let config = pinned(&self.directory).join("config");
            if !already_removed(&config, file)
                && (!unchanged(&config, file) || fs::remove_file(config).is_err())
            {
                return Err("Cleanup incomplete. Inspect the private Sway configuration.");
            }
            self.config = None;
        }
        if removed {
            return Ok(());
        }
        // Leave IPC, Wayland and unknown entries alone, even after a crash.
        if !unchanged(&dir, &self.directory) {
            return Err(CHANGED);
        }
        fs::remove_dir(dir)
            .map_err(|_| "Cleanup incomplete. Inspect the private session directory for leftover IPC or other files.")
    }
}

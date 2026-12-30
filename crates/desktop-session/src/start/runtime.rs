use std::fs::{self, DirBuilder, File, OpenOptions, TryLockError};
use std::io::Write;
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

pub(super) fn with_config(
    runtime: &Path,
    err: &mut impl Write,
    run: impl FnOnce(&Path, &Path) -> Result<(), &'static str>,
) -> Result<(), &'static str> {
    // A fresh directory also gives Sway an unused IPC name. Leave any older
    // directory (including one from a previous use of this PID) untouched.
    let dir = runtime.join(format!("desktop-session-{}", std::process::id()));
    DirBuilder::new()
        .mode(0o700)
        .create(&dir)
        .map_err(|_| "Cannot create private desktop session storage.")?;
    let directory = open_directory(&dir)
        .inspect_err(|_| {
            if fs::remove_dir(&dir).is_err() {
                let _ = writeln!(
                    err,
                    "Cleanup incomplete. Check private desktop session storage."
                );
            }
        })
        .map_err(|_| "Cannot open private desktop session storage.")?;
    let config = dir.join("config");
    let socket = dir.join("ipc");
    let mut file = None;
    let result = (|| {
        let created = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&config)
            .map_err(|_| "Cannot create the Sway configuration.")?;
        file.insert(created)
            .write_all(CONFIG)
            .map_err(|_| "Cannot write the Sway configuration.")?;
        run(&config, &socket)
    })();

    // Never recursively remove a directory or unlink a compositor socket.
    if !unchanged(&dir, &directory)
        || file
            .is_some_and(|owned| !unchanged(&config, &owned) || fs::remove_file(&config).is_err())
        || fs::remove_dir(&dir).is_err()
    {
        let message = "Cleanup incomplete. Check private desktop session storage.";
        if result.is_ok() {
            return Err(message);
        }
        let _ = writeln!(err, "{message}");
    }
    result
}
